package chili.link;

import android.app.Activity;
import android.graphics.Insets;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.WindowInsets;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The page of a note. What is written is kept a moment later. */
public final class NoteActivity extends Activity {
    private static final long SAVES = 1_000;

    private final Runnable watcher = this::follow;
    private final Runnable saves = this::save;
    private Core core;
    private EditText page;
    private String id;
    /** The words as they are kept. */
    private String base = "";
    private boolean gone;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        core = Core.get(this);
        Look look = new Look(this);
        id = state != null ? state.getString("note") : getIntent().getStringExtra("note");
        Shelf.Item note = core.notes.get(id);
        base = note == null ? "" : note.text();

        page = look.field("Write");
        page.setBackground(look.plate());
        page.setPadding(look.dp(16), look.dp(14), look.dp(16), look.dp(14));
        page.setGravity(Gravity.TOP);
        page.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        // The page keeps what was not saved over a turn of the phone.
        page.setId(android.R.id.edit);
        page.setText(base);
        page.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence text, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence text, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable text) {
                core.main.removeCallbacks(saves);
                core.main.postDelayed(saves, SAVES);
            }
        });
        Key remove = new Key(this, look, "delete", "Delete", () -> {
            gone = true;
            if (id != null) {
                core.notes.remove(id);
                core.noted();
            }
            finish();
        }).holds();
        LinearLayout head = look.row();
        head.addView(new Key(this, look, "arrow_back", "Back", this::finish), look.sized(52, 48));
        TextView name = look.line("NOTE", 17, look.text);
        name.setPadding(look.dp(14), 0, 0, 0);
        head.addView(name, Look.rest());
        head.addView(remove, look.sized(52, 48));
        LinearLayout all = look.column();
        head.setPadding(look.dp(Look.SIDE), look.dp(Look.NEAR), look.dp(Look.SIDE), look.dp(Look.NEAR));
        all.addView(head);
        LinearLayout.LayoutParams rest = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1);
        rest.leftMargin = rest.rightMargin = rest.bottomMargin = look.dp(Look.SIDE);
        all.setBackground(look.ground());
        all.addView(page, rest);
        all.setOnApplyWindowInsetsListener((view, insets) -> {
            Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return WindowInsets.CONSUMED;
        });
        getWindow().setDecorFitsSystemWindows(false);
        setContentView(all);
        if (note == null) {
            page.requestFocus();
            getWindow().setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE | android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        }
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        save();
        super.onSaveInstanceState(state);
        state.putString("note", id);
    }

    @Override
    protected void onResume() {
        super.onResume();
        core.watch(watcher);
        follow();
    }

    @Override
    protected void onPause() {
        super.onPause();
        core.unwatch(watcher);
        core.main.removeCallbacks(saves);
        save();
    }

    private void save() {
        String text = page.getText().toString();
        if (gone || text.equals(base)) {
            return;
        }
        Shelf.Item note = core.notes.get(id);
        if (text.isBlank()) {
            if (note != null && isFinishing()) {
                core.notes.remove(id);
                core.noted();
            }
            return;
        }
        // Another device was faster, and its words are not to be lost.
        boolean other = note != null && !note.text().equals(base);
        id = core.notes.put(note == null || other ? null : id, text);
        base = text;
        core.noted();
    }

    /** Another device has written in this note. */
    private void follow() {
        Shelf.Item note = core.notes.get(id);
        if (note == null || note.text().equals(base)) {
            return;
        }
        if (page.getText().toString().equals(base)) {
            base = note.text();
            int caret = Math.min(page.getSelectionStart(), base.length());
            page.setText(base);
            page.setSelection(Math.max(0, caret));
            core.main.removeCallbacks(saves);
        } else {
            save();
        }
    }
}
