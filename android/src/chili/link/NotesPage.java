package chili.link;

import android.app.Activity;
import android.content.Intent;
import android.text.format.DateUtils;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.Comparator;
import java.util.List;

/** The notes, the newest first. One that is pulled to the side goes away, and can be brought back for a moment. */
final class NotesPage {
    private static final long BACK = 5_000;

    final View view;
    private final Activity activity;
    private final Core core;
    private final Look look;
    private final LinearLayout list;
    private final TextView count;
    private final Key undo;
    private final Runnable forget = this::settle;
    /** It is deleted when nobody has asked for it any more. */
    private String going;
    /** What is drawn, so that a tap is not lost. */
    private List<Shelf.Item> drawn;

    NotesPage(Activity activity, Core core, Look look) {
        this.activity = activity;
        this.core = core;
        this.look = look;
        LinearLayout all = look.column();
        int side = look.dp(Look.SIDE);
        all.setPadding(side, look.dp(Look.NEAR), side, look.dp(88));
        LinearLayout head = look.row();
        head.addView(look.line("NOTES", 17, look.text), Look.rest());
        count = look.line("", 14, look.dull);
        head.addView(count);
        head.setMinimumHeight(look.dp(Look.HEAD));
        all.addView(head);
        list = look.column();
        all.addView(list);
        ScrollView scroll = new ScrollView(activity);
        scroll.setVerticalScrollBarEnabled(false);
        scroll.addView(all);
        FrameLayout whole = new FrameLayout(activity);
        whole.addView(scroll);
        undo = new Key(activity, look, "undo", "Bring it back", this::undo);
        FrameLayout.LayoutParams left = new FrameLayout.LayoutParams(look.dp(96), look.dp(56), Gravity.BOTTOM | Gravity.START);
        left.setMargins(side, 0, 0, look.dp(6));
        whole.addView(undo, left);
        undo.setVisibility(View.GONE);
        Key add = new Key(activity, look, "add", "New note", () -> open(null)).lit(true);
        FrameLayout.LayoutParams right = new FrameLayout.LayoutParams(look.dp(96), look.dp(56), Gravity.BOTTOM | Gravity.END);
        right.setMargins(0, 0, side, look.dp(6));
        whole.addView(add, right);
        view = whole;
    }

    private void open(String id) {
        activity.startActivity(new Intent(activity, NoteActivity.class).putExtra("note", id));
    }

    private void remove(String id) {
        settle();
        going = id;
        undo.setVisibility(View.VISIBLE);
        undo.nudge();
        core.main.postDelayed(forget, BACK);
        refresh();
    }

    private void undo() {
        core.main.removeCallbacks(forget);
        going = null;
        undo.setVisibility(View.GONE);
        refresh();
    }

    /** What went away is gone for good. */
    void settle() {
        core.main.removeCallbacks(forget);
        undo.setVisibility(View.GONE);
        if (going != null) {
            String id = going;
            going = null;
            core.notes.remove(id);
            core.noted();
        }
    }

    void refresh() {
        List<Shelf.Item> notes = core.notes.live();
        notes.removeIf(note -> note.id().equals(going));
        notes.sort(Comparator.comparingLong(Shelf.Item::at).reversed());
        if (notes.equals(drawn)) {
            return;
        }
        drawn = notes;
        count.setText(notes.isEmpty() ? "" : String.valueOf(notes.size()));
        list.removeAllViews();
        if (notes.isEmpty()) {
            list.addView(look.words("Notes that you write here or on a computer are the same on both. The secret ones stay on the computer.", 14, look.dull), look.wide(Look.NEAR));
        }
        for (Shelf.Item note : notes) {
            List<String> lines = note.text().lines().map(String::strip).filter(line -> !line.isEmpty()).limit(4).collect(java.util.stream.Collectors.toList());
            LinearLayout plate = look.column();
            int room = look.dp(16);
            plate.setPadding(room, look.dp(13), room, look.dp(13));
            // Like paper of some colours: a note keeps its own.
            plate.setBackground(look.tinted(new int[] {look.sun, look.sky, look.rose, look.mint}[Math.floorMod(note.id().hashCode(), 4)]));
            LinearLayout head = look.row();
            head.addView(look.line(lines.isEmpty() ? "" : lines.get(0), 16, look.text), Look.rest());
            String when = DateUtils.getRelativeTimeSpanString(note.at() * 1000, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS, DateUtils.FORMAT_ABBREV_ALL).toString();
            TextView age = look.line(when, 11, look.dull);
            age.setPadding(look.dp(10), 0, 0, 0);
            head.addView(age);
            plate.addView(head);
            if (lines.size() > 1) {
                TextView rest = look.words(String.join("\n", lines.subList(1, lines.size())), 13, look.dull);
                rest.setMaxLines(3);
                rest.setEllipsize(android.text.TextUtils.TruncateAt.END);
                plate.addView(rest, look.wide(5));
            }
            if (note.twin()) {
                plate.addView(look.line("Written on two devices at once", 12, look.accent), look.wide(5));
            }
            look.sinks(plate).setOnClickListener(view -> open(note.id()));
            list.addView(new Swipe(activity, look, plate, () -> remove(note.id())), look.wide(Look.NEAR));
        }
    }
}
