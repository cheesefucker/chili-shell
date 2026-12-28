package chili.link;

import android.content.Context;
import android.util.AtomicFile;
import android.util.Log;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Words that are the same on all the devices: the notes, or the plans. The same as parts/shared.rs of the shell. */
final class Shelf {
    /** After this time every device has heard that one was thrown away. */
    private static final long FORGOTTEN = 400L * 24 * 60 * 60;

    /** One of them. It is never changed, but another one takes its place. */
    record Item(String id, String text, long at, long edited, Map<String, Long> clock, boolean gone, boolean twin) {
        static Item read(JSONObject from) {
            Map<String, Long> clock = new TreeMap<>();
            JSONObject counts = from.optJSONObject("clock");
            if (counts != null) {
                for (Iterator<String> names = counts.keys(); names.hasNext(); ) {
                    String name = names.next();
                    clock.put(name, counts.optLong(name));
                }
            }
            return new Item(from.optString("id"), from.optString("text"), from.optLong("at"), from.optLong("edited"), clock, from.optBoolean("gone"), from.optBoolean("twin"));
        }

        JSONObject write() {
            return Wire.of("id", id, "text", text, "at", at, "edited", edited, "clock", new JSONObject(clock), "gone", gone, "twin", twin);
        }

        /** It came from another device, and is to be looked at first. */
        boolean fits() {
            boolean counted = !clock.isEmpty() && clock.size() <= 64 && clock.keySet().stream().allMatch(Item::word);
            return word(id) && counted && (gone || !text.isBlank());
        }

        private static boolean word(String word) {
            return word.matches("[0-9A-Za-z]{1,64}");
        }
    }

    /** What stays of two of them, and another one if both were written to. */
    record Met(Item kept, Item spare) {}

    private final AtomicFile file;
    private final String me;
    /** Two that were written at once both stay. */
    private final boolean twins;
    private final Map<String, Item> items = new LinkedHashMap<>();
    private final Set<String> told = new LinkedHashSet<>();

    Shelf(Context context, String name, String me, boolean twins) {
        this.me = me;
        this.twins = twins;
        file = new AtomicFile(new File(context.getFilesDir(), name));
        try {
            JSONArray all = new JSONArray(new String(file.readFully(), StandardCharsets.UTF_8));
            for (int i = 0; i < all.length(); i++) {
                Item item = Item.read(all.getJSONObject(i));
                items.put(item.id, item);
            }
        } catch (java.io.FileNotFoundException error) {
            Log.i("chili", "nothing in " + name + " yet");
        } catch (IOException | JSONException error) {
            Log.e("chili", name + " can not be read", error);
        }
    }

    static long now() {
        return System.currentTimeMillis() / 1000;
    }

    synchronized List<Item> live() {
        List<Item> live = new ArrayList<>(items.values());
        live.removeIf(Item::gone);
        return live;
    }

    synchronized Item get(String id) {
        Item item = id == null ? null : items.get(id);
        return item == null || item.gone ? null : item;
    }

    /** Writes one, a new one without an id, and returns its id. */
    synchronized String put(String id, String text) {
        Item old = id == null ? null : items.get(id);
        if (old != null && !old.gone && old.text.equals(text)) {
            return id;
        }
        long now = now();
        String name = id == null ? Wire.random().substring(0, 24) : id;
        items.put(name, new Item(name, text, now, now, count(old), false, false));
        told.add(name);
        save();
        return name;
    }

    synchronized void remove(String id) {
        Item old = items.get(id);
        if (old != null) {
            long now = now();
            items.put(id, new Item(id, "", now, now, count(old), true, false));
            told.add(id);
            save();
        }
    }

    private Map<String, Long> count(Item old) {
        Map<String, Long> clock = new TreeMap<>(old == null ? Map.of() : old.clock);
        clock.merge(me, 1L, Long::sum);
        return clock;
    }

    private void save() {
        items.values().removeIf(item -> item.gone && item.at < now() - FORGOTTEN);
        JSONArray all = new JSONArray();
        for (Item item : items.values()) {
            all.put(item.write());
        }
        FileOutputStream to = null;
        try {
            to = file.startWrite();
            to.write(all.toString().getBytes(StandardCharsets.UTF_8));
            file.finishWrite(to);
        } catch (IOException error) {
            Log.e("chili", "it is not saved", error);
            file.failWrite(to);
        }
    }

    // What the devices tell each other.

    synchronized List<Item> all() {
        return new ArrayList<>(items.values());
    }

    /** What is to be told now; it is told once. */
    synchronized List<Item> news() {
        List<Item> news = new ArrayList<>();
        for (String id : told) {
            if (items.containsKey(id)) {
                news.add(items.get(id));
            }
        }
        told.clear();
        return news;
    }

    /** Those of another device. When there are none, it wants to hear all of these. Returns whether something is new. */
    synchronized boolean receive(JSONArray from) {
        if (from.length() == 0) {
            told.addAll(items.keySet());
            return false;
        }
        boolean changed = false;
        for (int i = 0; i < from.length(); i++) {
            JSONObject object = from.optJSONObject(i);
            Item theirs = object == null ? null : Item.read(object);
            if (theirs == null || !theirs.fits()) {
                continue;
            }
            Met met = meet(items.get(theirs.id), theirs);
            changed |= take(met.kept, theirs);
            if (twins && met.spare != null) {
                changed |= take(meet(items.get(met.spare.id), met.spare).kept, null);
            }
        }
        if (changed) {
            save();
        }
        return changed;
    }

    private boolean take(Item kept, Item theirs) {
        if (!kept.equals(theirs)) {
            // The other one does not know this yet.
            told.add(kept.id);
        }
        return !kept.equals(items.put(kept.id, kept));
    }

    // The rules. Every device comes to the same with them.

    /** Below zero if the second one knows of the first, above if it is the other way, 0 for the same, and nothing if neither does. */
    static Integer compare(Map<String, Long> a, Map<String, Long> b) {
        boolean first = more(a, b);
        boolean second = more(b, a);
        if (first && second) {
            return null;
        }
        return first ? 1 : second ? -1 : 0;
    }

    private static boolean more(Map<String, Long> a, Map<String, Long> b) {
        return a.entrySet().stream().anyMatch(one -> one.getValue() > b.getOrDefault(one.getKey(), 0L));
    }

    static Met meet(Item mine, Item theirs) {
        if (mine == null) {
            return new Met(theirs, null);
        }
        boolean same = mine.gone == theirs.gone && mine.text.equals(theirs.text);
        Integer order = compare(mine.clock, theirs.clock);
        if (order != null && order < 0) {
            return new Met(theirs, null);
        }
        if (order != null && (order > 0 || same)) {
            return new Met(mine, null);
        }
        boolean ours = rank(mine, theirs) >= 0;
        Item first = ours ? mine : theirs;
        Item second = ours ? theirs : mine;
        Map<String, Long> clock = new TreeMap<>(mine.clock);
        theirs.clock.forEach((name, count) -> clock.merge(name, count, Math::max));
        Item kept = new Item(first.id, first.text, first.at, first.edited, clock, first.gone, first.twin);
        // Words that were written win over a hand that threw them away.
        if (same || second.gone || second.text.isBlank()) {
            return new Met(kept, null);
        }
        return new Met(kept, new Item(number(second.id, second.text), second.text, second.at, second.edited, second.clock, false, true));
    }

    private static int rank(Item a, Item b) {
        int rank = Boolean.compare(!a.gone, !b.gone);
        rank = rank != 0 ? rank : Long.compare(a.edited, b.edited);
        rank = rank != 0 ? rank : Arrays.compareUnsigned(a.text.getBytes(StandardCharsets.UTF_8), b.text.getBytes(StandardCharsets.UTF_8));
        rank = rank != 0 ? rank : Long.compare(a.at, b.at);
        return rank != 0 ? rank : Boolean.compare(a.twin, b.twin);
    }

    /** The same on every device for the same words. */
    static String number(String... parts) {
        long sum = 0xcbf29ce484222325L;
        for (String part : parts) {
            for (byte one : part.getBytes(StandardCharsets.UTF_8)) {
                sum = (sum ^ (one & 0xff)) * 0x100000001b3L;
            }
            sum = (sum ^ 0xff) * 0x100000001b3L;
        }
        return String.format(java.util.Locale.ROOT, "%016x", sum);
    }
}
