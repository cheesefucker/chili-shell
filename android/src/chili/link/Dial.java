package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.MotionEvent;

import java.time.LocalDate;
import java.time.LocalTime;
import java.util.ArrayList;
import java.util.List;

/** A day as a ring: noon is above and midnight below. A plan is drawn on it with a finger. The same as the ring of parts/plans.rs of the shell. */
final class Dial extends Dots {
    interface Hand {
        /** The finger has drawn a new one from this minute. */
        void began(int minute);

        /** The hours of the one that is written are others. */
        void changed();

        void picked(Plans.Seen seen);

        /** The middle was touched. */
        void middle();

        /** The finger is off the ring, and the page may move. */
        void released();
    }

    private enum Drag { NONE, DRAW, FROM, TO, WHOLE }

    private record Arc(float from, float to, int lane, int tone, int state, Plans.Seen seen) {}

    /** Only what the day is about now is bright. */
    private static final int MAIN = 0;
    private static final int LATER = 1;
    private static final int OVER = 2;

    private final Hand hand;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final List<Arc> arcs = new ArrayList<>();
    private final Spring from = new Spring(0, 620, 34, 0.05f);
    private final Spring to = new Spring(0, 620, 34, 0.05f);
    private final Spring grab = new Spring(0, 260, 20, 0.002f);
    private final Spring pop = new Spring(1, 300, 18, 0.002f);
    private float[] radius = new float[0];
    private float[] turn = new float[0];
    private int[] light = new int[0];
    private Draft draft;
    /** What is on now or next; only of this day. */
    private Plans.Focus focus;
    private LocalDate day = LocalDate.now();
    private Drag drag = Drag.NONE;
    /** Where the finger came down, in minutes, and how far from the beginning. */
    private int began;
    private int past;
    private int near = -1;
    private int tooth;
    private Plans.Seen under;
    private boolean inside;
    private boolean moved;
    private float time;

    Dial(Context context, Look look, Hand hand) {
        super(context, look);
        this.hand = hand;
        paint.setTypeface(look.mono());
        paint.setTextAlign(Paint.Align.CENTER);
        setContentDescription("Hours of the day");
    }

    void show(LocalDate day, List<Plans.Seen> on, Draft draft) {
        boolean fresh = draft != null && draft != this.draft;
        if (!day.equals(this.day) || (draft == null) != (this.draft == null)) {
            pop.jump(0.94f);
            pop.to(1);
        }
        this.day = day;
        this.draft = draft;
        arcs.clear();
        long midnight = Plan.moment(day, 0);
        float whole = Plan.moment(day, Plan.DAY) - midnight;
        long now = Shelf.now();
        focus = day.equals(LocalDate.now()) && draft == null ? Plans.focus(on, now) : null;
        for (Plans.Seen seen : on) {
            Plan plan = seen.plan();
            if (plan.minute == null || draft != null && seen.id().equals(draft.id)) {
                continue;
            }
            float first = Math.max(0, (seen.start() - midnight) / whole);
            float last = Math.max(first + 0.007f, Math.min(1, (seen.end() - midnight) / whole));
            int lane = plan.kind.equals(Plan.SHIFTS) ? 3 : 0;
            // Two at the same time share the width.
            for (int i = arcs.size() - 1; lane == 0 && i >= 0; i--) {
                Arc other = arcs.get(i);
                if (other.lane < 3 && other.from < last && other.to > first) {
                    int half = other.lane == 0 ? 1 : other.lane;
                    arcs.set(i, new Arc(other.from, other.to, half, other.tone, other.state, other.seen));
                    lane = 3 - half;
                }
            }
            arcs.add(new Arc(first, last, lane, look.tone(plan), seen.over(now) || draft != null ? OVER : focus == null || focus.seen().equals(seen) ? MAIN : LATER, seen));
        }
        follow(fresh);
        wake();
    }

    /** The drawn one goes to where it is written, by the shorter way. */
    void follow(boolean jump) {
        if (draft == null || draft.plan.minute == null) {
            return;
        }
        int first = draft.plan.minute;
        if (jump) {
            from.jump(first);
            to.jump(first + draft.plan.length);
        } else {
            float turns = Math.round((from.value - first) / Plan.DAY) * Plan.DAY;
            from.to(first + turns);
            to.to(first + turns + draft.plan.length);
        }
        wake();
    }

    @Override
    protected void onSizeChanged(int wide, int tall, int oldWide, int oldTall) {
        field(0, 0, wide, tall);
        radius = new float[across * down];
        turn = new float[radius.length];
        light = new int[radius.length];
        for (int i = 0; i < radius.length; i++) {
            float x = i % across + 0.5f - across / 2f;
            float y = i / across + 0.5f - down / 2f;
            radius[i] = (float) Math.hypot(x, y);
            turn[i] = part((float) (Math.atan2(-x, y) / (2 * Math.PI)) + 1);
            light[i] = look.light(turn[i]);
        }
    }

    boolean held() {
        return near >= 0;
    }

    private float far() {
        return across / 2 - 4f;
    }

    @Override
    boolean step(float seconds) {
        time += seconds;
        grab.to(drag == Drag.NONE ? 0 : 1);
        // The one that is written is alive.
        return from.step(seconds) | to.step(seconds) | grab.step(seconds) | pop.step(seconds) | draft != null;
    }

    private static float apart(float a, float b) {
        return Math.abs(part(a - b + 0.5f) - 0.5f);
    }

    @Override
    void fill() {
        float high = far();
        float low = high - (float) Math.floor(high * 0.24f);
        float full = (float) (2 * Math.PI);
        float now = day.equals(LocalDate.now()) ? LocalTime.now().toSecondOfDay() / 86400f : -1;
        float written = -1;
        float length = 0;
        int tone = 0;
        if (draft != null && draft.plan.minute != null) {
            written = part(from.value / Plan.DAY);
            length = Math.min(1, Math.max(0.012f, (to.value - from.value) / Plan.DAY));
            tone = look.tone(draft.plan);
        }
        // The time until the next one melts away.
        float next = focus != null && !focus.on() ? (focus.seen().start() - Plan.moment(day, 0)) / (float) (Plan.moment(day, Plan.DAY) - Plan.moment(day, 0)) : -1;
        int waits = next < 0 ? 0 : look.tone(focus.seen().plan());
        float touched = near < 0 ? -1 : near / (float) Plan.DAY;
        for (int i = 0; i < cells.length; i++) {
            float r = radius[i];
            if (r > high + 4) {
                cells[i] = 0;
                continue;
            }
            int x = i % across;
            int y = i / across;
            float at = turn[i];
            float arc = full * Math.max(r, 1);
            int cell = 0;
            boolean ring = r >= low && r <= high;
            if (ring) {
                float sun = 0.5f - 0.5f * (float) Math.cos(at * full);
                // What is gone of the day is dark.
                cell = dither(x, y, at >= now ? 0.10f + 0.16f * sun : 0.05f) ? mix(look.surface, light[i], at >= now ? 0.62f : 0.4f) : look.surface;
                if (at >= now && at < next && r > low + 2 && r < high - 2) {
                    cell = dither(x, y, 0.28f) ? waits : look.surface;
                }
            }
            if (Math.abs(r - high) < 0.6f || Math.abs(r - low) < 0.6f) {
                cell = mix(look.surface, light[i], at >= now ? 0.8f : 0.4f);
            }
            // The teeth outside turn while a finger holds it.
            if (r > high + 1.2f && part(at * 96 + grab.value * time * 0.7f) < 0.42f) {
                cell = mix(look.surface, light[i], (at >= now ? 0.55f : 0.3f) + 0.4f * grab.value);
            }
            float hour = at * 24;
            int whole = Math.round(hour);
            boolean quarter = whole % 6 == 0;
            // The face of a clock: a line at every hour, longer where its number is, and a dot at every half.
            if (r < low - 2 && r > low - (quarter ? 7 : whole % 2 == 0 ? 5 : 4) && Math.abs(hour - whole) / 24 * arc < (whole % 3 == 0 ? 0.6f : 0.75f)) {
                cell = quarter ? look.text : whole % 2 == 0 ? look.dull : look.low;
            }
            float between = (float) Math.floor(hour) + 0.5f;
            if (r < low - 2 && r > low - 3.2f && Math.abs(hour - between) / 24 * arc < 0.6f) {
                cell = look.low;
            }
            if (touched >= 0 && ring && apart(at, touched) * arc < 0.6f) {
                cell = look.dull;
            }
            for (Arc each : arcs) {
                float bottom = low + 2;
                float top = high - 2;
                float half = (float) Math.floor((bottom + top) / 2);
                if (each.lane == 3) {
                    bottom = low - 10;
                    top = low - 8;
                } else if (each.lane == 2) {
                    top = half - 1;
                } else if (each.lane == 1) {
                    bottom = half + 1;
                }
                if (r >= bottom && r <= top && at >= each.from && at <= each.to) {
                    cell = switch (each.state) {
                        case MAIN -> each.lane == 3 || at >= now || dither(x, y, 0.3f) ? each.tone : look.surface;
                        case LATER -> dither(x, y, 0.45f) ? each.tone : look.surface;
                        default -> dither(x, y, 0.5f) ? look.low : look.surface;
                    };
                }
            }
            if (written >= 0 && r >= low + 2 && r <= high - 2) {
                float since = part(at - written + 1);
                if (since <= length) {
                    float wave = 0.8f + 0.2f * (float) Math.sin(since * arc * 0.5f - time * 5);
                    cell = dither(x, y, wave) ? tone : look.text;
                    float edge = Math.min(since, length - since) * arc;
                    if (edge < 5) {
                        cell = edge > 1.5f && edge < 3.5f && r > low + 4 && r < high - 4 ? look.surface : look.text;
                    }
                }
            }
            if (now >= 0 && r >= low - 3 && r <= high + 3 && apart(at, now) * arc < 0.75f) {
                cell = look.hot;
            }
            cells[i] = cell;
        }
    }

    @Override
    void paint(Canvas canvas) {
        float cx = getWidth() / 2f;
        float cy = getHeight() / 2f;
        canvas.scale(pop.value, pop.value, cx, cy);
        super.paint(canvas);
        // On a small ring the words are small too.
        float size = Math.min(1, getWidth() / (float) look.dp(270));
        float low = (far() * 0.76f - 18) * dot;
        // Where it is narrow only the quarters have their numbers.
        for (int hour = 0; hour < 24; hour += size < 0.85f ? 6 : 2) {
            boolean quarter = hour % 6 == 0;
            paint.setTextSize(size * look.dp(quarter ? 13 : 10.5f));
            paint.setColor(quarter ? look.text : look.dull);
            double way = hour * Math.PI / 12;
            float half = (paint.ascent() + paint.descent()) / 2;
            canvas.drawText(String.valueOf(hour), cx - (float) Math.sin(way) * low, cy + (float) Math.cos(way) * low - half, paint);
        }
        // What is told in the middle stays between the numbers.
        float room = 2 * low - size * look.dp(30);
        LocalTime clock = LocalTime.now();
        String big;
        String small;
        int tone = look.text;
        if (draft != null) {
            Plan plan = draft.plan;
            tone = look.tone(plan);
            if (plan.minute != null) {
                big = Plan.hour(plan.minute);
                small = plan.length > 0 ? "to " + Plan.hour(plan.minute + plan.length) + ", " + Draft.length(plan.length) : "one moment";
            } else if (plan.day == null) {
                big = "some";
                small = "day";
            } else if (plan.kind.equals(Plan.BIRTHDAY)) {
                big = String.valueOf(plan.day.getDayOfMonth());
                small = Plan.month(plan.day).toLowerCase(java.util.Locale.ROOT);
            } else {
                big = plan.days > 1 ? String.valueOf(plan.days) : "all";
                small = plan.days > 1 ? "days" : "day";
            }
        } else if (near >= 0) {
            big = Plan.hour(near);
            small = under == null ? "draw" : under.plan().title;
        } else if (focus != null) {
            next(canvas, cx, cy, size, room);
            return;
        } else if (day.equals(LocalDate.now())) {
            big = Plan.hour(clock.getHour() * 60 + clock.getMinute());
            small = "free";
        } else {
            big = String.valueOf(day.getDayOfMonth());
            small = Plan.weekday(day.getDayOfWeek()).toLowerCase(java.util.Locale.ROOT);
        }
        paint.setColor(tone);
        large(big, size, room);
        canvas.drawText(big, cx, cy + size * look.dp(8), paint);
        paint.setColor(look.dull);
        paint.setTextSize(size * look.dp(12.5f));
        canvas.drawText(fit(small, room), cx, cy + size * look.dp(27), paint);
    }

    private void large(String words, float size, float room) {
        paint.setTextSize(size * look.dp(34));
        paint.setTextSize(paint.getTextSize() * Math.min(1, room / paint.measureText(words)));
    }

    /** Words that are a little too long become smaller, and only longer ones are cut. */
    private String fit(String words, float room) {
        // The letters are whole pixels wide, so it is tried and not counted.
        float least = paint.getTextSize() * 0.8f;
        while (paint.measureText(words) > room && paint.getTextSize() - 1 >= least) {
            paint.setTextSize(paint.getTextSize() - 1);
        }
        int fits = paint.breakText(words, true, room, null);
        return fits < words.length() ? words.substring(0, Math.max(0, fits - 1)) + "…" : words;
    }

    /** How long it still is until the next one, or until the end of this one. Its name is the first line under the ring, where there is room for it. */
    private void next(Canvas canvas, float cx, float cy, float size, float room) {
        Plan plan = focus.seen().plan();
        String left = focus.left(Shelf.now());
        String big = focus.on() ? left : "in " + left;
        large(big, size, room);
        paint.setColor(look.tone(plan));
        canvas.drawText(big, cx, cy + size * look.dp(6), paint);
        paint.setTextSize(size * look.dp(13));
        paint.setColor(look.dull);
        canvas.drawText(fit(focus.on() ? "left, to " + Plan.hour(plan.minute + plan.length) : "at " + Plan.hour(plan.minute), room), cx, cy + size * look.dp(28), paint);
    }

    Plans.Focus focus() {
        return focus;
    }

    // The finger.

    private float minute(MotionEvent event) {
        double way = Math.atan2(getWidth() / 2f - event.getX(), event.getY() - getHeight() / 2f) / (2 * Math.PI);
        return part((float) way + 1) * Plan.DAY;
    }

    @Override
    @SuppressWarnings("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        float at = minute(event);
        int snap = Draft.snapped(at);
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN -> {
                float r = (float) Math.hypot(event.getX() - getWidth() / 2f, event.getY() - getHeight() / 2f) / dot;
                float low = far() * 0.76f;
                inside = r < low - 8;
                moved = false;
                if (inside) {
                    return true;
                }
                if (r > far() + 9 || draft != null && draft.plan.kind.equals(Plan.BIRTHDAY)) {
                    return false;
                }
                claim(true);
                thud();
                began = snap;
                near = snap;
                take(at);
                wake();
            }
            case MotionEvent.ACTION_MOVE -> {
                if (inside || near < 0) {
                    return true;
                }
                // Its small teeth are five minutes apart, and an hour falls into its place.
                int passed = (int) at / 5;
                if (passed != tooth) {
                    tooth = passed;
                    grain();
                }
                if (snap == near) {
                    return true;
                }
                near = snap;
                moved = true;
                if (snap % 60 == 0) {
                    notch();
                }
                if (draft == null) {
                    hand.began(began);
                    drag = Drag.DRAW;
                }
                draw(at);
            }
            case MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                boolean up = event.getActionMasked() == MotionEvent.ACTION_UP;
                if (inside) {
                    inside = false;
                    float slop = look.dp(12);
                    if (up && event.getEventTime() - event.getDownTime() < 400 && Math.hypot(event.getX() - getWidth() / 2f, event.getY() - getHeight() / 2f) < far() * dot + slop) {
                        performClick();
                    }
                    return true;
                }
                claim(false);
                Plans.Seen seen = under;
                near = -1;
                under = null;
                drag = Drag.NONE;
                if (up && !moved && draft == null) {
                    if (seen != null) {
                        hand.picked(seen);
                    } else {
                        hand.began(began);
                    }
                }
                hand.released();
                wake();
            }
            default -> { }
        }
        return true;
    }

    @Override
    public boolean performClick() {
        super.performClick();
        thud();
        hand.middle();
        return true;
    }

    private void take(float at) {
        under = null;
        if (draft == null) {
            for (Arc arc : arcs) {
                // A finger is wider than a short one.
                float room = Math.max(0, 0.03f - (arc.to - arc.from)) / 2;
                float here = at / Plan.DAY;
                if (arc.lane < 3 && here >= arc.from - room && here <= arc.to + room) {
                    under = arc.seen;
                }
            }
            return;
        }
        Integer first = draft.plan.minute;
        if (first == null) {
            drag = Drag.DRAW;
        } else if (draft.plan.kind.equals(Plan.TODO)) {
            past = 0;
            drag = Drag.WHOLE;
        } else {
            float reach = look.dp(20) / (far() * dot) / (float) (2 * Math.PI) * Plan.DAY;
            float end = away(at, first + draft.plan.length);
            float begin = away(at, first);
            int since = Math.floorMod(Math.round(at) - first, Plan.DAY);
            // The whole of a short one is taken in its middle.
            if (end < reach && end <= begin) {
                drag = Drag.TO;
            } else if (begin < reach) {
                drag = Drag.FROM;
            } else {
                past = since <= draft.plan.length ? since : 0;
                drag = Drag.WHOLE;
            }
            if (drag != Drag.WHOLE || since <= draft.plan.length) {
                return;
            }
        }
        draw(at);
    }

    private static float away(float at, int minute) {
        return apart(at / Plan.DAY, minute / (float) Plan.DAY) * Plan.DAY;
    }

    private void draw(float at) {
        if (draft == null) {
            return;
        }
        switch (drag) {
            case DRAW -> draft.draw(began, Draft.snapped(at));
            case FROM -> draft.from(Draft.snapped(at));
            case TO -> draft.to(Draft.snapped(at));
            case WHOLE -> draft.move(Draft.snapped(at - past));
            default -> { }
        }
        follow(false);
        hand.changed();
    }
}
