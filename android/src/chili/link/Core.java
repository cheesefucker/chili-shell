package chili.link;

import android.app.ActivityManager;
import android.app.KeyguardManager;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.content.pm.ApplicationInfo;
import android.graphics.Bitmap;
import android.graphics.ColorSpace;
import android.graphics.ImageDecoder;
import android.media.AudioManager;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.net.Uri;
import android.os.BatteryManager;
import android.os.Environment;
import android.os.FileUtils;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.os.SystemClock;
import android.provider.MediaStore;
import android.util.Base64;
import android.util.Log;
import android.view.KeyEvent;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.NetworkInterface;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The link of this phone: it listens for the computers, and holds a line to each of them. */
final class Core {
    private static final String TAG = "chili";
    private static final int TEXT = 1024 * 1024;
    private static final int PICTURE = 20 * 1024 * 1024;
    /** A photo of a phone may have two hundred million, and as PNG it would never fit. */
    private static final double PIXELS = 12_000_000;
    private static final byte[] PNG = {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n'};
    private static final long PAIRING = 120_000;
    /** The longest side of a picture that plans are read from, and the time a computer has for it. */
    private static final int SIDE = 1800;
    private static final long READS = 330_000;
    /** Connections of those who are not known yet. */
    private static final int STRANGERS = 8;

    private static Core core;

    /** Two devices are getting to know each other. */
    static final class Pairing {
        final String name;
        final String code;
        final LinkedBlockingQueue<String> said = new LinkedBlockingQueue<>();
        volatile boolean agreed;

        Pairing(String name, String code) {
            this.name = name;
            this.code = code;
        }

        void decide(boolean yes) {
            said.offer(yes ? "mine" : "no");
        }
    }

    /** A picture on its way to a computer, and those that were asked already. */
    private record Reading(String number, String data, List<String> asked) {}

    /** A file that a computer has offered. */
    private record Offered(Friend from, String name, long size) {}

    /** A file that was offered to a computer. */
    private record Given(Friend to, String name, ParcelFileDescriptor file) {}

    final Context context;
    final Handler main = new Handler(Looper.getMainLooper());
    final Notices notices;
    final Shelf notes;
    final Plans plans;
    volatile Pairing pairing;
    volatile String trouble = "";
    /** The picture that a computer reads plans from now. */
    private volatile Reading reading;
    /** A window of the app is seen, so that it can open others. */
    volatile boolean seen;

    private final SharedPreferences kept;
    private final Map<String, Lane> lanes = Collections.synchronizedMap(new LinkedHashMap<>());
    private final Map<String, Offered> offered = new ConcurrentHashMap<>();
    private final Map<String, Given> given = new ConcurrentHashMap<>();
    private final List<Runnable> watchers = new CopyOnWriteArrayList<>();
    private final AtomicInteger strangers = new AtomicInteger();
    private volatile boolean running;
    private volatile ServerSocket ear;

    static synchronized Core get(Context context) {
        if (core == null) {
            core = new Core(context.getApplicationContext());
        }
        return core;
    }

    private Core(Context context) {
        this.context = context;
        notices = new Notices(context);
        kept = context.getSharedPreferences("link", Context.MODE_PRIVATE);
        String me = kept.getString("me", null);
        if (me == null) {
            me = Wire.random().substring(0, 16);
            kept.edit().putString("me", me).apply();
        }
        notes = new Shelf(context, "notes.json", me, true);
        plans = new Plans(new Shelf(context, "plans.json", me, false));
        try {
            JSONArray friends = new JSONArray(kept.getString("friends", "[]"));
            for (int i = 0; i < friends.length(); i++) {
                Friend friend = Friend.read(friends.getJSONObject(i));
                lanes.put(friend.address, new Lane(this, friend));
            }
        } catch (JSONException error) {
            Log.e(TAG, "the paired computers are not known", error);
        }
        // The address of this phone comes and goes with Tailscale.
        NetworkRequest request = new NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_VPN)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_TRUSTED)
            .build();
        context.getSystemService(ConnectivityManager.class).registerNetworkCallback(request, new ConnectivityManager.NetworkCallback() {
            @Override
            public void onAvailable(Network network) {
                listenAnew();
                wake();
            }

            @Override
            public void onLost(Network network) {
                listenAnew();
            }
        });
    }

    boolean enabled() {
        return kept.getBoolean("enabled", true);
    }

    void enable(boolean on) {
        kept.edit().putBoolean("enabled", on).apply();
        if (on) {
            LinkService.start(context);
        } else {
            stop();
            context.stopService(new Intent(context, LinkService.class));
        }
    }

    synchronized void start() {
        if (running) {
            return;
        }
        running = true;
        Thread listener = new Thread(this::listen, "listen");
        listener.setDaemon(true);
        listener.start();
        for (Lane lane : lanes()) {
            hold(lane.friend);
        }
        changed();
    }

    private synchronized void stop() {
        running = false;
        listenAnew();
        for (Lane lane : lanes()) {
            lane.end();
            lanes.put(lane.friend.address, new Lane(this, lane.friend));
        }
        changed();
    }

    List<Lane> lanes() {
        synchronized (lanes) {
            return new ArrayList<>(lanes.values());
        }
    }

    List<Lane> online() {
        List<Lane> online = lanes();
        online.removeIf(lane -> !lane.online);
        return online;
    }

    Lane lane(String address) {
        return address == null ? null : lanes.get(address);
    }

    void wake() {
        for (Lane lane : lanes()) {
            lane.wake();
        }
    }

    // Who wants to know that something has changed. They are called on the main thread.

    void watch(Runnable watcher) {
        watchers.add(watcher);
    }

    void unwatch(Runnable watcher) {
        watchers.remove(watcher);
    }

    void changed() {
        main.post(() -> {
            for (Runnable watcher : watchers) {
                watcher.run();
            }
        });
    }

    // The notes and the plans, which are the same everywhere.

    /** A computer has just come: it hears of everything, and is asked for the same. */
    void linked(Lane lane) {
        if (lane.friend.may("notes")) {
            tell(lane, "notes", notes.all());
            lane.say(Wire.of("word", "notes", "notes", new JSONArray()));
        }
        if (lane.friend.may("plans")) {
            tell(lane, "plans", plans.shelf.all());
            lane.say(Wire.of("word", "plans", "plans", new JSONArray()));
            java.util.Set<String> closed = Bells.closed(this);
            if (!closed.isEmpty()) {
                lane.say(Wire.of("word", "seen", "keys", new JSONArray(closed)));
            }
        }
    }

    /** As many at once as fit in one word. */
    private static void tell(Lane lane, String word, List<Shelf.Item> items) {
        JSONArray some = new JSONArray();
        int size = 0;
        for (Shelf.Item item : items) {
            if (size > 0 && size + item.text().length() > TEXT) {
                lane.say(Wire.of("word", word, word, some));
                some = new JSONArray();
                size = 0;
            }
            some.put(item.write());
            size += item.text().length() + 256;
        }
        if (some.length() > 0) {
            lane.say(Wire.of("word", word, word, some));
        }
    }

    private void tellNews(String word, Shelf shelf) {
        List<Shelf.Item> news = shelf.news();
        for (Lane lane : online()) {
            if (!news.isEmpty() && lane.friend.may(word)) {
                tell(lane, word, news);
            }
        }
    }

    /** Something has changed in the notes. */
    void noted() {
        tellNews("notes", notes);
        changed();
    }

    /** Something has changed in the plans. */
    void planned() {
        tellNews("plans", plans.shelf);
        Bells.ring(this);
        Today.draw(this);
        changed();
    }

    void sayAll(String right, JSONObject word) {
        for (Lane lane : online()) {
            if (lane.friend.may(right)) {
                lane.say(word);
            }
        }
    }

    /** A notification of a computer was swiped away here. */
    void away(String from, long id, long came) {
        Lane lane = lane(from);
        if (lane != null) {
            lane.say(Wire.of("word", "deed", "mark", Wire.of("id", id, "came", came), "done", Wire.of("deed", "close")));
        }
    }

    // The computers.

    private void save() {
        JSONArray friends = new JSONArray();
        for (Lane lane : lanes()) {
            friends.put(lane.friend.write());
        }
        kept.edit().putString("friends", friends.toString()).apply();
    }

    private void hold(Friend friend) {
        Lane lane = new Lane(this, friend);
        Lane old = lanes.put(friend.address, lane);
        if (old != null) {
            old.end();
        }
        if (running) {
            lane.start();
        }
    }

    void allow(Friend friend, String right, boolean on) {
        friend.allow(right, on);
        save();
        Lane lane = lanes.get(friend.address);
        if (right.equals("notices") && !on) {
            notices.living(friend, new JSONArray());
        } else if (on && lane != null && lane.online) {
            linked(lane);
        }
        changed();
    }

    void forget(Friend friend) {
        Lane lane = lanes.get(friend.address);
        if (lane != null) {
            lane.say(Wire.of("word", "bye"));
        }
        // The word has to go out first.
        main.postDelayed(() -> drop(friend), 300);
    }

    private void drop(Friend friend) {
        Lane lane = lanes.get(friend.address);
        if (lane != null && lane.friend == friend) {
            lanes.remove(friend.address);
            lane.end();
        }
        offered.values().removeIf(o -> o.from == friend);
        save();
        changed();
    }

    private Friend known(String token) {
        Friend found = null;
        for (Lane lane : lanes()) {
            if (Wire.same(lane.friend.token, token)) {
                found = lane.friend;
            }
        }
        return found;
    }

    // Those who call.

    private boolean debuggable() {
        return (context.getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0;
    }

    /** The address in Tailscale: only its network reaches it. */
    private InetAddress own() throws IOException {
        for (NetworkInterface each : Collections.list(NetworkInterface.getNetworkInterfaces())) {
            // An operator may give an address of the same range to the modem.
            if (!each.getName().startsWith("tun")) {
                continue;
            }
            for (InetAddress address : Collections.list(each.getInetAddresses())) {
                byte[] bytes = address.getAddress();
                if (address instanceof Inet4Address && bytes[0] == 100 && (bytes[1] & 0xc0) == 64) {
                    return address;
                }
            }
        }
        if (debuggable()) {
            // The emulator has no Tailscale.
            return InetAddress.getByName("0.0.0.0");
        }
        return null;
    }

    private void listenAnew() {
        try {
            ServerSocket old = ear;
            if (old != null) {
                old.close();
            }
        } catch (IOException ignored) {
            // It is closed anyway.
        }
        synchronized (this) {
            notifyAll();
        }
    }

    private void listen() {
        while (running) {
            try (ServerSocket socket = new ServerSocket()) {
                InetAddress own = own();
                if (own == null) {
                    throw new IOException("Tailscale is not connected");
                }
                socket.setReuseAddress(true);
                socket.bind(new InetSocketAddress(own, Wire.PORT), 16);
                ear = socket;
                tell("");
                while (running) {
                    Socket caller = socket.accept();
                    if (strangers.incrementAndGet() > STRANGERS) {
                        strangers.decrementAndGet();
                        caller.close();
                        continue;
                    }
                    Thread answer = new Thread(() -> answer(caller), "answer");
                    answer.setDaemon(true);
                    answer.start();
                }
            } catch (IOException error) {
                Log.i(TAG, "nobody can call: " + error.getMessage());
                if (address() == null) {
                    tell("Tailscale is not connected");
                }
            }
            try {
                synchronized (this) {
                    if (running) {
                        wait(ear != null && address() != null ? 1_000 : 15_000);
                    }
                }
            } catch (InterruptedException error) {
                return;
            }
        }
    }

    private InetAddress address() {
        try {
            return own();
        } catch (IOException error) {
            return null;
        }
    }

    private void tell(String text) {
        if (!trouble.equals(text)) {
            trouble = text;
            changed();
        }
    }

    private void answer(Socket caller) {
        boolean stranger = true;
        try (Socket socket = caller) {
            socket.setTcpNoDelay(true);
            socket.setSoTimeout(Wire.GREET);
            JSONObject hello = Wire.read(socket.getInputStream(), Wire.SHORT);
            String kind = hello.optString("hello");
            if (hello.optInt("version") != Wire.VERSION) {
                Wire.refuse(socket, "Another version of Chili Link");
                return;
            }
            if (kind.equals("pair")) {
                paired(socket, hello.optString("part"));
                return;
            }
            Friend friend = known(hello.optString("token"));
            if (friend == null) {
                Wire.refuse(socket, "Not paired");
                return;
            }
            strangers.decrementAndGet();
            stranger = false;
            switch (kind) {
                case "link" -> hear(socket, friend);
                case "file" -> take(socket, friend, hello.optString("id"));
                default -> Wire.refuse(socket, "A phone can not do that");
            }
        } catch (IOException error) {
            Log.i(TAG, "a computer that called: " + error.getMessage());
        } finally {
            if (stranger) {
                strangers.decrementAndGet();
            }
        }
    }

    private void hear(Socket socket, Friend friend) throws IOException {
        Wire.write(socket.getOutputStream(), Wire.of("answer", "welcome"));
        socket.setSoTimeout(Wire.SILENCE);
        Lane lane = lanes.get(friend.address);
        if (lane != null && !lane.online) {
            lane.wake();
        }
        while (running) {
            JSONObject word = Wire.read(socket.getInputStream(), Wire.LONG);
            if (word.optString("word").equals("ping")) {
                Wire.write(socket.getOutputStream(), Wire.of("word", "pong"));
                continue;
            }
            // It may have been forgotten since it has called.
            if (known(friend.token) == null) {
                return;
            }
            try {
                heard(friend, word);
            } catch (IOException | RuntimeException error) {
                Log.w(TAG, friend.name + ": " + error.getMessage());
            }
        }
    }

    private void heard(Friend friend, JSONObject word) throws IOException {
        Lane lane = lanes.get(friend.address);
        if (lane == null) {
            return;
        }
        switch (word.optString("word")) {
            case "look" -> {
                if (friend.may("look")) {
                    lane.say(Wire.of("word", "health", "health", health()));
                }
            }
            case "health" -> {
                lane.health = word.optJSONObject("health");
                changed();
            }
            case "clip" -> {
                if (friend.may("clipboard")) {
                    put(word.optBoolean("picture"), Base64.decode(word.optString("data"), Base64.DEFAULT));
                }
            }
            case "open" -> {
                String url = word.optString("url");
                if (friend.may("links") && Wire.isLink(url)) {
                    open(friend, url);
                }
            }
            case "offer" -> {
                String id = word.optString("id");
                long size = word.optLong("size", -1);
                if (friend.may("files") && id.matches("[0-9a-f]{64}") && size >= 0) {
                    String name = plain(word.optString("name"));
                    offered.put(id, new Offered(friend, name, size));
                    notices.offer(friend.name, id, name, size);
                }
            }
            case "take" -> {
                String id = word.optString("id");
                Given file = given.get(id);
                if (file != null && file.to.address.equals(friend.address) && given.remove(id, file)) {
                    background(() -> give(id, file));
                }
            }
            case "notes" -> {
                if (friend.may("notes")) {
                    notes.receive(array(word, "notes"));
                    noted();
                }
            }
            case "plans" -> {
                if (friend.may("plans")) {
                    plans.shelf.receive(array(word, "plans"));
                    planned();
                }
            }
            case "found" -> {
                JSONObject found = word.optJSONObject("found");
                if (friend.may("plans") && found != null) {
                    found(friend, found);
                }
            }
            case "seen" -> {
                if (friend.may("plans")) {
                    Bells.seen(this, array(word, "keys"));
                }
            }
            case "notice" -> {
                JSONObject notice = word.optJSONObject("notice");
                if (friend.may("notices") && notice != null) {
                    notices.mirror(friend, notice);
                }
            }
            case "living" -> notices.living(friend, array(word, "living"));
            case "act" -> {
                if (friend.may("control")) {
                    act(word.optString("act"));
                }
            }
            case "carry" -> {
                JSONObject load = word.optJSONObject("load");
                lane.say(Wire.of("word", "carried", "id", load == null ? "" : load.optString("id"), "trouble", "a phone can not take it"));
            }
            case "bye" -> {
                drop(friend);
                notices.say(friend.name, "It has forgotten this phone");
            }
            default -> { }
        }
    }

    private static JSONArray array(JSONObject word, String name) {
        JSONArray array = word.optJSONArray(name);
        return array == null ? new JSONArray() : array;
    }

    private JSONObject health() {
        Intent battery = context.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        ActivityManager.MemoryInfo memory = new ActivityManager.MemoryInfo();
        context.getSystemService(ActivityManager.class).getMemoryInfo(memory);
        JSONObject health = Wire.of(
            "memory", (int) ((memory.totalMem - memory.availMem) * 100 / Math.max(1, memory.totalMem)),
            "uptime", SystemClock.elapsedRealtime() / 1000,
            "locked", context.getSystemService(KeyguardManager.class).isKeyguardLocked());
        if (battery != null) {
            int level = battery.getIntExtra(BatteryManager.EXTRA_LEVEL, 0) * 100 / Math.max(1, battery.getIntExtra(BatteryManager.EXTRA_SCALE, 100));
            try {
                health.put("battery", level).put("charging", battery.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0);
            } catch (JSONException error) {
                throw new IllegalStateException(error);
            }
        }
        return health;
    }

    private void put(boolean picture, byte[] bytes) throws IOException {
        ClipData clip;
        if (picture) {
            byte[] head = {(byte) 0x89, 'P', 'N', 'G'};
            if (bytes.length > PICTURE || bytes.length < 8 || !java.util.Arrays.equals(java.util.Arrays.copyOf(bytes, 4), head)) {
                throw new IOException("a picture that is not one");
            }
            // Of a new name each time, as a program may still read the one before.
            File dir = PictureProvider.dir(context);
            File[] old = dir.listFiles();
            if (old != null) {
                java.util.Arrays.sort(old, java.util.Comparator.comparingLong(File::lastModified).reversed());
                for (int i = 3; i < old.length; i++) {
                    old[i].delete();
                }
            }
            String name = System.currentTimeMillis() + ".png";
            try (OutputStream out = new FileOutputStream(new File(dir, name))) {
                out.write(bytes);
            }
            clip = ClipData.newUri(context.getContentResolver(), "picture", PictureProvider.uri(name));
        } else {
            if (bytes.length == 0 || bytes.length > TEXT) {
                throw new IOException("a clip of a wrong size");
            }
            clip = ClipData.newPlainText("text", new String(bytes, StandardCharsets.UTF_8));
        }
        main.post(() -> context.getSystemService(ClipboardManager.class).setPrimaryClip(clip));
    }

    private void open(Friend friend, String url) {
        main.post(() -> {
            if (seen) {
                try {
                    context.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                    return;
                } catch (android.content.ActivityNotFoundException error) {
                    Log.w(TAG, "nothing opens a link");
                }
            }
            notices.link(friend.name, url);
        });
    }

    private void act(String act) {
        Integer key = switch (act) {
            case "play" -> KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE;
            case "next" -> KeyEvent.KEYCODE_MEDIA_NEXT;
            case "previous" -> KeyEvent.KEYCODE_MEDIA_PREVIOUS;
            default -> null;
        };
        if (key != null) {
            AudioManager audio = context.getSystemService(AudioManager.class);
            audio.dispatchMediaKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, key));
            audio.dispatchMediaKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, key));
        }
    }

    // Getting to know each other.

    /** Calls a computer by its name or its address. The reason is told if it does not work. */
    void pair(String where, java.util.function.Consumer<String> failed) {
        background(() -> {
            String why = null;
            try {
                InetAddress found = null;
                for (InetAddress each : InetAddress.getAllByName(where)) {
                    if (each instanceof Inet4Address) {
                        found = each;
                    }
                }
                if (found == null) {
                    throw new java.net.UnknownHostException(where);
                }
                String own = Wire.random();
                try (Socket socket = Wire.reach(found.getHostAddress(), Wire.of("hello", "pair", "version", Wire.VERSION, "part", own))) {
                    String part = Wire.expect(socket, "part").optString("part");
                    if (part.length() != 64) {
                        throw new IOException("it says something else");
                    }
                    agree(socket, name(found, where), Wire.code(own, part), Wire.token(own, part), false);
                }
            } catch (java.net.UnknownHostException error) {
                why = "Tailscale does not know " + where;
            } catch (IOException error) {
                why = error.getMessage();
            }
            String told = why;
            main.post(() -> failed.accept(told));
        });
    }

    private void paired(Socket socket, String part) throws IOException {
        if (part.length() != 64) {
            throw new IOException("a wrong secret");
        }
        if (pairing != null) {
            Wire.refuse(socket, "It is busy");
            return;
        }
        String own = Wire.random();
        Wire.write(socket.getOutputStream(), Wire.of("answer", "part", "part", own));
        agree(socket, name(socket.getInetAddress(), null), Wire.code(part, own), Wire.token(part, own), true);
    }

    /** The short name in Tailscale. */
    private static String name(InetAddress address, String typed) {
        boolean number = typed == null || typed.matches("[0-9.]+");
        String name = number ? address.getCanonicalHostName() : typed;
        return name.equals(address.getHostAddress()) ? name : name.split("\\.")[0];
    }

    /** Both show the code, and both have to agree. */
    private void agree(Socket socket, String name, String code, String token, boolean theirs) throws IOException {
        Pairing talk = new Pairing(name, code);
        synchronized (this) {
            if (pairing != null) {
                throw new IOException("it is busy");
            }
            pairing = talk;
        }
        changed();
        // The window shows it itself.
        if (theirs && !seen) {
            notices.knock(name, code);
        }
        try {
            socket.setSoTimeout((int) PAIRING);
            background(() -> {
                try {
                    Wire.expect(socket, "agreed");
                    talk.said.offer("theirs");
                } catch (IOException error) {
                    talk.said.offer("!" + error.getMessage());
                }
            });
            boolean other = false;
            long until = System.nanoTime() + PAIRING * 1_000_000;
            while (!(talk.agreed && other)) {
                String said = talk.said.poll(until - System.nanoTime(), TimeUnit.NANOSECONDS);
                if (said == null) {
                    throw new IOException("nobody has agreed in time");
                }
                switch (said) {
                    case "mine" -> {
                        Wire.write(socket.getOutputStream(), Wire.of("answer", "agreed"));
                        talk.agreed = true;
                        changed();
                    }
                    case "theirs" -> other = true;
                    case "no" -> {
                        Wire.refuse(socket, "The other side said no");
                        return;
                    }
                    default -> throw new IOException(said.substring(1));
                }
            }
            String address = socket.getInetAddress().getHostAddress();
            Lane old = lanes.get(address);
            hold(new Friend(name, address, token, old == null ? null : old.friend.rights()));
            save();
        } catch (InterruptedException error) {
            throw new IOException("it was stopped", error);
        } finally {
            pairing = null;
            notices.knocked();
            changed();
        }
    }

    // Files.

    /** Offers a file. It is opened now, as the right to read it ends with the window that has it. */
    void offer(Lane lane, Uri uri) throws IOException {
        ContentResolver resolver = context.getContentResolver();
        String name = null;
        try (android.database.Cursor about = resolver.query(uri, new String[] {android.provider.OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (about != null && about.moveToFirst()) {
                name = about.getString(0);
            }
        } catch (RuntimeException error) {
            Log.w(TAG, "a file without a name", error);
        }
        if (name == null) {
            name = uri.getLastPathSegment() == null ? "file" : uri.getLastPathSegment();
        }
        ParcelFileDescriptor file = resolver.openFileDescriptor(uri, "r");
        if (file == null) {
            throw new IOException("it can not be read");
        }
        if (file.getStatSize() < 0) {
            // It comes from the network and has no size yet.
            File copy = File.createTempFile("offer", null, context.getCacheDir());
            try (InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(file); OutputStream out = new FileOutputStream(copy)) {
                FileUtils.copy(in, out);
            }
            file = ParcelFileDescriptor.open(copy, ParcelFileDescriptor.MODE_READ_ONLY);
            // It is gone from the disk when it is closed.
            copy.delete();
        }
        String id = Wire.random();
        given.put(id, new Given(lane.friend, plain(name), file));
        if (!lane.say(Wire.of("word", "offer", "id", id, "name", plain(name), "size", file.getStatSize()))) {
            given.remove(id);
            file.close();
            throw new IOException(lane.friend.name + " is not there");
        }
    }

    private void give(String id, Given file) {
        try (InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(file.file);
            Socket socket = Wire.reach(file.to.address, Wire.of("hello", "file", "version", Wire.VERSION, "token", file.to.token, "id", id))) {
            Wire.expect(socket, "welcome");
            FileUtils.copy(in, socket.getOutputStream());
            socket.shutdownOutput();
            socket.setSoTimeout(Wire.SILENCE);
            Wire.expect(socket, "got");
            notices.say(file.to.name + " has it", file.name);
        } catch (IOException error) {
            notices.say("Not sent to " + file.to.name, String.valueOf(error.getMessage()));
        }
    }

    /** The person wants the file that was offered. */
    void want(String id) {
        Offered file = offered.get(id);
        if (file == null) {
            notices.say("Not saved", "It is not offered any more");
            return;
        }
        Lane lane = lanes.get(file.from.address);
        if (lane == null || !lane.say(Wire.of("word", "take", "id", id))) {
            notices.say("Not saved", file.from.name + " is not there");
        }
    }

    private void take(Socket socket, Friend friend, String id) throws IOException {
        Offered file = offered.get(id);
        if (file == null || !file.from.address.equals(friend.address) || !offered.remove(id, file)) {
            Wire.refuse(socket, "Nobody waits for it");
            return;
        }
        Wire.write(socket.getOutputStream(), Wire.of("answer", "welcome"));
        socket.setSoTimeout(Wire.SILENCE);
        ContentResolver resolver = context.getContentResolver();
        ContentValues about = new ContentValues();
        about.put(MediaStore.Downloads.DISPLAY_NAME, file.name);
        about.put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS);
        about.put(MediaStore.Downloads.IS_PENDING, 1);
        Uri uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, about);
        try {
            if (uri == null) {
                throw new IOException("there is no place for it");
            }
            try (OutputStream out = resolver.openOutputStream(uri)) {
                InputStream in = socket.getInputStream();
                byte[] bytes = new byte[256 * 1024];
                long left = file.size;
                while (left > 0) {
                    int count = in.read(bytes, 0, (int) Math.min(bytes.length, left));
                    if (count < 0) {
                        throw new IOException("it was cut off");
                    }
                    out.write(bytes, 0, count);
                    left -= count;
                }
            }
            about.clear();
            about.put(MediaStore.Downloads.IS_PENDING, 0);
            resolver.update(uri, about, null, null);
        } catch (IOException | RuntimeException error) {
            if (uri != null) {
                resolver.delete(uri, null, null);
            }
            notices.say(file.name + " did not come", String.valueOf(error.getMessage()));
            Wire.refuse(socket, "It was not saved");
            return;
        }
        Wire.write(socket.getOutputStream(), Wire.of("answer", "got"));
        notices.saved(friend.name, file.name, uri, resolver.getType(uri));
    }

    /** A name without folders and letters that nobody sees. */
    private static String plain(String name) {
        String plain = name.replaceAll("[\\p{Cntrl}/\\\\]", "_").replaceAll("^[. ]+", "").trim();
        if (plain.length() > 120) {
            plain = plain.substring(plain.length() - 120);
        }
        return plain.isEmpty() ? "file" : plain;
    }

    // What is sent.

    /** A link is opened there, and other words go to its clipboard. */
    boolean text(Lane lane, String text) {
        String trimmed = text.trim();
        if (Wire.isLink(trimmed)) {
            return lane.say(Wire.of("word", "open", "url", trimmed));
        }
        return clip(lane, text);
    }

    boolean clip(Lane lane, String text) {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        return bytes.length > 0 && bytes.length <= TEXT && lane.say(Wire.of("word", "clip", "picture", false, "data", Base64.encodeToString(bytes, Base64.NO_WRAP)));
    }

    /** Whether a picture was copied, and not words. */
    boolean isPicture(ClipData clip) {
        Uri uri = clip == null || clip.getItemCount() == 0 ? null : clip.getItemAt(0).getUri();
        if (uri == null) {
            return false;
        }
        try {
            return clip.getDescription().hasMimeType("image/*") || String.valueOf(context.getContentResolver().getType(uri)).startsWith("image/");
        } catch (RuntimeException error) {
            return false;
        }
    }

    /** Puts a picture into the clipboard there, and tells how it went. It takes a while, so not on the main thread. */
    String picture(Lane lane, Uri uri) {
        try {
            String data = Base64.encodeToString(png(uri), Base64.NO_WRAP);
            boolean said = lane.say(Wire.of("word", "clip", "picture", true, "data", data));
            return said ? "In the clipboard of " + lane.friend.name : "Not sent, the connection is lost";
        } catch (IOException | RuntimeException | OutOfMemoryError error) {
            Log.w(TAG, "the picture is not sent", error);
            return "Not sent, the picture can not be read";
        }
    }

    // Plans out of a picture. A computer has the model, and the plans come from there as all of them do.

    boolean reads() {
        return reading != null;
    }

    /** Sends it to a computer to be read, and tells how it went. Not on the main thread. */
    String read(Uri uri) {
        if (reads()) {
            return "The last picture is still read";
        }
        try {
            Bitmap picture = ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.getContentResolver(), uri), (decoder, info, source) -> {
                int width = info.getSize().getWidth();
                int height = info.getSize().getHeight();
                double scale = (double) SIDE / Math.max(width, height);
                if (scale < 1) {
                    decoder.setTargetSize(Math.max(1, (int) (width * scale)), Math.max(1, (int) (height * scale)));
                }
                decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB));
            });
            // What is clear is white, as on paper.
            Bitmap plain = Bitmap.createBitmap(picture.getWidth(), picture.getHeight(), Bitmap.Config.ARGB_8888);
            android.graphics.Canvas canvas = new android.graphics.Canvas(plain);
            canvas.drawColor(0xffffffff);
            canvas.drawBitmap(picture, 0, 0, null);
            ByteArrayOutputStream to = new ByteArrayOutputStream();
            if (!plain.compress(Bitmap.CompressFormat.JPEG, 90, to)) {
                throw new IOException("it does not become JPEG");
            }
            return ask(Base64.encodeToString(to.toByteArray(), Base64.NO_WRAP), List.of());
        } catch (IOException | RuntimeException | OutOfMemoryError error) {
            Log.w(TAG, "the picture is not read", error);
            return "The picture can not be read";
        }
    }

    private synchronized String ask(String data, List<String> before) {
        for (Lane lane : online()) {
            String address = lane.friend.address;
            if (before.contains(address) || !lane.friend.may("plans")) {
                continue;
            }
            List<String> asked = new ArrayList<>(before);
            asked.add(address);
            Reading now = new Reading(Wire.random(), data, asked);
            reading = now;
            if (lane.say(Wire.of("word", "read", "number", now.number, "data", data))) {
                main.postDelayed(() -> {
                    if (reading == now) {
                        reading = null;
                        notices.say("The picture is not read", "The computer does not answer");
                        changed();
                    }
                }, READS);
                changed();
                return lane.friend.name + " reads the picture...";
            }
        }
        reading = null;
        changed();
        return before.isEmpty() ? "No computer is there to read it" : "No computer has a model that sees pictures";
    }

    private void found(Friend friend, JSONObject found) {
        Reading was = reading;
        if (was == null || !was.number.equals(found.optString("number")) || !was.asked.get(was.asked.size() - 1).equals(friend.address)) {
            return;
        }
        reading = null;
        if (found.optBoolean("blind")) {
            String told = ask(was.data, was.asked);
            if (!reads()) {
                notices.say("The picture is not read", told);
            }
            return;
        }
        String trouble = found.isNull("trouble") ? "" : found.optString("trouble");
        List<String> ids = new ArrayList<>();
        JSONArray all = array(found, "plans");
        for (int i = 0; i < all.length(); i++) {
            if (plans.get(all.optString(i)) != null) {
                ids.add(all.optString(i));
            }
        }
        if (!trouble.isEmpty()) {
            notices.say("The picture is not read", trouble.length() > 200 ? trouble.substring(0, 200) : trouble);
        } else if (ids.isEmpty()) {
            notices.say("Nothing to plan", "No event was found in the picture");
        } else {
            main.post(() -> {
                if (seen && ids.size() == 1) {
                    context.startActivity(new Intent(context, EventActivity.class).putExtra("plan", ids.get(0)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                } else {
                    ids.forEach(notices::planned);
                }
            });
        }
        changed();
    }

    /** The computers take only PNG. One that fits goes as it is, and everything else is made anew. */
    private byte[] png(Uri uri) throws IOException {
        ContentResolver resolver = context.getContentResolver();
        try (InputStream from = resolver.openInputStream(uri)) {
            if (from == null) {
                throw new IOException("nothing is there");
            }
            byte[] ready = ready(from);
            if (ready != null) {
                return ready;
            }
        }
        Bitmap picture = ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver, uri), (decoder, info, source) -> {
            int width = info.getSize().getWidth();
            int height = info.getSize().getHeight();
            double scale = Math.sqrt(PIXELS / ((double) width * height));
            if (scale < 1) {
                decoder.setTargetSize(Math.max(1, (int) (width * scale)), Math.max(1, (int) (height * scale)));
            }
            decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB));
        });
        if (picture.getConfig() != Bitmap.Config.ARGB_8888) {
            picture = picture.copy(Bitmap.Config.ARGB_8888, false);
        }
        while (true) {
            ByteArrayOutputStream to = new ByteArrayOutputStream();
            if (!picture.compress(Bitmap.CompressFormat.PNG, 100, to)) {
                throw new IOException("it does not become PNG");
            }
            if (to.size() <= PICTURE) {
                return to.toByteArray();
            }
            // Smaller pictures have more bytes in a pixel, so a little less than it should be.
            double scale = Math.sqrt((double) PICTURE / to.size()) * 0.9;
            picture = Bitmap.createScaledBitmap(picture, Math.max(1, (int) (picture.getWidth() * scale)), Math.max(1, (int) (picture.getHeight() * scale)), true);
        }
    }

    /** All of it if it is PNG and fits, or nothing. */
    private static byte[] ready(InputStream from) throws IOException {
        ByteArrayOutputStream to = new ByteArrayOutputStream();
        byte[] part = new byte[64 * 1024];
        boolean known = false;
        int count;
        while ((count = from.read(part)) >= 0) {
            to.write(part, 0, count);
            if (!known && to.size() >= PNG.length) {
                if (!java.util.Arrays.equals(java.util.Arrays.copyOf(to.toByteArray(), PNG.length), PNG)) {
                    return null;
                }
                known = true;
            }
            if (to.size() > PICTURE) {
                return null;
            }
        }
        return known ? to.toByteArray() : null;
    }

    static void background(Runnable task) {
        Thread thread = new Thread(task, "task");
        thread.setDaemon(true);
        thread.start();
    }
}
