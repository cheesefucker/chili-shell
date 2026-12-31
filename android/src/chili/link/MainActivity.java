package chili.link;

import android.Manifest;
import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.PowerManager;
import android.provider.Settings;
import android.text.InputType;
import android.view.View;
import android.view.WindowInsets;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

import org.json.JSONObject;

/** The calendar, the notes, and the computers: how they are, and what can be done with them. */
public final class MainActivity extends Activity {
    private static final int PICK = 1;
    private static final int PICTURE = 2;
    private static final int PLAN = 3;
    private static final long LOOK = 3_000;

    /** What changes in a card without a new one. */
    private record Card(String address, TextView state, LinearLayout health, Meter[] meters, TextView title, TextView artist, Key play, View player, Key alerts, Key server) {}

    private final Runnable watcher = this::refresh;
    private final Runnable looks = this::look;
    private final Set<String> open = new HashSet<>();
    private final List<Card> cards = new ArrayList<>();
    private Core core;
    private Look look;
    private LinearLayout list;
    private LinearLayout adding;
    private EditText where;
    private TextView failed;
    private Toggle power;
    private View switched;
    private String shape = "";
    private String picking;
    private boolean calling;
    /** The pages, and which one is seen. */
    private final View[] pages = new View[3];
    private Tabs tabs;
    private DaysPage days;
    private NotesPage notes;
    private int page;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        core = Core.get(this);
        look = new Look(this);
        picking = state == null ? null : state.getString("picking");

        LinearLayout all = look.column();
        int side = look.dp(Look.SIDE);
        all.setPadding(side, look.dp(Look.NEAR), side, look.dp(Look.GAP));

        TextView mark = look.icon("chili", 26, look.accent);
        TextView name = look.line("CHILI LINK", 17, look.text);
        name.setPadding(look.dp(10), 0, 0, 0);
        power = new Toggle(this, look, false);
        LinearLayout head = look.row(mark);
        head.addView(name, Look.rest());
        head.addView(power);
        head.setMinimumHeight(look.dp(Look.HEAD));
        switched = head;
        look.sinks(head).setOnClickListener(view -> {
            power.thud();
            core.enable(!core.enabled());
            refresh();
        });
        all.addView(head);

        list = look.column();
        all.addView(list);

        adding = look.column();
        where = new EditText(this);
        where.setHint("Its name in Tailscale");
        where.setTypeface(name.getTypeface());
        where.setTextSize(15);
        where.setTextColor(look.text);
        where.setHintTextColor(look.dull);
        where.setSingleLine(true);
        where.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        where.setImeOptions(EditorInfo.IME_ACTION_GO);
        where.setBackground(look.box(look.surface, look.edge));
        where.setPadding(look.dp(12), 0, look.dp(12), 0);
        where.setMinHeight(look.dp(50));
        where.setOnEditorActionListener((view, action, event) -> {
            pair();
            return true;
        });
        LinearLayout ask = look.row();
        ask.addView(where, new LinearLayout.LayoutParams(0, look.dp(50), 1));
        LinearLayout.LayoutParams beside = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        beside.leftMargin = look.dp(8);
        beside.width = look.dp(60);
        ask.addView(new Key(this, look, "link", "Pair", this::pair).lit(true), beside);
        failed = look.words("", 13, look.dull);
        adding.addView(look.line("ADD A COMPUTER", 13, look.dull));
        adding.addView(ask, look.wide(Look.NEAR));
        adding.addView(failed, look.wide(8));
        all.addView(adding, look.wide(Look.GAP));

        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(all);
        days = new DaysPage(this, core, look, this::pickPlan);
        notes = new NotesPage(this, core, look);
        pages[0] = days.view;
        pages[1] = notes.view;
        pages[2] = scroll;
        FrameLayout middle = new FrameLayout(this);
        for (View each : pages) {
            middle.addView(each);
        }
        tabs = new Tabs(this, look, this::turn, "calendar_month", "edit_note", "computer");
        LinearLayout foot = look.column();
        foot.setPadding(side, look.dp(6), side, look.dp(Look.NEAR));
        foot.addView(tabs);
        LinearLayout whole = look.column();
        whole.addView(middle, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1));
        whole.addView(foot);
        whole.setOnApplyWindowInsetsListener((view, insets) -> {
            Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            // Over the keyboard there is no room for them.
            days.typing(insets.isVisible(WindowInsets.Type.ime()));
            foot.setVisibility(insets.isVisible(WindowInsets.Type.ime()) ? View.GONE : View.VISIBLE);
            return WindowInsets.CONSUMED;
        });
        getWindow().setDecorFitsSystemWindows(false);
        setContentView(whole);
        whole.setBackground(look.ground());
        page = state != null ? state.getInt("page") : getPreferences(MODE_PRIVATE).getInt("page", core.lanes().isEmpty() ? 2 : 0);
        for (int i = 0; i < pages.length; i++) {
            pages[i].setVisibility(i == page ? View.VISIBLE : View.GONE);
        }
        tabs.show(page, true);
        if (state != null) {
            days.restore(state);
        }
        follow(getIntent());

        if (core.enabled()) {
            LinkService.start(this);
        }
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 0);
        }
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putString("picking", picking);
        state.putInt("page", page);
        days.keep(state);
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (page != 0 || !days.retreat()) {
            super.onBackPressed();
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        follow(intent);
    }

    /** A reminder and the widget open their day. */
    private void follow(Intent intent) {
        String day = intent.getStringExtra("day");
        if (day != null) {
            days.leave();
            days.show(java.time.LocalDate.parse(day));
            turn(0);
            if (intent.getBooleanExtra("add", false)) {
                days.add();
            }
            String change = intent.getStringExtra("change");
            if (change != null) {
                days.change(change, java.time.LocalDate.parse(day), intent.getBooleanExtra("more", false));
                intent.removeExtra("change");
            }
            intent.removeExtra("day");
        }
    }

    /** The pages lie side by side, and come from there. */
    private void turn(int to) {
        if (to == page) {
            return;
        }
        View old = pages[page];
        View next = pages[to];
        float way = Math.signum(to - page) * Math.max(1, old.getWidth());
        page = to;
        getPreferences(MODE_PRIVATE).edit().putInt("page", to).apply();
        for (View each : pages) {
            each.animate().cancel();
            each.setVisibility(each == old || each == next ? View.VISIBLE : View.GONE);
        }
        next.setTranslationX(way);
        next.setAlpha(1);
        next.animate().translationX(0).setDuration(330).setInterpolator(new android.view.animation.OvershootInterpolator(0.7f)).withEndAction(null).start();
        old.animate().translationX(-way).setDuration(230).withEndAction(() -> {
            if (old != pages[page]) {
                old.setVisibility(View.GONE);
            }
            old.setTranslationX(0);
        }).start();
        tabs.show(to, false);
        getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(next.getWindowToken(), 0);
        refresh();
    }

    @Override
    protected void onResume() {
        super.onResume();
        core.seen = true;
        core.watch(watcher);
        core.wake();
        shape = "";
        refresh();
        look();
    }

    @Override
    protected void onPause() {
        super.onPause();
        core.seen = false;
        core.unwatch(watcher);
        core.main.removeCallbacks(looks);
        notes.settle();
    }

    private void look() {
        for (Lane lane : core.online()) {
            lane.say(Wire.of("word", "look"));
        }
        core.main.removeCallbacks(looks);
        core.main.postDelayed(looks, LOOK);
    }

    private void pair() {
        String text = where.getText().toString().trim();
        if (text.isEmpty() || calling) {
            return;
        }
        if (!core.enabled()) {
            failed.setText("Turn the link on first");
            return;
        }
        calling = true;
        failed.setText("Calling it...");
        core.pair(text, why -> {
            calling = false;
            failed.setText(why == null ? "" : why);
            if (why == null) {
                where.setText("");
            }
        });
    }

    // The list. It is made anew only when there is something else in it, so that a tap is not lost.

    private void refresh() {
        days.refresh();
        notes.refresh();
        Core.Pairing pairing = core.pairing;
        List<Lane> lanes = core.lanes();
        boolean rests = getSystemService(PowerManager.class).isIgnoringBatteryOptimizations(getPackageName());
        StringBuilder now = new StringBuilder().append(core.enabled()).append(core.trouble).append(rests).append(open);
        if (pairing != null) {
            now.append(pairing.code).append(pairing.agreed);
        }
        for (Lane lane : lanes) {
            now.append('|').append(lane.friend.address).append(lane.friend.token).append(lane.online);
            // They are seen only there, and a card that stays keeps its keys in motion.
            if (open.contains(lane.friend.address)) {
                now.append(lane.friend.rights());
            }
        }
        if (!shape.contentEquals(now)) {
            shape = now.toString();
            power.show(core.enabled());
            switched.setContentDescription(core.enabled() ? "The link is on" : "The link is off");
            list.removeAllViews();
            cards.clear();
            if (core.enabled() && !core.trouble.isEmpty()) {
                list.addView(look.words(core.trouble, 14, look.error), look.wide(Look.NEAR));
            }
            if (pairing != null) {
                list.addView(pairing(pairing), look.wide(Look.NEAR));
            }
            for (Lane lane : lanes) {
                list.addView(card(lane), look.wide(Look.NEAR));
            }
            if (lanes.isEmpty() && pairing == null) {
                String help = "Press Pair at this phone in the settings of chili-shell, on the page Devices, or type the name of the computer here. Both need Tailscale with the same account.";
                list.addView(look.words(help, 14, look.dull), look.wide(Look.NEAR));
            }
            if (!rests && !lanes.isEmpty()) {
                LinearLayout row = look.row(look.icon("bolt", 24, look.accent));
                TextView words = look.words("The phone puts the link to sleep. Let it work in the background", 13, look.text);
                words.setPadding(look.dp(12), 0, look.dp(12), 0);
                row.addView(words, Look.rest());
                row.addView(new Toggle(this, look, false).show(false));
                int room = look.dp(16);
                row.setPadding(room, room, room, room);
                row.setBackground(look.plate());
                look.sinks(row).setOnClickListener(view -> unleash());
                list.addView(row, look.wide(Look.NEAR));
            }
            adding.setVisibility(pairing == null ? View.VISIBLE : View.GONE);
        }
        for (Card card : cards) {
            Lane lane = core.lane(card.address);
            if (lane != null) {
                fill(card, lane);
            }
        }
    }

    private void unleash() {
        startActivity(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:" + getPackageName())));
    }

    private LinearLayout plate() {
        LinearLayout plate = look.column();
        int room = look.dp(16);
        plate.setPadding(room, room, room, room);
        plate.setBackground(look.plate());
        return plate;
    }

    private View pairing(Core.Pairing pairing) {
        LinearLayout plate = plate();
        plate.addView(look.line("Pair with " + pairing.name, 15, look.text));
        plate.addView(look.words(pairing.agreed ? "Agree on the computer too" : "Is the same code on both screens?", 13, look.dull), look.wide(4));
        plate.addView(look.line(pairing.code, 40, look.accent), look.wide(8));
        if (!pairing.agreed) {
            Key yes = new Key(this, look, "check", "The same", () -> pairing.decide(true)).lit(true);
            plate.addView(look.even(new Key(this, look, "close", "Another one", () -> pairing.decide(false)), yes), look.wide(12));
        }
        return plate;
    }

    private View card(Lane lane) {
        Friend friend = lane.friend;
        LinearLayout plate = plate();
        TextView state = look.line("", 13, look.dull);
        LinearLayout names = look.column();
        names.setPadding(look.dp(12), 0, 0, 0);
        names.addView(look.line(friend.name.toUpperCase(java.util.Locale.ROOT), 16, lane.online ? look.text : look.dull));
        names.addView(state);
        boolean more = open.contains(friend.address);
        LinearLayout head = look.row(look.icon("computer", 28, lane.online ? look.accent : look.dull));
        head.addView(names, Look.rest());
        head.addView(new Key(this, look, "tune", "What it may do", () -> {
            if (!open.remove(friend.address)) {
                open.add(friend.address);
            }
            refresh();
        }).lit(more), look.sized(50, 46));
        plate.addView(head);

        Meter[] meters = new Meter[4];
        LinearLayout health = look.row();
        for (int i = 0; i < meters.length; i++) {
            meters[i] = new Meter(this, look);
            meters[i].setVisibility(View.GONE);
            health.addView(meters[i], Look.rest());
        }
        plate.addView(health, look.wide(14));
        TextView title = look.line("", 15, look.text);
        TextView artist = look.line("", 13, look.dull);
        LinearLayout song = look.column();
        song.addView(title);
        song.addView(artist);
        LinearLayout player = look.row();
        player.addView(song, Look.rest());
        Key play = new Key(this, look, "pause", "Play or pause", () -> act(friend, "play"));
        Key[] keys = {new Key(this, look, "skip_previous", "Previous", () -> act(friend, "previous")), play, new Key(this, look, "skip_next", "Next", () -> act(friend, "next"))};
        for (Key key : keys) {
            LinearLayout.LayoutParams place = look.sized(48, 48);
            place.leftMargin = look.dp(6);
            player.addView(key, place);
        }
        player.setVisibility(View.GONE);
        plate.addView(player, look.wide(12));

        if (lane.online) {
            plate.addView(look.even(
                new Key(this, look, "touch_app", "Touchpad", () -> startActivity(new Intent(this, PadActivity.class).putExtra("to", friend.address))).caption("Touchpad"),
                new Key(this, look, "upload", "Send a file", () -> pick(friend)).caption("File"),
                new Key(this, look, "content_paste", "Clipboard to it", () -> startActivity(new Intent(this, SendActivity.class).setAction(SendActivity.CLIPBOARD).putExtra("to", friend.address))).caption("Clipboard"),
                new Key(this, look, "image", "A picture to its clipboard", () -> pickPicture(friend)).caption("Picture")), look.wide(14));
        }
        Key alerts = new Key(this, look, "notifications", "Its notifications", () -> hush(friend));
        Key server = null;
        if (lane.online) {
            server = new Key(this, look, "dns", "Server mode", () -> serve(friend)).caption("Server");
            // An older shell does not tell of the mode, and can not be asked for it.
            server.setVisibility(View.GONE);
            plate.addView(look.even(
                alerts,
                server,
                new Key(this, look, "lock", "Lock", () -> act(friend, "lock")).caption("Lock"),
                new Key(this, look, "bedtime", "Sleep", () -> act(friend, "sleep")).holds().caption("Sleep")), look.wide(8));
        } else {
            plate.addView(alerts, look.wide(14));
        }
        if (more) {
            for (String[] right : Friend.RIGHTS) {
                boolean on = friend.may(right[0]);
                LinearLayout row = look.row();
                row.addView(look.words(right[1], 14, on ? look.text : look.dull), Look.rest());
                Toggle toggle = new Toggle(this, look, false).show(on);
                row.addView(toggle);
                row.setMinimumHeight(look.dp(48));
                row.setContentDescription(right[1] + (on ? ", on" : ", off"));
                look.sinks(row).setOnClickListener(view -> {
                    toggle.show(!on);
                    toggle.thud();
                    toggle.postDelayed(() -> core.allow(friend, right[0], !on), 220);
                });
                plate.addView(row, look.wide(4));
            }
            plate.addView(new Key(this, look, "delete", "Forget this computer", () -> core.forget(friend)).holds().caption("Hold: forget this computer"), look.wide(10));
        }
        cards.add(new Card(friend.address, state, health, meters, title, artist, play, player, alerts, server));
        return plate;
    }

    /** Its notifications are not seen here any more, or are again. Those of the others stay as they are. */
    private void hush(Friend friend) {
        core.allow(friend, "notices", !friend.may("notices"));
    }

    /** Its screens go out while its programs work on, or are lit again. */
    private void serve(Friend friend) {
        Lane lane = core.lane(friend.address);
        if (lane != null && lane.health != null) {
            act(friend, lane.health.optBoolean("server") ? "light" : "serve");
        }
    }

    private void act(Friend friend, String act) {
        Lane lane = core.lane(friend.address);
        if (lane != null) {
            lane.say(Wire.of("word", "act", "act", act));
            // What it did is seen sooner.
            core.main.removeCallbacks(looks);
            core.main.postDelayed(looks, 400);
        }
    }

    private void fill(Card card, Lane lane) {
        JSONObject health = lane.health;
        String state;
        if (!core.enabled()) {
            state = "Turned off";
        } else if (lane.online) {
            state = "Connected" + (lane.ping > 0 ? ", " + lane.ping + " ms" : "") + (health != null && health.optBoolean("locked") ? ", locked" : "") + (health != null && health.optBoolean("server") ? ", server" : "");
        } else {
            state = lane.trouble.isEmpty() ? "Calling it..." : lane.trouble;
        }
        card.state.setText(state);
        boolean heard = lane.friend.may("notices");
        card.alerts.icon(heard ? "notifications" : "notifications_off").caption(heard ? "Alerts" : "Muted").lit(heard);
        card.alerts.setContentDescription(heard ? "Its notifications come here" : "Its notifications do not come here");
        if (card.server != null) {
            boolean serves = health != null && health.optBoolean("server");
            card.server.setVisibility(health != null && health.has("server") ? View.VISIBLE : View.GONE);
            card.server.lit(serves);
            card.server.setContentDescription(serves ? "The server mode is on" : "The server mode is off");
        }
        card.health.setVisibility(health == null ? View.GONE : View.VISIBLE);
        String title = health == null ? "" : health.optString("title");
        card.player.setVisibility(title.isEmpty() ? View.GONE : View.VISIBLE);
        if (health == null) {
            return;
        }
        card.title.setText(title);
        card.artist.setText(health.optString("artist"));
        card.play.icon(health.optBoolean("playing") ? "pause" : "play_arrow").lit(health.optBoolean("playing"));
        gauge(card.meters[0], health.isNull("temperature") ? "CPU" : "CPU " + health.optInt("temperature") + "°", health, "cpu", "", health.optInt("cpu") > 90, look.sky);
        gauge(card.meters[1], "Memory", health, "memory", "", health.optInt("memory") > 90, look.rose);
        gauge(card.meters[2], "GPU", health, "gpu", "", health.optInt("gpu") > 90, look.sun);
        boolean charging = health.optBoolean("charging");
        gauge(card.meters[3], "Battery", health, "battery", charging ? "+" : "", health.optInt("battery") < 15 && !charging, look.mint);
    }

    private static void gauge(Meter meter, String name, JSONObject health, String what, String more, boolean bad, int tone) {
        meter.setVisibility(health.isNull(what) ? View.GONE : View.VISIBLE);
        if (!health.isNull(what)) {
            meter.show(name, health.optInt(what), more, bad, tone);
        }
    }

    // Files.

    private void pick(Friend friend) {
        picking = friend.address;
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        startActivityForResult(intent, PICK);
    }

    /** One from the phone, for the clipboard of the computer. */
    private void pickPicture(Friend friend) {
        picking = friend.address;
        startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), PICTURE);
    }

    /** A picture that a computer reads plans from. */
    private void pickPlan() {
        startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), PLAN);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request == PLAN) {
            Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
            if (uri != null) {
                Core.background(() -> {
                    String told = core.read(uri);
                    core.main.post(() -> Toast.makeText(core.context, told, Toast.LENGTH_LONG).show());
                });
            }
            return;
        }
        Lane lane = core.lane(picking);
        if (result != RESULT_OK || data == null || lane == null) {
            return;
        }
        if (request == PICTURE && data.getData() != null) {
            Uri uri = data.getData();
            Toast.makeText(core.context, "Sending the picture...", Toast.LENGTH_SHORT).show();
            Core.background(() -> {
                String told = core.picture(lane, uri);
                core.main.post(() -> Toast.makeText(core.context, told, Toast.LENGTH_SHORT).show());
            });
            return;
        }
        if (request != PICK) {
            return;
        }
        List<Uri> files = new ArrayList<>();
        ClipData some = data.getClipData();
        if (some != null) {
            for (int i = 0; i < some.getItemCount(); i++) {
                files.add(some.getItemAt(i).getUri());
            }
        } else if (data.getData() != null) {
            files.add(data.getData());
        }
        Core.background(() -> {
            String told = files.size() == 1 ? "Offered, agree on " + lane.friend.name : files.size() + " files are offered";
            try {
                for (Uri file : files) {
                    core.offer(lane, file);
                }
            } catch (IOException | RuntimeException error) {
                told = "Not sent: " + error.getMessage();
            }
            String text = told;
            core.main.post(() -> Toast.makeText(core.context, text, Toast.LENGTH_SHORT).show());
        });
    }
}
