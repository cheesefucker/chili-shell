package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.VelocityTracker;
import android.view.ViewConfiguration;

import java.time.LocalDate;
import java.time.YearMonth;
import java.time.temporal.ChronoUnit;
import java.util.HashMap;
import java.util.Map;

/** A week, and unfolded its month, as pages that go with the finger. A long touch and a pull over the days takes all of them. */
final class MonthView extends Live {
    interface Hand {
        void chosen(LocalDate day);

        /** So many months further. */
        void turned(int months);

        void span(LocalDate from, LocalDate to);

        /** The week was pulled down like a blind. */
        void pulled();
    }

    private static final String[] NAMES = {"Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"};
    private static final int HEAD = 24;
    private static final int ROW = 46;

    /** What is on the six weeks of a month. */
    private static final class Marks {
        final int[] tones = new int[42];
        final boolean[] work = new boolean[42];
    }

    private final Plans plans;
    private final Hand hand;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Map<YearMonth, Marks> marks = new HashMap<>();
    /** The pages are counted from this month. */
    private final YearMonth base = YearMonth.now();
    private final Spring page = new Spring(0, 210, 27, 0.001f);
    private final Spring rows = new Spring(6, 260, 27, 0.002f);
    private final Spring fold = new Spring(1, 230, 26, 0.001f);
    private final Spring frameX = new Spring(0, 480, 28, 0.002f);
    private final Spring frameY = new Spring(0, 480, 28, 0.002f);
    private final Runnable longer = this::hold;
    private YearMonth month = base;
    private LocalDate day = LocalDate.now();
    private LocalDate from;
    private LocalDate to;
    private LocalDate pulled;
    private VelocityTracker speed;
    private float downX;
    private float downY;
    private float stood;
    private boolean pages;
    private boolean down;
    private boolean fresh = true;
    private int tall;

    MonthView(Context context, Look look, Plans plans, Hand hand) {
        super(context, look);
        this.plans = plans;
        this.hand = hand;
        paint.setTypeface(look.mono());
        paint.setTextAlign(Paint.Align.CENTER);
        setContentDescription("Month");
    }

    /** `from` and `to` are the days of the plan that is written. */
    void show(YearMonth month, LocalDate day, LocalDate from, LocalDate to) {
        this.month = month;
        this.day = day;
        this.from = from;
        this.to = to;
        marks.clear();
        int cell = cell(YearMonth.from(day), day);
        page.to(ChronoUnit.MONTHS.between(base, month));
        rows.to((before(month) + month.lengthOfMonth() + 6) / 7);
        frameX.to(cell % 7);
        frameY.to(cell / 7);
        if (fresh) {
            fresh = false;
            page.jump(page.target());
            rows.jump(rows.target());
            frameX.jump(frameX.target());
            frameY.jump(frameY.target());
        }
        wake();
    }

    void fold(boolean on) {
        fold.to(on ? 1 : 0);
        wake();
    }

    /** It is folded, and does not move any more. */
    boolean lies() {
        return fold.value == 1 && rows.value == rows.target() && folded();
    }

    boolean folded() {
        return fold.target() == 1;
    }

    private static int before(YearMonth month) {
        return month.atDay(1).getDayOfWeek().getValue() - 1;
    }

    private static int cell(YearMonth month, LocalDate day) {
        return (int) ChronoUnit.DAYS.between(month.atDay(1), day) + before(month);
    }

    private Marks marks(YearMonth of) {
        return marks.computeIfAbsent(of, month -> {
            Marks all = new Marks();
            LocalDate first = month.atDay(1).minusDays(before(month));
            for (Plans.Seen seen : plans.between(first, first.plusDays(41))) {
                Plan plan = seen.plan();
                int at = (int) ChronoUnit.DAYS.between(first, seen.day());
                if (plan.kind.equals(Plan.SHIFTS)) {
                    if (at >= 0) {
                        all.work[at] = true;
                    }
                    continue;
                }
                if (plan.done != null) {
                    continue;
                }
                int last = plan.minute == null ? at + plan.days - 1 : at;
                for (int i = Math.max(0, at); i <= Math.min(last, 41); i++) {
                    // A birthday is the one that must not be missed.
                    if (all.tones[i] == 0 || plan.kind.equals(Plan.BIRTHDAY)) {
                        all.tones[i] = look.tone(plan);
                    }
                }
            }
            return all;
        });
    }

    private int height() {
        return look.dp(HEAD) + Math.round(look.dp(ROW) * between(rows.value, 1, fold.value));
    }

    @Override
    protected void onMeasure(int width, int height) {
        tall = height();
        setMeasuredDimension(MeasureSpec.getSize(width), tall);
    }

    @Override
    boolean step(float time) {
        boolean moves = page.step(time) | rows.step(time) | fold.step(time) | frameX.step(time) | frameY.step(time);
        if (height() != tall) {
            post(this::requestLayout);
        }
        return moves;
    }

    @Override
    void paint(Canvas canvas) {
        float wide = getWidth() / 7f;
        paint.setTextSize(look.dp(12));
        for (int i = 0; i < 7; i++) {
            paint.setColor(look.dull);
            canvas.drawText(NAMES[i], wide * (i + 0.5f), look.dp(15), paint);
        }
        canvas.save();
        canvas.clipRect(0, look.dp(HEAD), getWidth(), getHeight());
        canvas.translate(0, look.dp(HEAD));
        int low = (int) Math.floor(page.value);
        for (int at = low; at <= low + 1; at++) {
            float shift = at - page.value;
            if (Math.abs(shift) < 1) {
                canvas.save();
                canvas.translate(shift * getWidth(), 0);
                days(canvas, base.plusMonths(at), wide);
                canvas.restore();
            }
        }
        canvas.restore();
    }

    private void days(Canvas canvas, YearMonth of, float wide) {
        float row = look.dp(ROW);
        LocalDate today = LocalDate.now();
        LocalDate first = of.atDay(1).minusDays(before(of));
        boolean own = YearMonth.from(day).equals(of);
        // Folded, the week of the day comes up to the first line.
        int chosen = cell(of, day);
        float up = chosen >= 0 && chosen < 42 ? fold.value * (own ? frameY.value : chosen / 7) * row : 0;
        LocalDate left = pulled != null ? pulled.isBefore(to) ? pulled : to : from;
        LocalDate right = pulled != null ? pulled.isBefore(to) ? to : pulled : to;
        float in = look.dp(2);
        float round = look.dp(9);
        Marks marks = marks(of);
        for (int i = 0; i < 42; i++) {
            LocalDate at = first.plusDays(i);
            float x = wide * (i % 7);
            float y = row * (i / 7) - up;
            if (y + row <= 0 || y >= getHeight()) {
                continue;
            }
            boolean ours = YearMonth.from(at).equals(of) || folded();
            // The days of work that follow each other are one band.
            if (marks.work[i]) {
                boolean before = i % 7 > 0 && marks.work[i - 1];
                boolean after = i % 7 < 6 && marks.work[i + 1];
                paint.setColor(mix(look.surface, look.sun, ours && !at.isBefore(today) ? 0.24f : 0.1f));
                float corner = before || after ? 0 : round;
                canvas.drawRoundRect(x + (before ? 0 : in), y + look.dp(3), x + wide - (after ? 0 : in), y + row - look.dp(3), corner, corner, paint);
            }
            if (left != null && !at.isBefore(left) && !at.isAfter(right)) {
                paint.setColor(look.accent & 0xffffff | 0x48000000);
                float a = at.equals(left) || i % 7 == 0 ? in : 0;
                float b = at.equals(right) || i % 7 == 6 ? in : 0;
                canvas.drawRoundRect(x + a, y + in, x + wide - b, y + row - in, a > 0 && b > 0 ? round : 0, a > 0 && b > 0 ? round : 0, paint);
            }
            boolean now = at.equals(today);
            boolean faint = !ours || at.isBefore(today);
            float middle = x + wide / 2;
            if (now) {
                paint.setColor(look.accent);
                canvas.drawRoundRect(middle - look.dp(17), y + look.dp(5), middle + look.dp(17), y + look.dp(28), look.dp(7), look.dp(7), paint);
            }
            paint.setTextSize(look.dp(16));
            paint.setColor(now ? look.surface : faint ? mix(look.edge, look.dull, 0.3f) : look.text);
            canvas.drawText(String.valueOf(at.getDayOfMonth()), middle, y + look.dp(22), paint);
            if (marks.tones[i] != 0) {
                paint.setColor(faint ? look.low : marks.tones[i]);
                canvas.drawCircle(middle, y + look.dp(35), look.dp(2.6f), paint);
            }
        }
        if (own) {
            float x = frameX.value * wide;
            float y = frameY.value * row - up;
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(look.dp(1.6f));
            paint.setColor(look.text);
            canvas.drawRoundRect(x + in, y + in, x + wide - in, y + row - in, round, round, paint);
            paint.setStyle(Paint.Style.FILL);
        }
    }

    // The finger.

    private LocalDate under(MotionEvent event) {
        float row = look.dp(ROW);
        int column = Math.max(0, Math.min(6, (int) (event.getX() * 7 / Math.max(1, getWidth()))));
        int line = (int) Math.floor((event.getY() - look.dp(HEAD)) / row);
        if (folded()) {
            line = cell(month, day) / 7;
        }
        return month.atDay(1).plusDays(Math.max(0, Math.min(5, line)) * 7L + column - before(month));
    }

    private void hold() {
        if (down && !pages) {
            pulled = to = held;
            claim(true);
            performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
            wake();
        }
    }

    private LocalDate held;

    @Override
    @SuppressWarnings("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN -> {
                down = true;
                pages = false;
                downX = event.getX();
                downY = event.getY();
                stood = page.value;
                held = under(event);
                // The page would take a pull down for itself.
                claim(folded());
                speed = VelocityTracker.obtain();
                speed.addMovement(event);
                postDelayed(longer, ViewConfiguration.getLongPressTimeout());
            }
            case MotionEvent.ACTION_MOVE -> {
                speed.addMovement(event);
                float way = event.getX() - downX;
                if (pulled != null) {
                    LocalDate now = under(event);
                    if (!now.equals(to)) {
                        to = now;
                        tick();
                    }
                } else if (!pages && Math.hypot(way, event.getY() - downY) > look.dp(9)) {
                    removeCallbacks(longer);
                    pages = Math.abs(way) > Math.abs(event.getY() - downY);
                    down = pages;
                    claim(pages);
                    if (!pages && folded() && event.getY() > downY) {
                        thud();
                        hand.pulled();
                    }
                }
                if (pages && !folded()) {
                    // One swipe is one page, and past it there is only a little.
                    float to = Math.max(-1.12f, Math.min(1.12f, -way / getWidth()));
                    page.jump(stood + to);
                }
            }
            case MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> up(event);
            default -> { }
        }
        wake();
        return true;
    }

    private void up(MotionEvent event) {
        removeCallbacks(longer);
        claim(false);
        boolean ends = event.getActionMasked() == MotionEvent.ACTION_UP;
        if (pulled != null) {
            LocalDate a = pulled.isBefore(to) ? pulled : to;
            LocalDate b = pulled.isBefore(to) ? to : pulled;
            pulled = null;
            from = to = null;
            if (ends) {
                hand.span(a, b);
            }
        } else if (pages) {
            speed.computeCurrentVelocity(1000);
            float way = (downX - event.getX() - speed.getXVelocity() * 0.18f) / getWidth();
            int by = !ends ? 0 : way > 0.35f ? 1 : way < -0.35f ? -1 : 0;
            page.to(ChronoUnit.MONTHS.between(base, month));
            if (by != 0) {
                tick();
                if (folded()) {
                    hand.chosen(day.plusWeeks(by));
                } else {
                    hand.turned(by);
                }
            }
        } else if (down && ends && event.getY() > look.dp(HEAD)) {
            performClick();
            thud();
            hand.chosen(held);
        }
        down = false;
        pages = false;
        speed.recycle();
        speed = null;
    }

    @Override
    public boolean performClick() {
        return super.performClick();
    }
}
