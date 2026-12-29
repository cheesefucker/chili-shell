package chili.link;

import android.app.Activity;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.time.LocalDate;
import java.time.YearMonth;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** The calendar: a week, the ring of the chosen day with what comes next, and a few lines of the rest. A plan is drawn on the ring, or made in steps, each with one question. */
final class DaysPage {
    /** So far ahead it tells what comes. */
    private static final int AHEAD = 30;
    private static final int MOST = 20;
    /** So many lines are seen at once; more are a touch away. */
    private static final int FEW = 3;
    private static final String[][] KINDS = {
        {Plan.EVENT, "alarm", "Event"}, {Plan.TODO, "check_box", "To do"}, {Plan.BIRTHDAY, "cake", "Birthday"}, {Plan.SHIFTS, "work", "Work"},
    };
    private static final String[] WHENS = {"Hours", "All day", "Some day"};

    final View view;
    private final Activity activity;
    private final Core core;
    private final Look look;
    private final TextView title;
    private final Key back;
    private final Key unfold;
    private final MonthView days;
    private final Roller roller;
    private final Dial dial;
    private final View ring;
    private final LinearLayout list;
    private final ScrollView scroll;
    // The keys below: those of the day, and those of the plan that is written.
    private final LinearLayout rest;
    private final Key more;
    private final Key photo;
    private final LinearLayout bar;
    private final Key before;
    private final Key remove;
    private final Steps steps;
    private final Key next;
    // The questions.
    private final View[] pages = new View[4];
    private final Key[] kinds = new Key[KINDS.length];
    private final LinearLayout chips;
    private final Key[] whens = new Key[WHENS.length];
    private final TextView hint;
    private final LinearLayout turning;
    private final Knob[] knobs = new Knob[2];
    // How often it comes, and the reminders.
    private final TextView often;
    private final LinearLayout agains;
    private final Key[] again = new Key[Draft.AGAIN_TOLD.length];
    private final LinearLayout grid;
    private final List<Integer> laid = new ArrayList<>();
    private final EditText own;
    private final Key kind;
    private final EditText name;
    private final TextView when;
    private final TextView told;
    private final View bells;
    private final Key ends;
    private final Key cut;

    private Draft draft;
    private Draft.Page page = Draft.Page.NAME;
    /** All of the day is listed, and what comes after it. */
    private boolean all;
    /** The finger draws one that was not there. */
    private boolean fresh;
    /** The next day that is touched is the last one of the plan. */
    private boolean ending;
    private boolean writing;
    private YearMonth month = YearMonth.now();
    private LocalDate day = LocalDate.now();
    /** The day that was seen before the plan was begun; who leaves it comes back there. */
    private LocalDate came = day;
    /** Today, when it was drawn last. */
    private LocalDate drawn = day;
    /** What the list shows, so that a touch is not lost. */
    private String shape = "";
    /** So much is free for the list. */
    private int room;
    private final FrameLayout.LayoutParams round;
    /** How wide the ring is beside a plan that is written, and how wide while it is alone. */
    private final int small;
    private final int large;
    /** The keyboard leaves it only so much. */
    private final int tight;
    private boolean typing;
    /** How high the page is without the keyboard. */
    private int high;

    DaysPage(Activity activity, Core core, Look look, Runnable picture) {
        this.activity = activity;
        this.core = core;
        this.look = look;
        LinearLayout all = look.column();
        int side = look.dp(Look.SIDE);
        all.setPadding(side, look.dp(Look.NEAR), side, look.dp(Look.GAP));

        title = look.line("", 17, look.text);
        back = new Key(activity, look, "calendar_month", "To this day", () -> show(LocalDate.now()));
        unfold = new Key(activity, look, "expand_more", "Month", () -> unfold(days().folded()));
        LinearLayout head = look.row();
        head.addView(title, Look.rest());
        LinearLayout.LayoutParams first = look.sized(48, 46);
        first.rightMargin = look.dp(8);
        head.addView(back, first);
        head.addView(unfold, look.sized(48, 46));
        head.setMinimumHeight(look.dp(Look.HEAD));
        look.sinks(title).setOnClickListener(view -> unfold(days().folded()));
        all.addView(head);

        days = new MonthView(activity, look, core.plans, new MonthView.Hand() {
            @Override
            public void chosen(LocalDate at) {
                touched(at);
            }

            @Override
            public void turned(int months) {
                roller().go(months);
                turn(months);
            }

            @Override
            public void span(LocalDate from, LocalDate to) {
                if (draft == null || !draft.plan.kind.equals(Plan.EVENT)) {
                    open(Draft.begin(Plan.EVENT, day), Draft.Page.NAME);
                }
                draft.span(from, to);
                day = from;
                unfold(false);
                refresh();
            }

            @Override
            public void pulled() {
                unfold(true);
            }
        });
        all.addView(days, look.wide(Look.NEAR));
        roller = new Roller(activity, look, this::turn);
        LinearLayout.LayoutParams wheel = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, look.dp(30));
        wheel.topMargin = look.dp(Look.NEAR);
        roller.setVisibility(View.GONE);
        all.addView(roller, wheel);

        dial = new Dial(activity, look, new Dial.Hand() {
            @Override
            public void began(int minute) {
                open(Draft.begin(Plan.EVENT, day), Draft.Page.WHEN);
                draft.draw(minute, minute);
                fresh = true;
                refresh();
                dial().follow(true);
            }

            @Override
            public void changed() {
                if (page == Draft.Page.WHAT) {
                    go(Draft.Page.WHEN);
                }
                fill();
            }

            @Override
            public void picked(Plans.Seen seen) {
                look(seen);
            }

            @Override
            public void released() {
                // Drawn on a free ring, it only wants a name.
                if (fresh && draft != null) {
                    fresh = false;
                    go(Draft.Page.NAME);
                }
            }

            @Override
            public void middle() {
                if (draft != null) {
                    draft.middle(day);
                    refresh();
                } else if (dial().focus() != null) {
                    look(dial().focus().seen());
                }
            }
        });
        FrameLayout around = new FrameLayout(activity);
        android.util.DisplayMetrics screen = activity.getResources().getDisplayMetrics();
        small = Math.min(look.dp(300), Math.round(screen.widthPixels * 0.76f));
        large = Math.max(small, Math.min(Math.round(screen.widthPixels * 0.8f), Math.round(screen.heightPixels * 0.35f)));
        tight = Math.min(small, look.dp(200));
        round = new FrameLayout.LayoutParams(large, large, Gravity.CENTER);
        around.addView(dial, round);
        // Where a ring leaves the corners free.
        ends = new Key(activity, look, "flag", "Its last day", this::end);
        cut = new Key(activity, look, "content_cut", "Not on this day", this::cut).caption("skip");
        around.addView(ends, new FrameLayout.LayoutParams(look.dp(54), look.dp(68), Gravity.TOP | Gravity.START));
        around.addView(cut, new FrameLayout.LayoutParams(look.dp(54), look.dp(68), Gravity.TOP | Gravity.END));
        ring = around;
        LinearLayout.LayoutParams place = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        place.topMargin = place.bottomMargin = look.dp(Look.GAP);
        all.addView(around, place);

        // What it is.
        LinearLayout what = look.column();
        for (int i = 0; i < kinds.length; i++) {
            String of = KINDS[i][0];
            kinds[i] = new Key(activity, look, KINDS[i][1], KINDS[i][2], () -> kind(of)).word(KINDS[i][2]).ink(look.tone(of));
        }
        for (int i = 0; i < kinds.length; i += 2) {
            LinearLayout pair = look.row();
            for (int j = 0; j < 2; j++) {
                LinearLayout.LayoutParams half = new LinearLayout.LayoutParams(0, look.dp(66), 1);
                half.leftMargin = j == 0 ? 0 : look.dp(10);
                pair.addView(kinds[i + j], half);
            }
            what.addView(pair, look.wide(i == 0 ? 0 : Look.NEAR));
        }
        // When it is.
        LinearLayout moment = look.column();
        chips = look.row();
        for (int i = 0; i < whens.length; i++) {
            Draft.When to = Draft.When.values()[i];
            whens[i] = new Key(activity, look, WHENS[i], WHENS[i], () -> {
                draft.set(to, day);
                refresh();
            }).letters();
            LinearLayout.LayoutParams part = new LinearLayout.LayoutParams(0, look.dp(52), 1);
            part.leftMargin = i == 0 ? 0 : look.dp(8);
            chips.addView(whens[i], part);
        }
        moment.addView(chips);
        hint = look.words("", 14, look.dull);
        hint.setGravity(Gravity.CENTER);
        moment.addView(hint, look.wide(14));
        // Its name, and in words what was chosen; each line leads back to where it is changed.
        LinearLayout naming = look.column();
        name = look.field("What is it?");
        name.setSingleLine(true);
        name.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        name.setImeOptions(EditorInfo.IME_ACTION_DONE);
        name.setSaveEnabled(false);
        name.setOnEditorActionListener((view, action, event) -> {
            save();
            return true;
        });
        name.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence text, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence text, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable text) {
                if (draft != null && !writing) {
                    draft.read(text.toString());
                }
            }
        });
        kind = new Key(activity, look, "alarm", "What it is", () -> go(Draft.Page.WHAT));
        LinearLayout line = look.row();
        LinearLayout.LayoutParams beside = look.sized(52, 50);
        beside.rightMargin = look.dp(8);
        line.addView(kind, beside);
        line.addView(name, new LinearLayout.LayoutParams(0, look.dp(50), 1));
        naming.addView(line);
        when = look.line("", 16, look.text);
        told = look.line("", 16, look.text);
        naming.addView(leads("schedule", when, Draft.Page.WHEN), look.wide(Look.NEAR));
        bells = leads("notifications", told, Draft.Page.MORE);
        naming.addView(bells, look.wide(0));
        // The knobs, of when it is or of how often it comes.
        turning = look.row();
        for (int i = 0; i < knobs.length; i++) {
            int at = i;
            knobs[i] = new Knob(activity, look, to -> {
                draft.turn(draft.knobs(page).get(at), to);
                fill();
            });
            turning.addView(knobs[i], Look.rest());
        }
        pages[Draft.Page.WHAT.ordinal()] = what;
        pages[Draft.Page.WHEN.ordinal()] = moment;
        pages[Draft.Page.NAME.ordinal()] = naming;
        LinearLayout further = look.column();
        often = look.words("Comes again", 14, look.dull);
        further.addView(often);
        agains = look.row();
        for (int i = 0; i < again.length; i++) {
            int to = i;
            again[i] = new Key(activity, look, Draft.AGAIN_TOLD[i], Draft.AGAIN_TOLD[i], () -> {
                draft.again(to);
                fill();
            }).letters();
            LinearLayout.LayoutParams part = new LinearLayout.LayoutParams(0, look.dp(50), 1);
            part.leftMargin = i == 0 ? 0 : look.dp(6);
            agains.addView(again[i], part);
        }
        further.addView(agains, look.wide(8));
        further.addView(look.words("Reminders", 14, look.dull), look.wide(Look.GAP));
        own = look.field("");
        own.setSingleLine(true);
        own.setInputType(InputType.TYPE_CLASS_NUMBER);
        own.setFilters(new android.text.InputFilter[] {new android.text.InputFilter.LengthFilter(4)});
        own.setImeOptions(EditorInfo.IME_ACTION_DONE);
        own.setSaveEnabled(false);
        own.setOnEditorActionListener((view, action, event) -> {
            bell(1);
            return true;
        });
        LinearLayout other = look.row();
        other.addView(own, new LinearLayout.LayoutParams(0, look.dp(50), 1));
        String[] units = {"min", "hours", "days"};
        int[] long1 = {1, 60, Plan.DAY};
        for (int i = 0; i < units.length; i++) {
            int unit = long1[i];
            LinearLayout.LayoutParams part = new LinearLayout.LayoutParams(0, look.dp(50), 1);
            part.leftMargin = look.dp(6);
            other.addView(new Key(activity, look, "+ " + units[i], "Remind so many " + units[i] + " before", () -> bell(unit)).letters(), part);
        }
        further.addView(other, look.wide(8));
        grid = look.column();
        further.addView(grid, look.wide(8));
        pages[Draft.Page.MORE.ordinal()] = further;
        for (View each : pages) {
            each.setVisibility(View.GONE);
            all.addView(each);
        }
        all.addView(turning);

        list = look.column();
        all.addView(list);
        scroll = new ScrollView(activity);
        scroll.setVerticalScrollBarEnabled(false);
        // What goes on below fades out instead of being cut.
        scroll.setVerticalFadingEdgeEnabled(true);
        scroll.setFadingEdgeLength(look.dp(28));
        scroll.addView(all);
        list.addOnLayoutChangeListener((view, left, top, right, bottom, l, t, r, b) -> {
            int free = scroll.getHeight() - top - look.dp(Look.NEAR);
            if (free != room && draft == null && days().lies()) {
                room = free;
                list.post(this::refresh);
            }
        });

        scroll.addOnLayoutChangeListener((view, left, top, right, bottom, l, t, r, b) -> {
            if (!typing && high != bottom - top) {
                high = bottom - top;
                scroll.post(this::fill);
            }
        });

        more = new Key(activity, look, "expand_more", "All of the day", () -> whole(!this.all)).quiet();
        Key add = new Key(activity, look, "add", "Add a plan", this::add).lit(true);
        rest = look.row();
        rest.addView(more, look.sized(150, 56));
        rest.addView(new View(activity), new LinearLayout.LayoutParams(0, 1, 1));
        photo = new Key(activity, look, "image", "From a picture", () -> {
            if (!core.reads()) {
                picture.run();
            }
        });
        LinearLayout.LayoutParams first2 = look.sized(56, 56);
        first2.rightMargin = look.dp(8);
        rest.addView(photo, first2);
        rest.addView(add, look.sized(96, 56));

        Key close = new Key(activity, look, "close", "Leave", this::leave);
        before = new Key(activity, look, "arrow_back", "Back", this::before);
        remove = new Key(activity, look, "delete", "Delete", this::remove).holds();
        steps = new Steps(activity, look);
        next = new Key(activity, look, "check", "Save", this::next).lit(true);
        bar = look.row();
        for (Key each : new Key[] {close, before, remove}) {
            LinearLayout.LayoutParams small2 = look.sized(54, 56);
            small2.rightMargin = look.dp(8);
            bar.addView(each, small2);
        }
        bar.addView(steps, new LinearLayout.LayoutParams(0, look.dp(56), 1));
        bar.addView(next, look.sized(96, 56));
        LinearLayout foot = look.column();
        foot.setPadding(side, look.dp(6), side, look.dp(6));
        foot.addView(rest);
        foot.addView(bar);

        LinearLayout whole = look.column();
        whole.addView(scroll, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1));
        whole.addView(foot);
        view = whole;
    }

    private View leads(String icon, TextView words, Draft.Page to) {
        LinearLayout row = look.row(look.cell(look.icon(icon, 22, look.dull)));
        words.setPadding(look.dp(20), 0, 0, 0);
        row.addView(words, Look.rest());
        row.addView(look.icon("chevron_right", 22, look.dull));
        row.setPadding(look.dp(12), 0, look.dp(8), 0);
        row.setMinimumHeight(look.dp(50));
        look.sinks(row).setOnClickListener(view -> go(to));
        return row;
    }

    // They are made in the constructor, and asked for later.

    private MonthView days() {
        return days;
    }

    private Roller roller() {
        return roller;
    }

    private Dial dial() {
        return dial;
    }

    // The days.

    void show(LocalDate at) {
        day = at;
        go(YearMonth.from(at));
        if (draft != null) {
            draft.day(at);
        }
        refresh();
    }

    private void unfold(boolean on) {
        days.fold(!on);
        roller.setVisibility(on ? View.VISIBLE : View.GONE);
        unfold.icon(on ? "expand_less" : "expand_more");
        if (!on) {
            // The week that is seen is the one of the day.
            go(YearMonth.from(day));
            months();
        }
        scroll.post(() -> scroll.smoothScrollTo(0, 0));
    }

    private void touched(LocalDate at) {
        if (draft != null && ending) {
            ending = false;
            draft.plan.last = at.isBefore(draft.plan.day) ? draft.plan.day : at;
        } else {
            if (draft != null) {
                draft.day(at);
            }
            day = at;
            go(YearMonth.from(at));
        }
        // The day is found, so the month has done its work.
        if (!days.folded()) {
            unfold(false);
        }
        refresh();
    }

    /** The month is another one, and the roller goes with it. */
    private void go(YearMonth to) {
        int by = (int) java.time.temporal.ChronoUnit.MONTHS.between(month, to);
        if (by != 0) {
            month = to;
            roller.go(by);
        }
    }

    private void turn(int months) {
        month = month.plusMonths(months);
        months();
    }

    private void months() {
        LocalDate from = null;
        LocalDate to = null;
        if (draft != null && draft.plan.day != null) {
            from = draft.plan.kind.equals(Plan.BIRTHDAY) ? day : draft.plan.day;
            to = from.plusDays(draft.plan.days - 1L);
        }
        String asks = ending ? "TOUCH THE LAST DAY" : asksDay() ? "TOUCH THE DAY" : null;
        title.setText(asks != null ? asks : (Plan.month(month.atDay(1)) + " " + month.getYear()).toUpperCase(Locale.ROOT));
        title.setTextColor(asks != null ? look.accent : look.text);
        boolean here = draft != null || day.equals(LocalDate.now()) && month.equals(YearMonth.now());
        back.setVisibility(here ? View.INVISIBLE : View.VISIBLE);
        days.small(draft != null);
        days.show(month, day, from, to);
    }

    /** All of the day instead of the ring, or the ring again. */
    private void whole(boolean on) {
        all = on;
        ring.setVisibility(on ? View.GONE : View.VISIBLE);
        rise(list);
        shape = "";
        refresh();
        scroll.scrollTo(0, 0);
    }

    // The plan that is written.

    /** From the widget too. */
    void add() {
        open(Draft.begin(Plan.EVENT, day), Draft.Page.WHAT);
    }

    private void kind(String kind) {
        draft.make(kind, day);
        go(Draft.Page.WHEN);
        // The day of a birthday is taken from the month.
        if (draft.id == null && kind.equals(Plan.BIRTHDAY)) {
            unfold(true);
            months();
        }
    }

    private boolean asksDay() {
        return draft != null && draft.id == null && page == Draft.Page.WHEN && draft.plan.kind.equals(Plan.BIRTHDAY) && !days.folded();
    }

    /** The written number becomes a reminder. */
    private void bell(int unit) {
        String text = own.getText().toString();
        int before = text.isEmpty() ? -1 : Integer.parseInt(text) * unit;
        if (before >= 0 && (draft.plan.remind.contains(before) || draft.bell(before))) {
            own.setText("");
            fill();
            return;
        }
        // Without a number it is asked for one.
        own.performHapticFeedback(HapticFeedbackConstants.REJECT);
        own.setTranslationX(look.dp(14));
        own.animate().translationX(0).setDuration(420).setInterpolator(new android.view.animation.BounceInterpolator()).start();
        own.requestFocus();
        activity.getSystemService(InputMethodManager.class).showSoftInput(own, 0);
    }

    /** The reminders that are set, each with a cross. */
    private void bells() {
        int tone = look.tone(draft.plan);
        boolean whole = draft.plan.minute == null;
        if (!laid.equals(draft.plan.remind) || grid.getChildCount() == 0 || !Boolean.valueOf(whole).equals(grid.getTag())) {
            laid.clear();
            laid.addAll(draft.plan.remind);
            grid.setTag(whole);
            grid.removeAllViews();
            if (laid.isEmpty()) {
                TextView none = look.words("None yet", 15, look.dull);
                none.setPadding(look.dp(12), look.dp(12), 0, 0);
                grid.addView(none);
            }
            for (int before : laid) {
                LinearLayout row = look.row(look.cell(look.icon("notifications", 22, tone)));
                TextView words = look.line(draft.bellTold(before), 16, look.text);
                words.setPadding(look.dp(14), 0, 0, 0);
                row.addView(words, Look.rest());
                TextView close = look.icon("close", 22, look.dull);
                close.setContentDescription("Take away " + draft.bellTold(before));
                close.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_YES);
                look.sinks(close).setOnClickListener(view -> {
                    draft.bell(before);
                    fill();
                });
                row.addView(close, look.sized(52, 48));
                row.setPadding(look.dp(12), 0, 0, 0);
                grid.addView(row, look.wide(0));
            }
        }
        boolean event = draft.plan.kind.equals(Plan.EVENT);
        seen(often, event);
        seen(agains, event);
        for (int i = 0; i < again.length; i++) {
            again[i].lit(draft.again() == i, tone);
        }
    }

    /** All that is known of a plan has a page of its own. */
    private void look(Plans.Seen seen) {
        activity.startActivity(new android.content.Intent(activity, EventActivity.class).putExtra("plan", seen.id()).putExtra("day", seen.day().toString()));
    }

    /** Changes when it is and how it is called. */
    void change(String id, LocalDate at, boolean more) {
        Plan plan = core.plans.get(id);
        if (plan != null) {
            LocalDate from = day;
            day = at;
            go(YearMonth.from(day));
            open(new Draft(id, plan), more ? Draft.Page.MORE : Draft.Page.NAME);
            came = from;
        }
    }

    private void open(Draft to, Draft.Page first) {
        if (all) {
            whole(false);
        }
        if (draft == null) {
            came = day;
        }
        draft = to;
        ending = false;
        fresh = false;
        write(draft.words());
        list.setVisibility(View.GONE);
        go(first);
        if (!days.folded()) {
            unfold(false);
        }
    }

    private void go(Draft.Page to) {
        page = to;
        ending = false;
        own.setText("");
        own.clearFocus();
        for (Knob knob : knobs) {
            knob.anew();
        }
        View shown = pages[page.ordinal()];
        for (View each : pages) {
            each.setVisibility(each == shown ? View.VISIBLE : View.GONE);
        }
        rise(shown);
        rise(turning);
        // Of a new one only the name is missing, and an old one has it.
        keyboard(page == Draft.Page.NAME && draft.id == null);
        refresh();
        scroll.post(() -> scroll.smoothScrollTo(0, 0));
    }

    private boolean asks() {
        return draft.id == null && (page == Draft.Page.WHAT || page == Draft.Page.WHEN);
    }

    private void next() {
        if (asks()) {
            go(page == Draft.Page.WHAT ? Draft.Page.WHEN : Draft.Page.NAME);
        } else {
            save();
        }
    }

    private void before() {
        if (page == Draft.Page.WHEN && draft.id == null) {
            go(Draft.Page.WHAT);
        } else if (page == Draft.Page.NAME) {
            go(Draft.Page.WHEN);
        } else {
            go(Draft.Page.NAME);
        }
    }

    private void write(String words) {
        writing = true;
        name.setText(words);
        name.setSelection(name.length());
        writing = false;
    }

    private void rise(View what) {
        what.setTranslationY(look.dp(26));
        what.setAlpha(0);
        what.animate().translationY(0).alpha(1).setDuration(280).setInterpolator(new android.view.animation.OvershootInterpolator(1.2f)).start();
    }

    /** One step back out of what is open; returns whether there was something. */
    boolean retreat() {
        if (draft == null && all) {
            whole(false);
            return true;
        }
        if (draft == null && !days.folded()) {
            unfold(false);
            return true;
        }
        return leave();
    }

    /** Leaves the plan that is written; returns whether there was one. */
    boolean leave() {
        if (draft == null) {
            return false;
        }
        draft = null;
        day = came;
        ending = false;
        fresh = false;
        keyboard(false);
        for (View each : pages) {
            each.setVisibility(View.GONE);
        }
        list.setVisibility(View.VISIBLE);
        rise(list);
        unfold(false);
        shape = "";
        refresh();
        return true;
    }

    private void keyboard(boolean on) {
        InputMethodManager keys = activity.getSystemService(InputMethodManager.class);
        if (on) {
            name.requestFocus();
            name.post(() -> keys.showSoftInput(name, 0));
        } else {
            name.clearFocus();
            keys.hideSoftInputFromWindow(name.getWindowToken(), 0);
        }
    }

    private void save() {
        if (draft == null) {
            return;
        }
        if (draft.plan.title.isBlank()) {
            if (page != Draft.Page.NAME) {
                go(Draft.Page.NAME);
            }
            // It shakes its head.
            name.performHapticFeedback(HapticFeedbackConstants.REJECT);
            name.setTranslationX(look.dp(14));
            name.animate().translationX(0).setDuration(420).setInterpolator(new android.view.animation.BounceInterpolator()).start();
            keyboard(true);
            return;
        }
        // A new one is seen on its day; one that was changed was opened from the day that is seen.
        if (draft.id == null && draft.plan.day != null && !draft.plan.kind.equals(Plan.BIRTHDAY)) {
            came = draft.plan.day;
        }
        core.plans.put(draft.id, draft.plan);
        dial.agree();
        leave();
        core.planned();
    }

    private void remove() {
        core.plans.shelf.remove(draft.id);
        leave();
        core.planned();
    }

    private void cut() {
        Plan plan = core.plans.get(draft.id);
        if (plan != null) {
            plan.skip.add(day);
            core.plans.put(draft.id, plan);
        }
        leave();
        core.planned();
    }

    private void end() {
        if (ending || draft.plan.last != null) {
            ending = false;
            draft.plan.last = null;
        } else {
            ending = true;
        }
        unfold(ending);
        refresh();
    }

    private static void seen(View view, boolean on) {
        view.setVisibility(on ? View.VISIBLE : View.GONE);
    }

    /** The keyboard is there or gone. */
    void typing(boolean on) {
        if (typing != on) {
            typing = on;
            fill();
        }
    }

    /** The ring leaves room for what is under it: a line of the list, or the four kinds of a plan. */
    private int wide() {
        if (typing) {
            return tight;
        }
        int most = draft == null ? large : small;
        if (high == 0) {
            return most;
        }
        int under = draft == null ? 60 : 2 * 66 + Look.NEAR;
        int rest = high - look.dp(Look.HEAD + 2 * Look.NEAR + 3 * Look.GAP + under) - days.lying(draft != null);
        return Math.max(tight, Math.min(most, rest));
    }

    /** What the finger changes is seen at once. */
    private void fill() {
        // It keeps its size under the finger.
        int wide = wide();
        if (round.width != wide && !dial.held()) {
            round.width = round.height = wide;
            dial.requestLayout();
        }
        seen(rest, draft == null);
        photo.icon(core.reads() ? "hourglass_top" : "image");
        seen(bar, draft != null);
        if (draft == null) {
            for (View each : new View[] {turning, ends, cut}) {
                each.setVisibility(View.GONE);
            }
            seen(dial, true);
            return;
        }
        Plan plan = draft.plan;
        boolean old = draft.id != null;
        for (int i = 0; i < kinds.length; i++) {
            boolean own = plan.kind.equals(KINDS[i][0]);
            // A new one is asked what it is, so nothing is chosen yet.
            kinds[i].lit(old && own, look.tone(KINDS[i][0]));
            if (own) {
                kind.icon(KINDS[i][1]).ink(look.tone(plan));
            }
        }
        boolean todo = plan.kind.equals(Plan.TODO);
        boolean hours = todo || plan.kind.equals(Plan.EVENT);
        seen(chips, hours);
        seen(whens[2], todo);
        for (int i = 0; i < whens.length; i++) {
            whens[i].lit(draft.stood().ordinal() == i, look.tone(plan));
        }
        hint.setText(!hours ? "" : plan.day == null ? "It waits until there is time" : todo ? "Touch the hour on the ring,\nand a day above" : "Draw the hours on the ring,\nand touch a day above");
        seen(hint, hours);
        when.setText(draft.when());
        told.setText(draft.more());
        seen(bells, plan.day != null);
        List<Draft.Turn> turns = draft.knobs(page);
        seen(turning, !turns.isEmpty());
        for (int i = 0; i < knobs.length; i++) {
            seen(knobs[i], i < turns.size());
            if (i < turns.size()) {
                Draft.Turn turn = turns.get(i);
                knobs[i].show(draft.stands(turn), draft.count(turn), look.tone(plan), draft.icon(turn), draft.told(turn));
            }
        }
        boolean aside = page == Draft.Page.MORE;
        // The reminders need all of the room.
        seen(dial, !aside);
        if (aside) {
            bells();
        }
        seen(ends, aside && draft.ends());
        ends.lit(ending || plan.last != null);
        ends.caption(plan.last == null ? "until" : String.format(Locale.ROOT, "%02d.%02d", plan.last.getDayOfMonth(), plan.last.getMonthValue()));
        seen(cut, aside && old && plan.kind.equals(Plan.EVENT) && !plan.repeat.equals("never"));
        boolean main = page == Draft.Page.NAME;
        seen(before, old ? !main : true);
        // Its place is kept, or the steps would jump.
        if (!old && page == Draft.Page.WHAT) {
            before.setVisibility(View.INVISIBLE);
        }
        seen(remove, old && main);
        steps.setVisibility(old ? View.INVISIBLE : View.VISIBLE);
        steps.show(Math.min(2, page.ordinal()));
        next.icon(asks() ? "arrow_forward" : "check").lit(true, look.tone(plan));
        next.setContentDescription(asks() ? "Next" : "Save");
        next.setVisibility(!old && page == Draft.Page.WHAT ? View.INVISIBLE : View.VISIBLE);
        dial.wake();
        months();
    }

    // The screen may be made anew.

    void keep(Bundle state) {
        state.putString("day", day.toString());
        if (draft != null) {
            state.putString("draft", draft.plan.write());
            state.putString("draft id", draft.id);
            state.putInt("draft page", page.ordinal());
        }
    }

    void restore(Bundle state) {
        if (state.getString("day") != null) {
            show(LocalDate.parse(state.getString("day")));
        }
        Plan plan = Plan.read(state.getString("draft", ""));
        if (plan != null) {
            open(new Draft(state.getString("draft id"), plan), Draft.Page.values()[state.getInt("draft page")]);
        }
    }

    // The list.

    void refresh() {
        LocalDate today = LocalDate.now();
        if (!today.equals(drawn)) {
            if (day.equals(drawn) && draft == null) {
                show(drawn = today);
                return;
            }
            drawn = today;
        }
        List<Plans.Seen> on = core.plans.on(day);
        dial.show(day, on, draft);
        fill();
        months();
        if (draft != null) {
            return;
        }
        long time = Shelf.now();
        List<Plans.Seen> schedules = core.plans.schedules(day);
        List<Plans.Seen> some = day.equals(today) ? core.plans.someday() : List.of();
        on.removeIf(seen -> seen.plan().kind.equals(Plan.SHIFTS));
        on.sort(java.util.Comparator.comparing(seen -> seen.plan().minute != null));
        // The day itself is short, so what comes after it is seen too, as far as there is room.
        LocalDate past = all || day.isBefore(today) ? today : day;
        List<Plans.Seen> later = all || days.folded() ? core.plans.between(past.plusDays(1), past.plusDays(AHEAD)) : List.of();
        // The days of work are seen in the month, and are too many here.
        later = new ArrayList<>(later);
        later.removeIf(seen -> seen.plan().kind.equals(Plan.SHIFTS) || seen.day().equals(day) || !seen.day().isAfter(past));
        later = later.subList(0, Math.min(MOST, later.size()));
        StringBuilder now = new StringBuilder(day + " " + today + all + room);
        if (dial.focus() != null) {
            now.append(dial.focus().seen().id());
        }
        for (List<Plans.Seen> part : List.of(on, schedules, some, later)) {
            now.append('|');
            part.forEach(seen -> now.append(seen.id()).append(seen.day()).append(seen.over(time)).append(seen.plan().write()));
        }
        if (shape.contentEquals(now)) {
            return;
        }
        shape = now.toString();
        list.removeAllViews();
        list.setPadding(0, all ? look.dp(Look.NEAR) : 0, 0, 0);
        if (all) {
            schedules.forEach(this::schedule);
            on.forEach(this::add);
            if (!some.isEmpty()) {
                head("Some day");
                some.forEach(this::add);
            }
            LocalDate last = null;
            for (Plans.Seen seen : later) {
                if (!seen.day().equals(last)) {
                    last = seen.day();
                    head(Plan.name(last, today));
                }
                add(seen);
            }
            more.icon("arrow_back").word("Back");
            return;
        }
        // What is still to come or to be done, without what the ring tells already.
        List<Plans.Seen> open = new ArrayList<>(on);
        open.addAll(some);
        if (dial.focus() != null) {
            open.remove(dial.focus().seen());
            open.add(0, dial.focus().seen());
        }
        int count = open.size();
        open.removeIf(seen -> seen.over(time));
        int lines = Math.max(1, Math.min(FEW, room / look.dp(60)));
        open = open.subList(0, Math.min(lines, open.size()));
        open.forEach(this::add);
        int free = room - open.size() * look.dp(60);
        LocalDate head = null;
        for (Plans.Seen seen : later.subList(0, Math.min(FEW, later.size()))) {
            boolean other = !seen.day().equals(head);
            free -= look.dp(60) + (other ? look.dp(42) : 0);
            if (free < 0) {
                break;
            }
            if (other) {
                head = seen.day();
                head(Plan.name(head, today));
            }
            add(seen);
        }
        int left = count - open.size();
        more.icon("expand_more").word(left > 0 ? left + " more" : "More");
    }

    /** The switch of a day of work. */
    private void schedule(Plans.Seen schedule) {
        boolean works = !schedule.plan().starts(day, day, day).isEmpty();
        LinearLayout row = look.row(look.cell(look.icon("work", 22, works ? look.sun : look.low)));
        TextView words = look.line(schedule.plan().title + (works ? ", a day of work" : ", a day off"), 16, works ? look.text : look.dull);
        words.setPadding(look.dp(12), 0, 0, 0);
        row.addView(words, Look.rest());
        Toggle toggle = new Toggle(activity, look, false).tone(look.sun).show(works);
        row.addView(toggle);
        lay(row, () -> {
            toggle.show(!works);
            toggle.thud();
            toggle.postDelayed(() -> {
                core.plans.shift(schedule.id(), day);
                core.planned();
            }, 220);
        });
        row.setOnLongClickListener(view -> {
            look(schedule);
            return true;
        });
    }

    private void head(String words) {
        list.addView(look.line(words, 14, look.accent), look.wide(list.getChildCount() == 0 ? 0 : Look.GAP));
    }

    private void lay(LinearLayout row, Runnable action) {
        row.setPadding(look.dp(12), look.dp(4), look.dp(12), look.dp(4));
        row.setMinimumHeight(look.dp(56));
        look.sinks(row).setOnClickListener(view -> action.run());
        list.addView(row, look.wide(list.getChildCount() == 0 ? 0 : 4));
    }

    private void add(Plans.Seen seen) {
        Plan plan = seen.plan();
        boolean over = seen.over(Shelf.now());
        LinearLayout words = look.column();
        words.setPadding(look.dp(12), 0, 0, 0);
        boolean main = !all && dial.focus() != null && dial.focus().seen().equals(seen);
        TextView title = look.words(plan.told(seen.day()), 16, over ? look.dull : look.text);
        title.setMaxLines(main ? 2 : 1);
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        words.addView(title);
        words.addView(look.line(plan.about(), 13, look.dull));
        LinearLayout row = look.row();
        if (plan.kind.equals(Plan.TODO)) {
            Toggle box = new Toggle(activity, look, true).tone(look.tone(plan)).show(plan.done != null);
            box.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_YES);
            box.setContentDescription(plan.done != null ? "Not done" : "Done");
            FrameLayout wide = look.cell(box);
            wide.setOnClickListener(view -> {
                box.show(plan.done == null);
                box.thud();
                // It is seen to go in first.
                box.postDelayed(() -> {
                    core.plans.done(seen.id(), plan.done == null);
                    core.planned();
                }, 260);
            });
            row.addView(wide);
        } else {
            row.addView(look.cell(look.icon(plan.kind.equals(Plan.BIRTHDAY) ? "cake" : plan.kind.equals(Plan.SHIFTS) ? "work" : "alarm", 22, over ? look.low : look.tone(plan))));
        }
        row.addView(words, Look.rest());
        lay(row, () -> look(seen));
        // What the ring tells of is the first and stands out.
        if (main) {
            row.setBackground(look.tinted(look.tone(plan)));
        }
    }
}
