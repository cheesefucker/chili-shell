package chili.link;

import android.app.Activity;
import android.app.DatePickerDialog;
import android.app.TimePickerDialog;
import android.graphics.Insets;
import android.os.Bundle;
import android.text.InputType;
import android.view.View;
import android.view.WindowInsets;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.time.DayOfWeek;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.function.Consumer;
import java.util.function.IntConsumer;

/** A plan, a new one or one that is changed. */
public final class PlanActivity extends Activity {
    private static final long SURE = 4_000;
    private static final int[][] BELLS = {{7 * Plan.DAY, Plan.DAY, 120, 30, 0}, {14 * Plan.DAY, 7 * Plan.DAY, 3 * Plan.DAY, Plan.DAY, 0}};
    private static final int DIALOG = android.R.style.Theme_DeviceDefault_Dialog_Alert;

    private Core core;
    private Look look;
    private String id;
    private Plan plan;
    /** The day it was opened from. */
    private LocalDate day;
    private EditText title;
    private EditText place;
    private LinearLayout rest;
    private boolean sure;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        core = Core.get(this);
        look = new Look(this);
        id = getIntent().getStringExtra("plan");
        String from = getIntent().getStringExtra("day");
        day = from == null ? LocalDate.now() : LocalDate.parse(from);
        plan = state != null ? Plan.read(state.getString("draft", "")) : core.plans.get(id);
        if (plan == null) {
            id = null;
            plan = new Plan();
            plan.day = day;
            plan.remind = new ArrayList<>(plan.usual());
        }

        LinearLayout all = look.column();
        int side = look.dp(16);
        all.setPadding(side, look.dp(8), side, side);
        LinearLayout head = look.row(look.key("arrow_back", "Back", this::finish));
        head.addView(look.line(id == null ? "NEW" : "CHANGE", 17, look.text), Look.rest());
        TextView save = look.button("Save", this::save);
        look.burn(save, true);
        head.addView(save);
        all.addView(head);
        title = look.field("What");
        title.setSingleLine(true);
        title.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        title.setText(plan.title);
        all.addView(title, look.wide(12));
        place = look.field("Where");
        place.setSingleLine(true);
        place.setText(plan.place);
        all.addView(place, look.wide(8));
        rest = look.column();
        all.addView(rest);
        fill();

        ScrollView scroll = new ScrollView(this);
        scroll.addView(all);
        scroll.setOnApplyWindowInsetsListener((view, insets) -> {
            Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return WindowInsets.CONSUMED;
        });
        getWindow().setDecorFitsSystemWindows(false);
        setContentView(scroll);
        if (id == null) {
            title.requestFocus();
            getWindow().setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE | android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        }
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        words();
        state.putString("draft", plan.write());
    }

    private void words() {
        plan.title = title.getText().toString().strip();
        plan.place = place.getText().toString().strip();
    }

    private void save() {
        words();
        if (plan.title.isEmpty()) {
            title.requestFocus();
            title.setHint("Give it a name");
            return;
        }
        if (!plan.kind.equals(Plan.SHIFTS)) {
            plan.on = 0;
            plan.off = 0;
        }
        core.plans.put(id, plan);
        core.planned();
        finish();
    }

    // What can be chosen. It is made anew after every choice.

    private void head(String words) {
        rest.addView(look.line(words, 13, look.dull), look.wide(18));
    }

    private void changed() {
        fill();
    }

    private TextView choice(String words, boolean on, Runnable action) {
        TextView button = look.button(words, () -> {
            action.run();
            changed();
        });
        button.setPadding(look.dp(4), 0, look.dp(4), 0);
        button.setSelected(on);
        look.burn(button, on);
        return button;
    }

    private void kind(String kind) {
        boolean usual = sorted(plan.usual()).equals(sorted(plan.remind));
        plan.kind = kind;
        if (plan.day == null && !kind.equals(Plan.TODO)) {
            plan.day = day;
        }
        if (kind.equals(Plan.SHIFTS) && plan.on == 0) {
            plan.on = 2;
            plan.off = 2;
        }
        if (kind.equals(Plan.BIRTHDAY)) {
            plan.minute = null;
            plan.length = 0;
        }
        if (!kind.equals(Plan.EVENT)) {
            plan.repeat = "never";
            plan.days = 1;
        }
        if (kind.equals(Plan.TODO) || kind.equals(Plan.BIRTHDAY)) {
            plan.last = null;
            plan.length = 0;
        }
        if (usual) {
            plan.remind = new ArrayList<>(plan.usual());
        }
    }

    private static List<Integer> sorted(List<Integer> bells) {
        return bells.stream().sorted(Comparator.reverseOrder()).toList();
    }

    /** Changes when it is, and what it reminds of by itself goes with it. */
    private void when(Runnable change) {
        boolean usual = sorted(plan.usual()).equals(sorted(plan.remind));
        change.run();
        if (usual) {
            plan.remind = new ArrayList<>(plan.usual());
        }
    }

    private void fill() {
        rest.removeAllViews();
        rest.addView(look.even(
            choice("Event", plan.kind.equals(Plan.EVENT), () -> kind(Plan.EVENT)),
            choice("To do", plan.kind.equals(Plan.TODO), () -> kind(Plan.TODO))), look.wide(12));
        rest.addView(look.even(
            choice("Birthday", plan.kind.equals(Plan.BIRTHDAY), () -> kind(Plan.BIRTHDAY)),
            choice("Work", plan.kind.equals(Plan.SHIFTS), () -> kind(Plan.SHIFTS))), look.wide(8));
        place.setVisibility(plan.kind.equals(Plan.EVENT) || plan.kind.equals(Plan.SHIFTS) ? View.VISIBLE : View.GONE);

        head(plan.kind.equals(Plan.SHIFTS) ? "THE FIRST DAY OF WORK" : "DAY");
        TextView date = look.button(plan.day == null ? "Some day" : date(plan.day, plan.kind.equals(Plan.BIRTHDAY) && plan.yearless), () -> ask(plan.day == null ? day : plan.day, chosen -> when(() -> plan.day = chosen)));
        if (plan.kind.equals(Plan.TODO) && plan.day != null) {
            rest.addView(look.even(date, choice("Some day", false, () -> when(() -> {
                plan.day = null;
                plan.minute = null;
            }))), look.wide(8));
        } else if (plan.kind.equals(Plan.BIRTHDAY)) {
            rest.addView(look.even(date, choice("No year", plan.yearless, () -> plan.yearless = !plan.yearless)), look.wide(8));
        } else {
            rest.addView(date, look.wide(8));
        }
        if (plan.kind.equals(Plan.SHIFTS)) {
            head("DAYS OF WORK AND OF REST");
            rest.addView(look.even(stepper(plan.on, 1, number -> plan.on = number), stepper(plan.off, 0, number -> plan.off = number)), look.wide(8));
            rest.addView(look.even(
                choice("2/2", plan.on == 2 && plan.off == 2, () -> rhythm(2, 2)),
                choice("1/3", plan.on == 1 && plan.off == 3, () -> rhythm(1, 3)),
                choice("5/2", plan.on == 5 && plan.off == 2, () -> {
                    rhythm(5, 2);
                    // Such a week begins on Monday.
                    plan.day = plan.day.with(DayOfWeek.MONDAY);
                })), look.wide(8));
        }
        if (plan.day != null && !plan.kind.equals(Plan.BIRTHDAY)) {
            hours();
        }
        if (plan.kind.equals(Plan.EVENT)) {
            head("AGAIN");
            rest.addView(look.even(again("Never", "never"), again("Day", "daily"), again("Week", "weekly")), look.wide(8));
            rest.addView(look.even(again("Month", "monthly"), again("Year", "yearly")), look.wide(8));
        }
        if (plan.kind.equals(Plan.SHIFTS) || plan.kind.equals(Plan.EVENT) && !plan.repeat.equals("never")) {
            head("UNTIL");
            TextView last = look.button(plan.last == null ? "Always" : date(plan.last, false), () -> ask(plan.last == null ? plan.day : plan.last, chosen -> plan.last = chosen));
            rest.addView(plan.last == null ? last : look.even(last, choice("Always", false, () -> plan.last = null)), look.wide(8));
        }
        if (plan.day != null) {
            head(plan.minute != null ? "REMIND BEFORE" : "REMIND AT 9:00, BEFORE");
            List<TextView> bells = new ArrayList<>();
            for (int before : BELLS[plan.minute != null ? 0 : 1]) {
                boolean on = plan.remind.contains(before);
                bells.add(choice(before == 0 ? "0" : Plan.before(before), on, () -> {
                    if (on) {
                        plan.remind.remove((Integer) before);
                    } else {
                        plan.remind.add(before);
                        plan.remind.sort(Comparator.reverseOrder());
                    }
                }));
            }
            rest.addView(look.even(bells.toArray(new View[0])), look.wide(8));
        }
        if (id != null) {
            if (plan.kind.equals(Plan.EVENT) && !plan.repeat.equals("never")) {
                rest.addView(look.button("Not on " + date(day, false), () -> {
                    plan.skip.add(day);
                    save();
                }), look.wide(24));
            }
            TextView remove = look.button(sure ? "Sure?" : "Delete", () -> {
                if (sure) {
                    core.plans.shelf.remove(id);
                    core.planned();
                    finish();
                    return;
                }
                sure = true;
                fill();
                core.main.postDelayed(() -> {
                    sure = false;
                    fill();
                }, SURE);
            });
            remove.setTextColor(look.error);
            rest.addView(remove, look.wide(plan.repeat.equals("never") ? 24 : 8));
        }
    }

    private void rhythm(int on, int off) {
        plan.on = on;
        plan.off = off;
    }

    private void hours() {
        head("TIME");
        if (plan.minute == null) {
            TextView whole = look.button("All day", () -> hour(9 * 60, minute -> when(() -> {
                plan.minute = minute;
                plan.days = 1;
            })));
            if (plan.kind.equals(Plan.EVENT) && plan.repeat.equals("never")) {
                rest.addView(look.even(whole, look.button(plan.days == 1 ? "1 day" : "To " + date(plan.day.plusDays(plan.days - 1L), false), () -> ask(plan.day.plusDays(plan.days - 1L), last -> plan.days = (int) Math.max(1, Math.min(366, last.toEpochDay() - plan.day.toEpochDay() + 1))))), look.wide(8));
            } else {
                rest.addView(whole, look.wide(8));
            }
            return;
        }
        List<View> all = new ArrayList<>();
        all.add(look.button(Plan.hour(plan.minute), () -> hour(plan.minute, minute -> plan.minute = minute)));
        if (!plan.kind.equals(Plan.TODO)) {
            int end = plan.minute + (plan.length == 0 ? 60 : plan.length);
            all.add(look.button(plan.length == 0 ? "No end" : "To " + Plan.hour(end), () -> hour(Math.floorMod(end, Plan.DAY), minute -> plan.length = Math.floorMod(minute - plan.minute, Plan.DAY))));
        }
        all.add(choice("All day", false, () -> when(() -> {
            plan.minute = null;
            plan.length = 0;
        })));
        rest.addView(look.even(all.toArray(new View[0])), look.wide(8));
    }

    private TextView again(String words, String repeat) {
        return choice(words, plan.repeat.equals(repeat), () -> {
            plan.repeat = repeat;
            if (repeat.equals("never")) {
                plan.last = null;
            } else {
                plan.days = 1;
            }
        });
    }

    private LinearLayout stepper(int now, int least, IntConsumer change) {
        TextView number = look.line(String.valueOf(now), 18, look.text);
        number.setGravity(android.view.Gravity.CENTER);
        LinearLayout row = look.row(less(() -> {
            change.accept(Math.max(least, now - 1));
            changed();
        }));
        row.addView(number, Look.rest());
        row.addView(look.key("add", "More", () -> {
            change.accept(Math.min(30, now + 1));
            changed();
        }));
        row.setBackground(look.box(look.surface, look.edge));
        return row;
    }

    private TextView less(Runnable action) {
        TextView button = look.line("-", 22, look.text);
        button.setGravity(android.view.Gravity.CENTER);
        button.setMinWidth(look.dp(46));
        button.setMinHeight(look.dp(46));
        button.setContentDescription("Less");
        button.setBackground(look.touched(null));
        button.setOnClickListener(view -> action.run());
        return button;
    }

    private static String date(LocalDate day, boolean yearless) {
        String short_ = day.getDayOfMonth() + " " + Plan.month(day).substring(0, 3);
        return yearless ? short_ : Plan.weekday(day.getDayOfWeek()).substring(0, 3) + " " + short_ + " " + day.getYear();
    }

    private void ask(LocalDate from, Consumer<LocalDate> chosen) {
        DatePickerDialog dialog = new DatePickerDialog(this, DIALOG, (view, year, month, number) -> {
            chosen.accept(LocalDate.of(year, month + 1, number));
            changed();
        }, from.getYear(), from.getMonthValue() - 1, from.getDayOfMonth());
        dialog.getDatePicker().setFirstDayOfWeek(java.util.Calendar.MONDAY);
        dialog.show();
    }

    private void hour(int from, IntConsumer chosen) {
        new TimePickerDialog(this, DIALOG, (view, hour, minute) -> {
            chosen.accept(hour * 60 + minute);
            changed();
        }, from / 60, from % 60, true).show();
    }
}
