package chili.link;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.util.Log;
import android.view.Gravity;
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
import java.time.LocalDate;

/** All that is known of a plan: when and where it is, the place on a map, a page, and notes. What is written is kept a moment later. */
public final class EventActivity extends Activity {
    private static final long SAVES = 1_000;

    private final Runnable watcher = this::follow;
    private final Runnable saves = this::save;
    private Core core;
    private Look look;
    private String id;
    private LocalDate day;
    /** The plan as it is kept. */
    private Plan base;
    private boolean writing;
    private boolean gone;
    private String looking;

    private TextView icon;
    private TextView name;
    private Key done;
    private EditText title;
    private TextView when;
    private TextView told;
    private View bells;
    private EditText place;
    private MapView map;
    private View nearer;
    private EditText link;
    private Key open;
    private EditText notes;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        core = Core.get(this);
        look = new Look(this);
        id = getIntent().getStringExtra("plan");
        base = core.plans.get(id);
        String at = getIntent().getStringExtra("day");
        if (base == null) {
            finish();
            return;
        }
        day = at != null ? LocalDate.parse(at) : base.day != null ? base.day : LocalDate.now();

        LinearLayout head = look.row();
        head.addView(new Key(this, look, "arrow_back", "Back", this::finish), look.sized(52, 48));
        icon = look.icon("alarm", 24, look.sky);
        icon.setPadding(look.dp(14), 0, 0, 0);
        head.addView(icon);
        name = look.line("", 17, look.text);
        name.setPadding(look.dp(10), 0, 0, 0);
        head.addView(name, Look.rest());
        done = new Key(this, look, "check", "Done", () -> {
            save();
            core.plans.done(id, base.done == null);
            core.planned();
        });
        LinearLayout.LayoutParams beside = look.sized(52, 48);
        beside.rightMargin = look.dp(8);
        head.addView(done, beside);
        head.addView(new Key(this, look, "delete", "Delete", () -> {
            gone = true;
            core.plans.shelf.remove(id);
            core.planned();
            finish();
        }).holds(), look.sized(52, 48));
        head.setPadding(look.dp(Look.SIDE), look.dp(Look.NEAR), look.dp(Look.SIDE), look.dp(Look.NEAR));

        LinearLayout page = look.column();
        page.setPadding(look.dp(Look.SIDE), 0, look.dp(Look.SIDE), look.dp(Look.SIDE));
        title = line("What is it?", InputType.TYPE_TEXT_FLAG_CAP_SENTENCES, 1);
        title.setTextSize(18);
        page.addView(title);

        when = look.words("", 16, look.text);
        page.addView(leads("schedule", when, false), look.wide(Look.NEAR));
        told = look.words("", 16, look.text);
        bells = leads("notifications", told, true);
        page.addView(bells, look.wide(0));

        place = line("Where is it?", InputType.TYPE_TEXT_FLAG_CAP_SENTENCES, 2);
        page.addView(place, look.wide(Look.NEAR));
        map = new MapView(this, look);
        look.sinks(map).setOnClickListener(view -> go());
        FrameLayout around = new FrameLayout(this);
        around.addView(map, new FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, look.dp(230)));
        LinearLayout zoom = look.column();
        zoom.addView(new Key(this, look, "+", "Nearer", () -> map.nearer(1)).letters(), look.sized(44, 42));
        LinearLayout.LayoutParams below = look.sized(44, 42);
        below.topMargin = look.dp(6);
        zoom.addView(new Key(this, look, "-", "Farther", () -> map.nearer(-1)).letters(), below);
        FrameLayout.LayoutParams corner = new FrameLayout.LayoutParams(FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.TOP | Gravity.START);
        corner.leftMargin = corner.topMargin = look.dp(8);
        nearer = zoom;
        around.addView(zoom, corner);
        page.addView(around, look.wide(Look.NEAR));

        link = line("A page or a call", InputType.TYPE_TEXT_VARIATION_URI, 1);
        open = new Key(this, look, "open_in_new", "Open it", () -> {
            String address = address();
            if (address != null) {
                view(new Intent(Intent.ACTION_VIEW, Uri.parse(address)));
            }
        });
        LinearLayout pair = look.row();
        pair.addView(link, Look.rest());
        LinearLayout.LayoutParams last = look.sized(56, 50);
        last.leftMargin = look.dp(8);
        pair.addView(open, last);
        page.addView(pair, look.wide(Look.NEAR));

        notes = look.field("Notes");
        notes.setBackground(look.plate());
        notes.setPadding(look.dp(16), look.dp(14), look.dp(16), look.dp(14));
        notes.setGravity(Gravity.TOP);
        notes.setMinHeight(look.dp(180));
        notes.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        written(notes);
        page.addView(notes, look.wide(Look.NEAR));

        ScrollView scroll = new ScrollView(this);
        scroll.setVerticalScrollBarEnabled(false);
        scroll.addView(page);
        LinearLayout all = look.column();
        all.addView(head);
        all.addView(scroll, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1));
        // Nobody has asked for the keyboard yet.
        all.setFocusableInTouchMode(true);
        all.setBackground(look.ground());
        all.setOnApplyWindowInsetsListener((view, insets) -> {
            Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return WindowInsets.CONSUMED;
        });
        getWindow().setDecorFitsSystemWindows(false);
        setContentView(all);
        fill(null);
    }

    /** A line that leads to where it is changed: when it is, or how often it comes and when it reminds. */
    private View leads(String icon, TextView words, boolean more) {
        LinearLayout row = look.row(look.cell(look.icon(icon, 22, look.dull)));
        words.setPadding(look.dp(14), 0, 0, 0);
        row.addView(words, Look.rest());
        row.addView(look.icon("chevron_right", 22, look.dull));
        row.setPadding(look.dp(12), look.dp(4), look.dp(8), look.dp(4));
        row.setMinimumHeight(look.dp(52));
        look.sinks(row).setOnClickListener(view -> {
            save();
            startActivity(new Intent(this, MainActivity.class).putExtra("day", day.toString()).putExtra("change", id).putExtra("more", more));
            finish();
        });
        return row;
    }

    private EditText line(String hint, int type, int most) {
        EditText line = look.field(hint);
        line.setInputType(InputType.TYPE_CLASS_TEXT | type);
        line.setImeOptions(EditorInfo.IME_ACTION_DONE);
        // Long words are broken, but Enter ends them.
        line.setSingleLine(most == 1);
        if (most > 1) {
            line.setHorizontallyScrolling(false);
            line.setMaxLines(most);
        }
        line.setOnFocusChangeListener((view, has) -> {
            if (!has) {
                save();
            }
        });
        line.setOnEditorActionListener((view, action, event) -> {
            save();
            view.clearFocus();
            getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(view.getWindowToken(), 0);
            place();
            return true;
        });
        written(line);
        return line;
    }

    private void written(EditText field) {
        // What is kept is on the shelf, and it is newer than what the window remembers.
        field.setSaveEnabled(false);
        field.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence text, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence text, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable text) {
                if (!writing) {
                    core.main.removeCallbacks(saves);
                    core.main.postDelayed(saves, SAVES);
                }
            }
        });
    }

    private static String words(EditText field) {
        return field.getText().toString().strip();
    }

    /** The address as a program can open it, or nothing if it is not one. */
    private String address() {
        String text = words(link);
        String whole = text.contains("://") || !text.contains(".") ? text : "https://" + text;
        return Plan.isPage(whole) ? whole : null;
    }

    private void set(EditText field, String text, String before) {
        // What is just written here is not taken away by another device.
        if (before != null && !words(field).equals(before.strip()) || words(field).equals(text.strip())) {
            return;
        }
        int caret = Math.min(Math.max(0, field.getSelectionStart()), text.length());
        field.setText(text);
        field.setSelection(Math.min(caret, field.length()));
    }

    /** Shows the plan as it is kept; the words of before tell what was changed here since then. */
    private void fill(Plan before) {
        writing = true;
        set(title, base.title, before == null ? null : before.title);
        set(place, base.place, before == null ? null : before.place);
        set(link, base.link, before == null ? null : before.link);
        set(notes, base.notes, before == null ? null : before.notes);
        writing = false;
        icon.setText(switch (base.kind) {
            case Plan.BIRTHDAY -> "cake";
            case Plan.TODO -> "check_box";
            case Plan.SHIFTS -> "work";
            default -> "alarm";
        });
        icon.setTextColor(look.tone(base));
        name.setText(switch (base.kind) {
            case Plan.BIRTHDAY -> "BIRTHDAY";
            case Plan.TODO -> "TO DO";
            case Plan.SHIFTS -> "WORK";
            default -> "EVENT";
        });
        done.setVisibility(base.kind.equals(Plan.TODO) ? View.VISIBLE : View.GONE);
        done.lit(base.done != null, look.tone(base));
        Draft draft = new Draft(id, base);
        when.setText(draft.when());
        told.setText(draft.more());
        bells.setVisibility(base.day == null ? View.GONE : View.VISIBLE);
        place();
    }

    /** The map, and the search for the place if nobody knows yet where it is. */
    private void place() {
        boolean written = !words(place).equals(base.place.strip());
        open.setVisibility(address() == null ? View.GONE : View.VISIBLE);
        int[] point = written ? null : base.point;
        nearer.setVisibility(point == null ? View.GONE : View.VISIBLE);
        if (point != null) {
            map.show(point, "The map is on its way");
        } else if (base.place.isBlank() && !written) {
            map.show(null, "A place is shown on a map");
        } else if (written || place.hasFocus()) {
            map.show(null, "It is looked for when you are done");
        } else if (Atlas.unknown(base.place)) {
            map.show(null, "This place is not on the map");
        } else {
            map.show(null, "Looking for the place");
            look();
        }
    }

    private void look() {
        String wanted = base.place;
        if (wanted.equals(looking)) {
            return;
        }
        looking = wanted;
        String plan = id;
        Core.background(() -> {
            int[] point = null;
            boolean failed = false;
            try {
                point = Atlas.find(wanted);
            } catch (IOException | RuntimeException error) {
                Log.i("chili", "the place is not found: " + error.getMessage());
                failed = true;
            }
            int[] at = point;
            boolean lost = failed;
            core.main.post(() -> {
                Plan now = core.plans.get(plan);
                if (at != null && now != null && now.place.equals(wanted) && now.point == null) {
                    now.point = at;
                    core.plans.put(plan, now);
                    core.planned();
                } else if (lost) {
                    looking = null;
                    map.show(null, "The map can not be read now");
                } else if (!isFinishing() && !isDestroyed()) {
                    place();
                }
            });
        });
    }

    /** Another app shows the way there. */
    private void go() {
        if (base.point == null) {
            return;
        }
        String at = base.point[0] / 1e5 + "," + base.point[1] / 1e5;
        Intent way = new Intent(Intent.ACTION_VIEW, Uri.parse("geo:" + at + "?q=" + at + "(" + Uri.encode(base.title) + ")"));
        try {
            startActivity(way);
        } catch (ActivityNotFoundException error) {
            view(new Intent(Intent.ACTION_VIEW, Uri.parse("https://www.openstreetmap.org/?mlat=" + base.point[0] / 1e5 + "&mlon=" + base.point[1] / 1e5 + "#map=17/" + base.point[0] / 1e5 + "/" + base.point[1] / 1e5)));
        }
    }

    private void view(Intent intent) {
        try {
            startActivity(intent);
        } catch (ActivityNotFoundException error) {
            Toast.makeText(this, "No app opens it", Toast.LENGTH_SHORT).show();
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        core.seen = true;
        core.watch(watcher);
        follow();
    }

    @Override
    protected void onPause() {
        super.onPause();
        core.seen = false;
        core.unwatch(watcher);
        save();
    }

    /** Writes down what has changed here. Only that: something else may have come from another device. */
    private void save() {
        core.main.removeCallbacks(saves);
        Plan now = gone || base == null ? null : core.plans.get(id);
        if (now == null) {
            return;
        }
        String before = now.write();
        String called = words(title);
        if (!called.isEmpty() && !called.equals(base.title.strip())) {
            now.title = called;
        }
        String where = words(place).replace('\n', ' ');
        if (!where.equals(base.place.strip())) {
            now.place = where;
            now.point = null;
        }
        if (!words(notes).equals(base.notes.strip())) {
            now.notes = words(notes);
        }
        String address = words(link).isEmpty() ? "" : address();
        if (address != null && !address.equals(base.link)) {
            now.link = address;
        }
        if (now.write().equals(before)) {
            return;
        }
        core.plans.put(id, now);
        base = now;
        core.planned();
        place();
    }

    /** Another device, or the calendar, has changed it. */
    private void follow() {
        Plan now = core.plans.get(id);
        if (now == null) {
            gone = true;
            finish();
            return;
        }
        Plan before = base;
        if (!now.write().equals(before.write())) {
            base = now;
            fill(before);
        } else {
            place();
        }
    }
}
