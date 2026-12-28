package chili.link;

import android.app.Activity;
import android.content.Intent;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.time.LocalDate;
import java.time.YearMonth;
import java.util.List;
import java.util.Locale;

/** The calendar: a month, what is on the chosen day, and what is to be done some day. */
final class DaysPage {
    /** So far ahead it tells what comes. */
    private static final int AHEAD = 30;
    private static final int MOST = 20;

    final View view;
    private final Activity activity;
    private final Core core;
    private final Look look;
    private final TextView title;
    private final MonthView days;
    private final LinearLayout list;
    private YearMonth month = YearMonth.now();
    private LocalDate day = LocalDate.now();
    /** Today, when it was drawn last. */
    private LocalDate drawn = day;

    DaysPage(Activity activity, Core core, Look look) {
        this.activity = activity;
        this.core = core;
        this.look = look;
        LinearLayout all = look.column();
        int side = look.dp(16);
        all.setPadding(side, side, side, side);
        title = look.line("", 17, look.text);
        title.setOnClickListener(view -> show(LocalDate.now()));
        LinearLayout head = look.row();
        head.addView(title, Look.rest());
        head.addView(look.key("chevron_left", "The month before", () -> turn(-1)));
        head.addView(look.key("chevron_right", "The next month", () -> turn(1)));
        head.addView(look.key("add", "Add", () -> activity.startActivity(new Intent(activity, PlanActivity.class).putExtra("day", day.toString()))));
        all.addView(head);
        days = new MonthView(activity, look, core.plans, this::show, this::turn);
        all.addView(days, look.wide(4));
        list = look.column();
        all.addView(list, look.wide(4));
        ScrollView scroll = new ScrollView(activity);
        scroll.addView(all);
        view = scroll;
    }

    void show(LocalDate day) {
        this.day = day;
        month = YearMonth.from(day);
        refresh();
    }

    private void turn(int months) {
        month = month.plusMonths(months);
        refresh();
    }

    void refresh() {
        LocalDate today = LocalDate.now();
        if (!today.equals(drawn)) {
            if (day.equals(drawn)) {
                day = today;
                month = YearMonth.from(today);
            }
            drawn = today;
        }
        title.setText((Plan.month(month.atDay(1)) + " " + month.getYear()).toUpperCase(Locale.ROOT));
        title.setTextColor(month.equals(YearMonth.now()) ? look.text : look.accent);
        days.show(month, day);
        list.removeAllViews();
        head(Plan.name(day, today));
        List<Plans.Seen> on = core.plans.on(day);
        if (on.isEmpty()) {
            list.addView(look.words("Nothing", 14, look.dull), look.wide(8));
        }
        on.forEach(this::add);
        for (Plans.Seen schedule : core.plans.schedules(day)) {
            boolean works = !schedule.plan().starts(day, day, day).isEmpty();
            list.addView(look.button(schedule.plan().title + (works ? ": take the day off" : ": work this day"), () -> {
                core.plans.shift(schedule.id(), day);
                core.planned();
            }), look.wide(8));
        }
        List<Plans.Seen> some = core.plans.someday();
        if (!some.isEmpty()) {
            head("Some day");
            some.forEach(this::add);
        }
        // The days of work are seen in the month, and are too many here.
        List<Plans.Seen> next = core.plans.between(today.plusDays(1), today.plusDays(AHEAD));
        next.removeIf(seen -> seen.plan().kind.equals(Plan.SHIFTS) || seen.day().equals(day) || !seen.day().isAfter(today));
        LocalDate last = null;
        for (Plans.Seen seen : next.subList(0, Math.min(MOST, next.size()))) {
            if (!seen.day().equals(last)) {
                last = seen.day();
                head(Plan.name(last, today));
            }
            add(seen);
        }
    }

    private void head(String words) {
        list.addView(look.line(words, 13, look.accent), look.wide(16));
    }

    private void add(Plans.Seen seen) {
        Plan plan = seen.plan();
        boolean over = seen.over(Shelf.now());
        LinearLayout words = look.column();
        words.setPadding(look.dp(12), 0, 0, 0);
        TextView name = look.line(plan.told(seen.day()), 16, over ? look.dull : look.text);
        words.addView(name);
        words.addView(look.line(plan.about(), 13, look.dull));
        LinearLayout row;
        if (plan.kind.equals(Plan.TODO)) {
            TextView box = look.key(plan.done != null ? "check_box" : "check_box_outline_blank", plan.done != null ? "Not done" : "Done", () -> {
                core.plans.done(seen.id(), plan.done == null);
                core.planned();
            });
            box.setTextColor(plan.done != null ? look.dull : look.accent);
            row = look.row(box);
            words.setPadding(look.dp(4), 0, 0, 0);
        } else {
            View mark = new View(activity);
            mark.setBackgroundColor(over ? look.edge : MonthView.tone(look, plan));
            row = look.row();
            row.addView(mark, new LinearLayout.LayoutParams(look.dp(3), look.dp(36)));
        }
        row.addView(words, Look.rest());
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setMinimumHeight(look.dp(52));
        row.setBackground(look.touched(null));
        row.setOnClickListener(view -> activity.startActivity(new Intent(activity, PlanActivity.class).putExtra("plan", seen.id()).putExtra("day", seen.day().toString())));
        list.addView(row);
    }
}
