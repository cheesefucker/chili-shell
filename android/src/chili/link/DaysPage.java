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
import java.util.List;
import java.util.Locale;

/** The calendar: a month, the ring of the chosen day, and under it what is on it, or the knobs of the plan that is written. */
final class DaysPage {
    /** So far ahead it tells what comes. */
    private static final int AHEAD = 30;
    private static final int MOST = 20;
    private static final String[][] KINDS = {
        {Plan.EVENT, "alarm", "Event"}, {Plan.TODO, "check_box", "To do"}, {Plan.BIRTHDAY, "cake", "Birthday"}, {Plan.SHIFTS, "work", "Work"},
    };

    final View view;
    private final Activity activity;
    private final Core core;
    private final Look look;
    private final TextView title;
    private final Key back;
    private final MonthView days;
    private final Roller roller;
    private final Dial dial;
    private final Key[] kinds = new Key[KINDS.length];
    private final LinearLayout list;
    private final LinearLayout bench;
    private final EditText name;
    private final Knob[] knobs = new Knob[3];
    private final Key ends;
    private final Key cut;
    private final Key remove;
    private final ScrollView scroll;
    private Draft draft;
    /** The next day that is touched is the last one of the plan. */
    private boolean ending;
    private boolean writing;
    private YearMonth month = YearMonth.now();
    private LocalDate day = LocalDate.now();
    /** Today, when it was drawn last. */
    private LocalDate drawn = day;
    /** What the list shows, so that a touch is not lost. */
    private String shape = "";

    DaysPage(Activity activity, Core core, Look look) {
        this.activity = activity;
        this.core = core;
        this.look = look;
        LinearLayout all = look.column();
        int side = look.dp(14);
        all.setPadding(side, look.dp(10), side, side);

        title = look.line("", 17, look.text);
        back = new Key(activity, look, "calendar_month", "To this day", this::home);
        LinearLayout head = look.row();
        head.addView(title, Look.rest());
        head.addView(back, look.sized(48, 42));
        head.setMinimumHeight(look.dp(42));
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
                    begin(Plan.EVENT);
                }
                draft.span(from, to);
                day = from;
                refresh();
            }
        });
        LinearLayout sheet = look.column();
        sheet.setBackground(look.plate());
        sheet.setPadding(look.dp(6), look.dp(8), look.dp(6), look.dp(10));
        sheet.addView(days);
        all.addView(sheet, look.wide(6));
        roller = new Roller(activity, look, this::turn);
        LinearLayout.LayoutParams wheel = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, look.dp(30));
        wheel.topMargin = look.dp(4);
        wheel.leftMargin = wheel.rightMargin = look.dp(6);
        sheet.addView(roller, wheel);

        dial = new Dial(activity, look, new Dial.Hand() {
            @Override
            public void began(int minute) {
                begin(Plan.EVENT);
                draft.draw(minute, minute);
                refresh();
                dial().follow(true);
            }

            @Override
            public void changed() {
                fill();
            }

            @Override
            public void picked(Plans.Seen seen) {
                change(seen);
            }

            @Override
            public void released() {
                settle();
            }

            @Override
            public void middle() {
                if (draft == null) {
                    home();
                } else {
                    draft.middle(day);
                    refresh();
                }
            }
        });
        FrameLayout ring = new FrameLayout(activity);
        int size = Math.min(look.dp(276), Math.round(activity.getResources().getDisplayMetrics().widthPixels * 0.72f));
        ring.addView(dial, new FrameLayout.LayoutParams(size, size, Gravity.CENTER));
        // The four kinds are around it, where a ring leaves the corners free.
        int[] corners = {Gravity.TOP | Gravity.START, Gravity.TOP | Gravity.END, Gravity.BOTTOM | Gravity.START, Gravity.BOTTOM | Gravity.END};
        for (int i = 0; i < kinds.length; i++) {
            String kind = KINDS[i][0];
            kinds[i] = new Key(activity, look, KINDS[i][1], KINDS[i][2], () -> kind(kind)).caption(KINDS[i][2]);
            ring.addView(kinds[i], new FrameLayout.LayoutParams(look.dp(58), look.dp(68), corners[i]));
        }
        LinearLayout.LayoutParams round = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, size + look.dp(4));
        round.topMargin = look.dp(10);
        all.addView(ring, round);

        bench = look.column();
        name = look.field("What, @ where");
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
        bench.addView(name, look.wide(8));
        LinearLayout turning = look.row();
        for (int i = 0; i < knobs.length; i++) {
            int at = i;
            knobs[i] = new Knob(activity, look, to -> {
                draft.turn(draft.knobs().get(at), to);
                fill();
            });
            turning.addView(knobs[i], Look.rest());
        }
        bench.addView(turning, look.wide(12));
        remove = new Key(activity, look, "delete", "Delete", this::remove).holds();
        cut = new Key(activity, look, "content_cut", "Not on this day", this::cut);
        ends = new Key(activity, look, "flag", "Its last day", this::end);
        Key close = new Key(activity, look, "close", "Leave", this::leave);
        Key keep = new Key(activity, look, "check", "Save", this::save).lit(true);
        LinearLayout foot = look.row();
        for (Key each : new Key[] {remove, cut, ends, close}) {
            LinearLayout.LayoutParams place = look.sized(52, 52);
            place.rightMargin = look.dp(8);
            foot.addView(each, place);
        }
        foot.addView(keep, new LinearLayout.LayoutParams(0, look.dp(52), 1));
        bench.addView(foot, look.wide(12));
        bench.setVisibility(View.GONE);
        all.addView(bench);

        list = look.column();
        all.addView(list, look.wide(4));
        scroll = new ScrollView(activity);
        scroll.setVerticalScrollBarEnabled(false);
        scroll.addView(all);
        view = scroll;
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
        refresh();
    }

    /** From the widget. */
    void add() {
        begin(Plan.EVENT);
    }

    private void home() {
        if (draft != null) {
            days.fold(!days.folded());
        } else {
            show(LocalDate.now());
        }
    }

    private void touched(LocalDate at) {
        if (draft != null && ending) {
            ending = false;
            draft.plan.last = at.isBefore(draft.plan.day) ? draft.plan.day : at;
            days.fold(true);
        } else {
            if (draft != null) {
                draft.day(at);
            }
            day = at;
            go(YearMonth.from(at));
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
        if (draft != null) {
            days.fold(false);
        }
        months();
    }

    private void months() {
        LocalDate from = null;
        LocalDate to = null;
        if (draft != null && draft.plan.day != null) {
            from = draft.plan.kind.equals(Plan.BIRTHDAY) ? day : draft.plan.day;
            to = from.plusDays(draft.plan.days - 1L);
        }
        title.setText(ending ? "TOUCH THE LAST DAY" : (Plan.month(month.atDay(1)) + " " + month.getYear()).toUpperCase(Locale.ROOT));
        title.setTextColor(ending ? look.accent : look.text);
        boolean here = draft == null && day.equals(LocalDate.now()) && month.equals(YearMonth.now());
        back.setVisibility(here ? View.INVISIBLE : View.VISIBLE);
        days.show(month, day, from, to);
    }

    // The plan that is written.

    private void kind(String kind) {
        if (draft == null) {
            begin(kind);
            return;
        }
        draft.make(kind, day);
        for (Knob knob : knobs) {
            knob.anew();
        }
        refresh();
    }

    private void begin(String kind) {
        open(Draft.begin(kind, day));
    }

    private void change(Plans.Seen seen) {
        Plan plan = core.plans.get(seen.id());
        if (plan != null) {
            day = seen.day();
            go(YearMonth.from(day));
            open(new Draft(seen.id(), plan));
        }
    }

    private void open(Draft next) {
        boolean fresh = draft == null;
        draft = next;
        ending = false;
        write(draft.words());
        for (Knob knob : knobs) {
            knob.anew();
        }
        bench.setVisibility(View.VISIBLE);
        list.setVisibility(View.GONE);
        if (fresh) {
            rise(bench);
        }
        refresh();
        settle();
    }

    /** The month makes room, but not while the finger is on the ring: it would run away from it. */
    private void settle() {
        if (draft != null && !dial.held()) {
            days.fold(!ending);
            scroll.post(() -> scroll.smoothScrollTo(0, 0));
        }
    }

    private void write(String words) {
        writing = true;
        name.setText(words);
        name.setSelection(name.length());
        writing = false;
    }

    private void rise(View what) {
        what.setTranslationY(look.dp(36));
        what.setAlpha(0);
        what.animate().translationY(0).alpha(1).setDuration(320).setInterpolator(new android.view.animation.OvershootInterpolator(1.4f)).start();
    }

    /** Leaves it; returns whether there was one. */
    boolean leave() {
        if (draft == null) {
            return false;
        }
        draft = null;
        ending = false;
        keyboard(false);
        days.fold(false);
        bench.setVisibility(View.GONE);
        list.setVisibility(View.VISIBLE);
        rise(list);
        go(YearMonth.from(day));
        shape = "";
        refresh();
        return true;
    }

    private void keyboard(boolean on) {
        InputMethodManager keys = activity.getSystemService(InputMethodManager.class);
        if (on) {
            name.requestFocus();
            keys.showSoftInput(name, 0);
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
            // It shakes its head.
            name.performHapticFeedback(HapticFeedbackConstants.REJECT);
            name.setTranslationX(look.dp(14));
            name.animate().translationX(0).setDuration(420).setInterpolator(new android.view.animation.BounceInterpolator()).start();
            keyboard(true);
            return;
        }
        if (draft.plan.day != null && !draft.plan.kind.equals(Plan.BIRTHDAY)) {
            day = draft.plan.day;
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
        days.fold(!ending);
        refresh();
    }

    /** What the finger changes is seen at once. */
    private void fill() {
        if (draft == null) {
            for (Key key : kinds) {
                key.lit(false);
            }
            return;
        }
        Plan plan = draft.plan;
        for (int i = 0; i < kinds.length; i++) {
            kinds[i].lit(plan.kind.equals(KINDS[i][0]), look.tone(KINDS[i][0]));
        }
        List<Draft.Turn> turns = draft.knobs();
        for (int i = 0; i < knobs.length; i++) {
            knobs[i].setVisibility(i < turns.size() ? View.VISIBLE : View.GONE);
            if (i < turns.size()) {
                Draft.Turn turn = turns.get(i);
                knobs[i].show(draft.stands(turn), draft.count(turn), look.tone(plan), draft.icon(turn), draft.told(turn));
            }
        }
        remove.setVisibility(draft.id != null ? View.VISIBLE : View.GONE);
        cut.setVisibility(draft.id != null && plan.kind.equals(Plan.EVENT) && !plan.repeat.equals("never") ? View.VISIBLE : View.GONE);
        ends.setVisibility(draft.ends() ? View.VISIBLE : View.GONE);
        ends.lit(ending || plan.last != null);
        ends.caption(plan.last == null ? "" : String.format(Locale.ROOT, "%02d.%02d", plan.last.getDayOfMonth(), plan.last.getMonthValue()));
        dial.wake();
        months();
    }

    // The screen may be made anew.

    void keep(Bundle state) {
        state.putString("day", day.toString());
        if (draft != null) {
            state.putString("draft", draft.plan.write());
            state.putString("draft id", draft.id);
        }
    }

    void restore(Bundle state) {
        if (state.getString("day") != null) {
            show(LocalDate.parse(state.getString("day")));
        }
        Plan plan = Plan.read(state.getString("draft", ""));
        if (plan != null) {
            open(new Draft(state.getString("draft id"), plan));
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
        List<Plans.Seen> schedules = core.plans.schedules(day);
        List<Plans.Seen> some = core.plans.someday();
        List<Plans.Seen> next = core.plans.between(today.plusDays(1), today.plusDays(AHEAD));
        // The days of work are seen in the month, and are too many here.
        next.removeIf(seen -> seen.plan().kind.equals(Plan.SHIFTS) || seen.day().equals(day) || !seen.day().isAfter(today));
        next = next.subList(0, Math.min(MOST, next.size()));
        StringBuilder now = new StringBuilder(day + " " + today);
        for (List<Plans.Seen> part : List.of(on, schedules, some, next)) {
            now.append('|');
            part.forEach(seen -> now.append(seen.id()).append(seen.day()).append(seen.over(Shelf.now())).append(seen.plan().write()));
        }
        if (shape.contentEquals(now)) {
            return;
        }
        shape = now.toString();
        list.removeAllViews();
        for (Plans.Seen schedule : schedules) {
            boolean works = !schedule.plan().starts(day, day, day).isEmpty();
            LinearLayout row = look.row(look.icon("work", 22, works ? look.accent : look.low));
            TextView words = look.line(schedule.plan().title, 16, works ? look.text : look.dull);
            words.setPadding(look.dp(12), 0, 0, 0);
            row.addView(words, Look.rest());
            Toggle toggle = new Toggle(activity, look, false).show(works);
            row.addView(toggle);
            row.setContentDescription(schedule.plan().title + (works ? ", a day of work" : ", a day off"));
            lay(row, () -> {
                toggle.show(!works);
                toggle.thud();
                toggle.postDelayed(() -> {
                    core.plans.shift(schedule.id(), day);
                    core.planned();
                }, 220);
            });
            row.setOnLongClickListener(view -> {
                change(schedule);
                return true;
            });
        }
        on.stream().filter(seen -> !seen.plan().kind.equals(Plan.SHIFTS)).forEach(this::add);
        if (!some.isEmpty()) {
            head("Some day");
            some.forEach(this::add);
        }
        LocalDate last = null;
        for (Plans.Seen seen : next) {
            if (!seen.day().equals(last)) {
                last = seen.day();
                head(Plan.name(last, today));
            }
            add(seen);
        }
        if (list.getChildCount() == 0) {
            TextView hint = look.words("Draw on the ring, or take a key", 13, look.dull);
            hint.setGravity(Gravity.CENTER);
            list.addView(hint, look.wide(20));
        }
    }

    private void head(String words) {
        list.addView(look.line(words, 13, look.accent), look.wide(16));
    }

    private void lay(LinearLayout row, Runnable action) {
        row.setPadding(look.dp(14), look.dp(6), look.dp(14), look.dp(6));
        row.setMinimumHeight(look.dp(56));
        row.setBackground(look.plate());
        look.sinks(row).setOnClickListener(view -> action.run());
        list.addView(row, look.wide(8));
    }

    private void add(Plans.Seen seen) {
        Plan plan = seen.plan();
        boolean over = seen.over(Shelf.now());
        LinearLayout words = look.column();
        words.setPadding(look.dp(12), 0, 0, 0);
        words.addView(look.line(plan.told(seen.day()), 16, over ? look.dull : look.text));
        words.addView(look.line(plan.about(), 13, look.dull));
        LinearLayout row = look.row();
        if (plan.kind.equals(Plan.TODO)) {
            Toggle box = new Toggle(activity, look, true).show(plan.done != null);
            box.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_YES);
            box.setContentDescription(plan.done != null ? "Not done" : "Done");
            FrameLayout wide = new FrameLayout(activity);
            wide.addView(box, new FrameLayout.LayoutParams(FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.CENTER));
            wide.setOnClickListener(view -> {
                box.show(plan.done == null);
                box.thud();
                // It is seen to go in first.
                box.postDelayed(() -> {
                    core.plans.done(seen.id(), plan.done == null);
                    core.planned();
                }, 260);
            });
            row.addView(wide, look.sized(40, 44));
            words.setPadding(look.dp(6), 0, 0, 0);
        } else {
            row.addView(look.icon(plan.kind.equals(Plan.BIRTHDAY) ? "cake" : "alarm", 22, over ? look.low : look.tone(plan)));
        }
        row.addView(words, Look.rest());
        lay(row, () -> change(seen));
    }
}
