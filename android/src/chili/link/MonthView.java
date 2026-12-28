package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.VelocityTracker;
import android.view.ViewConfiguration;

import java.time.LocalDate;
import java.time.LocalTime;
import java.time.YearMonth;
import java.time.temporal.ChronoUnit;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** A week with the hours of its days, and unfolded its month, as pages that go with the finger. A long touch and a pull over the days takes all of them. */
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
    /** A day of the week, with its hours under the number. */
    private static final int TALL = 134;
    private static final int TOP = 44;
    private static final int BOTTOM = 114;
    /** The hours that are always seen; an earlier or later plan makes them more. */
    private static final int EARLY = 7 * 60;
    private static final int LATE = 23 * 60;

    /** A plan between two minutes of a day. */
    private static final class Block {
        int from;
        int to;
        int tone;
        boolean over;
        /** Two at the same time share the width: 0 is all of it, and then its left and right half. */
        int lane;
    }

    /** What is on a week. */
    private static final class Marks {
        final int[] tones = new int[7];
        final boolean[] work = new boolean[7];
        final List<List<Block>> blocks = new ArrayList<>();
        final List<List<Block>> shifts = new ArrayList<>();
        /** Those of whole days, in two lines. */
        final int[][] whole = new int[2][7];
        final String[] whose = new String[14];
        final String[] words = new String[7];
        final int[] inks = new int[7];
        int early = EARLY;
        int late = LATE;

        Marks() {
            for (int i = 0; i < 7; i++) {
                blocks.add(new ArrayList<>());
                shifts.add(new ArrayList<>());
            }
        }
    }

    private final Plans plans;
    private final Hand hand;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Map<LocalDate, Marks> marks = new HashMap<>();
    /** The pages are counted from this month. */
    private final YearMonth base = YearMonth.now();
    /** And those of the weeks from this one. */
    private final LocalDate monday = monday(LocalDate.now());
    private final Spring week = new Spring(0, 210, 27, 0.001f);
    /** Whether the hours are seen. */
    private final Spring hours = new Spring(1, 230, 26, 0.001f);
    private final Path path = new Path();
    private final float[] corners = new float[8];
    private float[] points = new float[256];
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
        boolean weekly = weekly();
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
        int at = weeks(day);
        if (weekly) {
            // The month under the week changes unseen. Only the last week of a long way is seen.
            if (Math.abs(at - week.value) > 2) {
                week.jump(at - Math.signum(at - week.value));
            }
            week.to(at);
            settle();
        } else {
            week.jump(at);
        }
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

    /** Only the days are seen, as there is something else to do. */
    void small(boolean on) {
        hours.to(on ? 0 : 1);
        wake();
    }

    /** How high the week is once it lies, with its hours or without. */
    int lying(boolean small) {
        return look.dp(HEAD + (small ? ROW : TALL));
    }

    /** It is folded, and does not move any more. */
    boolean lies() {
        return fold.value == 1 && rows.value == rows.target() && hours.value == hours.target() && folded();
    }

    /** The weeks are the pages, and not the months. */
    private boolean weekly() {
        return folded() && fold.value == 1 && page.value == page.target() && frameY.value == frameY.target();
    }

    private void settle() {
        fold.jump(fold.target());
        page.jump(page.target());
        rows.jump(rows.target());
        frameY.jump(frameY.target());
    }

    private static LocalDate monday(LocalDate day) {
        return day.minusDays(day.getDayOfWeek().getValue() - 1);
    }

    private int weeks(LocalDate day) {
        return (int) ChronoUnit.WEEKS.between(monday, monday(day));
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

    private Marks marks(LocalDate first) {
        return marks.computeIfAbsent(first, monday -> {
            Marks all = new Marks();
            long now = Shelf.now();
            for (Plans.Seen seen : plans.between(monday, monday.plusDays(6))) {
                Plan plan = seen.plan();
                int at = (int) ChronoUnit.DAYS.between(monday, seen.day());
                boolean shift = plan.kind.equals(Plan.SHIFTS);
                if (shift && at >= 0) {
                    all.work[at] = true;
                }
                if (plan.minute != null) {
                    hours(all, seen, at, shift, now);
                }
                if (shift || plan.done != null) {
                    continue;
                }
                int last = Math.min(6, plan.minute == null ? at + plan.days - 1 : at);
                for (int i = Math.max(0, at); i <= last; i++) {
                    // A birthday is the one that must not be missed.
                    if (all.tones[i] == 0 || plan.kind.equals(Plan.BIRTHDAY)) {
                        all.tones[i] = look.tone(plan);
                    }
                }
                if (plan.minute == null) {
                    whole(all, seen, Math.max(0, at), last);
                }
            }
            return all;
        });
    }

    /** One that goes past midnight is on more than one day. */
    private void hours(Marks all, Plans.Seen seen, int at, boolean shift, long now) {
        Plan plan = seen.plan();
        int end = plan.minute + plan.length;
        for (int i = Math.max(0, at); i < 7 && (i == at || (i - at) * Plan.DAY < end); i++) {
            Block block = new Block();
            block.from = Math.max(0, plan.minute - (i - at) * Plan.DAY);
            block.to = Math.min(Plan.DAY, end - (i - at) * Plan.DAY);
            block.tone = look.tone(plan);
            block.over = seen.over(now);
            all.early = Math.min(all.early, block.from / 60 * 60);
            all.late = Math.max(all.late, (block.to + 59) / 60 * 60);
            if (shift) {
                all.shifts.get(i).add(block);
            } else {
                for (Block other : all.blocks.get(i)) {
                    if (other.from < Math.max(block.to, block.from + 30) && Math.max(other.to, other.from + 30) > block.from) {
                        other.lane = other.lane == 0 ? 1 : other.lane;
                        block.lane = 3 - other.lane;
                    }
                }
                all.blocks.get(i).add(block);
            }
            // Below it is told when the first one begins, and else how long the work is.
            if (i == at && (all.words[i] == null || !shift && all.inks[i] == look.sun)) {
                all.words[i] = shift ? hour(plan.minute) + "-" + hour(end % Plan.DAY) : Plan.hour(plan.minute);
                all.inks[i] = block.tone;
            }
        }
    }

    private static String hour(int minute) {
        return String.valueOf((minute + 30) / 60);
    }

    /** It takes the first line that is free on all of its days. */
    private void whole(Marks all, Plans.Seen seen, int from, int to) {
        for (int line = 0; line < 2; line++) {
            boolean free = true;
            for (int i = from; i <= to; i++) {
                free &= all.whole[line][i] == 0;
            }
            if (free) {
                for (int i = from; i <= to; i++) {
                    all.whole[line][i] = look.tone(seen.plan());
                    all.whose[line * 7 + i] = seen.id() + seen.day();
                }
                return;
            }
        }
    }

    /** What the hours add to a line of days. */
    private float more() {
        return look.dp(TALL - ROW) * hours.value;
    }

    private int height() {
        return look.dp(HEAD) + Math.round(between(rows.value * look.dp(ROW), look.dp(ROW) + more(), fold.value));
    }

    @Override
    protected void onMeasure(int width, int height) {
        tall = height();
        setMeasuredDimension(MeasureSpec.getSize(width), tall);
    }

    @Override
    boolean step(float time) {
        boolean moves = page.step(time) | week.step(time) | hours.step(time) | rows.step(time) | fold.step(time) | frameX.step(time) | frameY.step(time);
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
        boolean weekly = weekly();
        float at = weekly ? week.value : page.value;
        int low = (int) Math.floor(at);
        for (int i = low; i <= low + 1; i++) {
            float shift = i - at;
            if (Math.abs(shift) < 1) {
                canvas.save();
                canvas.translate(shift * getWidth(), 0);
                if (weekly) {
                    line(canvas, monday.plusWeeks(i), null, 0, hours.value, wide);
                } else {
                    days(canvas, base.plusMonths(i), wide);
                }
                canvas.restore();
            }
        }
        if (weekly) {
            // It stays, and the weeks go under it.
            frame(canvas, 0, look.dp(ROW) + more(), wide);
        }
        canvas.restore();
    }

    private void days(Canvas canvas, YearMonth of, float wide) {
        float row = look.dp(ROW);
        LocalDate first = of.atDay(1).minusDays(before(of));
        boolean own = YearMonth.from(day).equals(of);
        // Folded, the week of the day comes up to the first line, and its hours unfold.
        int chosen = cell(of, day);
        boolean here = chosen >= 0 && chosen < 42;
        float up = here ? fold.value * (own ? frameY.value : chosen / 7) * row : 0;
        float open = here ? fold.value * hours.value : 0;
        float more = here ? fold.value * more() : 0;
        for (int i = 0; i < 6; i++) {
            float y = row * i - up + (here && i > chosen / 7 ? more : 0);
            float tall = row + (here && i == chosen / 7 ? more : 0);
            if (y + tall > 0 && y < getHeight()) {
                line(canvas, first.plusWeeks(i), of, y, here && i == chosen / 7 ? open : 0, wide);
            }
        }
        if (own) {
            frame(canvas, frameY.value * row - up, row + more, wide);
        }
    }

    private void frame(Canvas canvas, float y, float tall, float wide) {
        float x = frameX.value * wide;
        float in = look.dp(2);
        float round = look.dp(9);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(look.dp(1.6f));
        paint.setColor(look.text);
        canvas.drawRoundRect(x + in, y + in, x + wide - in, y + tall - in, round, round, paint);
        paint.setStyle(Paint.Style.FILL);
    }

    /** A piece of a band: only its ends are round. */
    private void band(Canvas canvas, float left, float top, float right, float bottom, boolean begins, boolean ends, float round) {
        for (int i = 0; i < 8; i++) {
            corners[i] = (i < 2 || i > 5 ? begins : ends) ? round : 0;
        }
        path.rewind();
        path.addRoundRect(left, top, right, bottom, corners, Path.Direction.CW);
        canvas.drawPath(path, paint);
    }

    /** Seven days. `of` is their month, if the others are to be faint, and `open` how much is seen of the hours. */
    private void line(Canvas canvas, LocalDate first, YearMonth of, float y, float open, float wide) {
        float row = look.dp(ROW) + look.dp(TALL - ROW) * open;
        LocalDate today = LocalDate.now();
        LocalDate left = pulled != null ? pulled.isBefore(to) ? pulled : to : from;
        LocalDate right = pulled != null ? pulled.isBefore(to) ? to : pulled : to;
        float in = look.dp(2);
        float round = look.dp(9);
        Marks marks = marks(first);
        for (int i = 0; i < 7; i++) {
            LocalDate at = first.plusDays(i);
            float x = wide * i;
            boolean ours = of == null || YearMonth.from(at).equals(of) || folded();
            // The days of work that follow each other are one band. With the hours it is told there.
            if (marks.work[i] && open < 1) {
                boolean begins = i == 0 || !marks.work[i - 1];
                boolean ends = i == 6 || !marks.work[i + 1];
                paint.setColor(mix(look.surface, look.sun, (ours && !at.isBefore(today) ? 0.24f : 0.1f) * (1 - open)));
                band(canvas, x + (begins ? in : 0), y + look.dp(3), x + wide - (ends ? in : 0), y + row - look.dp(3), begins, ends, round);
            }
            if (left != null && !at.isBefore(left) && !at.isAfter(right)) {
                boolean begins = at.equals(left) || i == 0;
                boolean ends = at.equals(right) || i == 6;
                paint.setColor(look.accent & 0xffffff | 0x48000000);
                band(canvas, x + (begins ? in : 0), y + in, x + wide - (ends ? in : 0), y + row - in, begins, ends, round);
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
            if (marks.tones[i] != 0 && open < 1) {
                paint.setColor(mix(look.surface, faint ? look.low : marks.tones[i], 1 - open));
                canvas.drawCircle(middle, y + look.dp(35), look.dp(2.6f), paint);
            }
            if (open > 0) {
                canvas.save();
                canvas.clipRect(x, y, x + wide, y + row);
                column(canvas, marks, i, x, y, wide, Math.min(1, open), faint, now);
                canvas.restore();
            }
        }
    }

    /** The hours of a day from above to below, in the dots of the ring. */
    private void column(Canvas canvas, Marks marks, int i, float x, float y, float wide, float open, boolean faint, boolean now) {
        float left = x + look.dp(6);
        float right = x + wide - look.dp(6);
        float top = y + look.dp(TOP);
        float tall = look.dp(BOTTOM - TOP);
        float span = marks.late - marks.early;
        for (int line = 0; line < 2; line++) {
            int tone = marks.whole[line][i];
            if (tone != 0) {
                String own = marks.whose[line * 7 + i];
                boolean begins = i == 0 || !own.equals(marks.whose[line * 7 + i - 1]);
                boolean ends = i == 6 || !own.equals(marks.whose[line * 7 + i + 1]);
                float above = y + look.dp(31 + 5 * line);
                paint.setColor(mix(look.surface, faint ? look.low : tone, open));
                band(canvas, begins ? left : x, above, ends ? right : x + wide, above + look.dp(3), begins, ends, look.dp(1.5f));
            }
        }
        // What is gone of the day is dark, as on the ring.
        float gone = faint ? marks.late : now ? LocalTime.now().toSecondOfDay() / 60f : -1;
        float dot = Math.max(2, Math.round(look.dp(10) / 5.8f));
        int across = (int) ((right - left) / dot);
        float start = left + (right - left - across * dot) / 2 + dot / 2;
        paint.setStrokeCap(Paint.Cap.SQUARE);
        paint.setStrokeWidth(dot);
        paint.setAntiAlias(false);
        for (int line = 0; line < (int) (tall / dot); line++) {
            float minute = marks.early + (line + 0.5f) * dot / tall * span;
            boolean work = false;
            for (Block shift : marks.shifts.get(i)) {
                work |= minute >= shift.from && minute < shift.to;
            }
            float sun = 0.5f - 0.5f * (float) Math.cos(minute / Plan.DAY * 2 * Math.PI);
            float level = work ? 0.42f : 0.1f + 0.16f * sun;
            int count = 0;
            for (int c = 0; c < across; c++) {
                if (Dots.dither(c, line, level)) {
                    points[count++] = start + c * dot;
                    points[count++] = top + (line + 0.5f) * dot;
                }
            }
            int light = work ? look.sun : look.light(minute / Plan.DAY % 1);
            paint.setColor(mix(look.surface, light, (minute < gone ? 0.3f : work ? 0.75f : 0.55f) * open));
            canvas.drawPoints(points, 0, count, paint);
        }
        paint.setAntiAlias(true);
        float half = (left + right) / 2;
        for (Block block : marks.blocks.get(i)) {
            float a = top + (block.from - marks.early) / span * tall;
            float b = Math.max(a + look.dp(4), top + (block.to - marks.early) / span * tall);
            float past = Math.max(0, b - top - tall);
            float l = block.lane == 2 ? half + look.dp(1) : left;
            float r = block.lane == 1 ? half - look.dp(1) : right;
            // A dark rim keeps it apart from the dots and from the next one.
            paint.setColor(look.surface);
            canvas.drawRect(l - 1, a - past - look.dp(1), r + 1, b - past + look.dp(1), paint);
            paint.setColor(mix(look.surface, block.over || faint ? look.low : block.tone, open));
            float bend = Math.min(look.dp(3), (b - a) / 2);
            canvas.drawRoundRect(l, a - past, r, b - past, bend, bend, paint);
        }
        if (now && gone >= marks.early && gone <= marks.late) {
            float at = top + (gone - marks.early) / span * tall;
            paint.setColor(mix(look.surface, look.hot, open));
            canvas.drawRoundRect(x + look.dp(4), at - look.dp(1), x + wide - look.dp(4), at + look.dp(1), look.dp(1), look.dp(1), paint);
        }
        if (marks.words[i] != null) {
            paint.setTextSize(look.dp(10));
            paint.setColor(mix(look.surface, faint ? look.low : marks.inks[i], open));
            canvas.drawText(marks.words[i], x + wide / 2, y + look.dp(TALL - 9), paint);
        }
    }

    // The finger.

    private LocalDate under(MotionEvent event) {
        float row = look.dp(ROW);
        int column = Math.max(0, Math.min(6, (int) (event.getX() * 7 / Math.max(1, getWidth()))));
        int line = (int) Math.floor((event.getY() - look.dp(HEAD)) / row);
        if (folded()) {
            return monday(day).plusDays(column);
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
                if (folded()) {
                    settle();
                }
                stood = folded() ? week.value : page.value;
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
                if (pages) {
                    // One swipe is one page, and past it there is only a little.
                    float to = Math.max(-1.12f, Math.min(1.12f, -way / getWidth()));
                    (folded() ? week : page).jump(stood + to);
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
            week.to(weeks(day));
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
