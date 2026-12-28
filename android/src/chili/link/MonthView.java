package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.View;

import java.time.LocalDate;
import java.time.YearMonth;
import java.time.temporal.ChronoUnit;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

/** A month as the shell draws it: marks under the days that have something, and a line over those of work. */
final class MonthView extends View {
    private static final String[] LETTERS = {"M", "T", "W", "T", "F", "S", "S"};

    private final Look look;
    private final Plans plans;
    private final Consumer<LocalDate> chosen;
    private final Consumer<Integer> turned;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final GestureDetector hand;
    private final List<List<Integer>> marks = new ArrayList<>();
    private final boolean[] work = new boolean[31];
    private YearMonth month = YearMonth.now();
    private LocalDate day = LocalDate.now();

    MonthView(Context context, Look look, Plans plans, Consumer<LocalDate> chosen, Consumer<Integer> turned) {
        super(context);
        this.look = look;
        this.plans = plans;
        this.chosen = chosen;
        this.turned = turned;
        paint.setTypeface(look.words("", 15, look.text).getTypeface());
        paint.setTextAlign(Paint.Align.CENTER);
        hand = new GestureDetector(context, new GestureDetector.SimpleOnGestureListener() {
            @Override
            public boolean onDown(MotionEvent event) {
                return true;
            }

            @Override
            public boolean onSingleTapUp(MotionEvent event) {
                int index = (int) (event.getY() / tall() - 1) * 7 + Math.min(6, (int) (event.getX() * 7 / getWidth()));
                int number = index - before() + 1;
                if (event.getY() >= tall() && number >= 1 && number <= month.lengthOfMonth()) {
                    performClick();
                    chosen.accept(month.atDay(number));
                }
                return true;
            }

            @Override
            public boolean onFling(MotionEvent from, MotionEvent to, float x, float y) {
                if (Math.abs(x) > Math.abs(y) * 1.5f) {
                    turned.accept(x < 0 ? 1 : -1);
                    return true;
                }
                return false;
            }
        });
        setContentDescription("Month");
    }

    void show(YearMonth month, LocalDate day) {
        this.month = month;
        this.day = day;
        marks.clear();
        java.util.Arrays.fill(work, false);
        for (int i = 0; i < month.lengthOfMonth(); i++) {
            marks.add(new ArrayList<>());
        }
        for (Plans.Seen seen : plans.between(month.atDay(1), month.atEndOfMonth())) {
            int first = (int) ChronoUnit.DAYS.between(month.atDay(1), seen.day());
            if (seen.plan().kind.equals(Plan.SHIFTS)) {
                if (first >= 0) {
                    work[first] = true;
                }
                continue;
            }
            int tone = tone(look, seen.plan());
            int last = seen.plan().minute == null ? first + seen.plan().days - 1 : first;
            for (int i = Math.max(0, first); i <= Math.min(last, marks.size() - 1); i++) {
                if (!marks.get(i).contains(tone)) {
                    marks.get(i).add(tone);
                }
            }
        }
        invalidate();
    }

    static int tone(Look look, Plan plan) {
        return switch (plan.kind) {
            case Plan.BIRTHDAY -> look.warm;
            case Plan.TODO -> look.text;
            case Plan.SHIFTS -> look.dull;
            default -> look.accent;
        };
    }

    private int before() {
        return month.atDay(1).getDayOfWeek().getValue() - 1;
    }

    private float tall() {
        return look.dp(46);
    }

    @Override
    protected void onMeasure(int width, int height) {
        setMeasuredDimension(MeasureSpec.getSize(width), (int) (tall() * 7));
    }

    @Override
    @SuppressWarnings("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        return hand.onTouchEvent(event) || super.onTouchEvent(event);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float wide = getWidth() / 7f;
        float tall = tall();
        LocalDate today = LocalDate.now();
        paint.setTextSize(look.dp(15));
        float base = tall / 2 - (paint.ascent() + paint.descent()) / 2;
        for (int i = 0; i < 7; i++) {
            paint.setColor(i >= 5 ? look.accent : look.dull);
            canvas.drawText(LETTERS[i], wide * (i + 0.5f), base, paint);
        }
        for (int number = 1; number <= month.lengthOfMonth(); number++) {
            LocalDate at = month.atDay(number);
            int index = before() + number - 1;
            float x = wide * (index % 7);
            float y = tall * (index / 7 + 1);
            boolean now = at.equals(today);
            float in = look.dp(2);
            if (now) {
                paint.setColor(look.accent);
                canvas.drawRoundRect(x + in, y + in, x + wide - in, y + tall - in, look.dp(8), look.dp(8), paint);
            }
            if (at.equals(day)) {
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(look.dp(1.5f));
                paint.setColor(look.text);
                canvas.drawRoundRect(x + in, y + in, x + wide - in, y + tall - in, look.dp(8), look.dp(8), paint);
                paint.setStyle(Paint.Style.FILL);
            }
            boolean past = at.isBefore(today);
            paint.setColor(now ? look.surface : past ? look.edge : index % 7 >= 5 ? look.dull : look.text);
            canvas.drawText(String.valueOf(number), x + wide / 2, y + base, paint);
            if (work[number - 1]) {
                paint.setColor(now ? look.surface : past ? look.edge : look.dull);
                canvas.drawRect(x + wide * 0.28f, y + look.dp(7), x + wide * 0.72f, y + look.dp(9), paint);
            }
            List<Integer> tones = marks.size() < number ? List.of() : marks.get(number - 1);
            int count = Math.min(3, tones.size());
            float left = x + wide / 2 - (count * look.dp(7) - look.dp(3)) / 2f;
            for (int i = 0; i < count; i++) {
                paint.setColor(now ? look.surface : past ? look.edge : tones.get(i));
                canvas.drawRect(left + i * look.dp(7), y + tall - look.dp(10), left + i * look.dp(7) + look.dp(4), y + tall - look.dp(7), paint);
            }
        }
    }
}
