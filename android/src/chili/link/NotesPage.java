package chili.link;

import android.app.Activity;
import android.content.Intent;
import android.text.format.DateUtils;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;

import java.util.Comparator;
import java.util.List;

/** The notes, the newest first. */
final class NotesPage {
    final View view;
    private final Activity activity;
    private final Core core;
    private final Look look;
    private final LinearLayout list;
    /** What is drawn, so that a tap is not lost. */
    private List<Shelf.Item> drawn;

    NotesPage(Activity activity, Core core, Look look) {
        this.activity = activity;
        this.core = core;
        this.look = look;
        LinearLayout all = look.column();
        int side = look.dp(16);
        all.setPadding(side, side, side, side);
        LinearLayout head = look.row();
        head.addView(look.line("NOTES", 17, look.text), Look.rest());
        head.addView(look.key("add", "New note", () -> open(null)));
        all.addView(head);
        list = look.column();
        all.addView(list);
        ScrollView scroll = new ScrollView(activity);
        scroll.addView(all);
        view = scroll;
    }

    private void open(String id) {
        activity.startActivity(new Intent(activity, NoteActivity.class).putExtra("note", id));
    }

    void refresh() {
        List<Shelf.Item> notes = core.notes.live();
        notes.sort(Comparator.comparingLong(Shelf.Item::at).reversed());
        if (notes.equals(drawn)) {
            return;
        }
        drawn = notes;
        list.removeAllViews();
        if (notes.isEmpty()) {
            list.addView(look.words("Notes that you write here or on a computer are the same on both. The secret ones stay on the computer.", 14, look.dull), look.wide(16));
        }
        for (Shelf.Item note : notes) {
            List<String> lines = note.text().lines().map(String::strip).filter(line -> !line.isEmpty()).limit(2).toList();
            LinearLayout plate = look.column();
            int room = look.dp(14);
            plate.setPadding(room, room, room, room);
            plate.setBackground(look.touched(look.box(look.plate, look.edge)));
            plate.addView(look.line(lines.isEmpty() ? "" : lines.get(0), 16, look.text));
            String when = DateUtils.getRelativeTimeSpanString(note.at() * 1000, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString();
            plate.addView(look.line(when + (note.twin() ? ", written on two devices at once" : "") + (lines.size() > 1 ? "  " + lines.get(1) : ""), 13, look.dull), look.wide(4));
            plate.setOnClickListener(view -> open(note.id()));
            list.addView(plate, look.wide(10));
        }
    }
}
