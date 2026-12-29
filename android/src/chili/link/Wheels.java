package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.MotionEvent;
import android.view.VelocityTracker;

/** Three wheels with days, hours and minutes, as a timer has them. A thrown one rolls on, and every number is felt. */
final class Wheels extends Live {
    private static final int[] COUNT = {61, 24, 60};
    private static final int[] WORTH = {Plan.DAY, 60, 1};
    private static final String[] UNITS = {"d", "h", "min"};
    /** The furthest that a throw goes. */
    private static final int FAR = 30;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Spring[] turns = new Spring[COUNT.length];
    private final int[] teeth = new int[COUNT.length];
    private final Runnable changed;
    private VelocityTracker speed;
    /** The wheel under the finger, or none. */
    private int held = -1;
    private boolean moved;
    private float downY;
    private float stood;

    Wheels(Context context, Look look, Runnable changed) {
        super(context, look);
        this.changed = changed;
        for (int i = 0; i < turns.length; i++) {
            turns[i] = new Spring(0, 120, 21, 0.004f);
        }
        set(15);
    }

    void set(int minutes) {
        int rest = minutes;
        for (int i = 0; i < turns.length; i++) {
            teeth[i] = rest / WORTH[i];
            rest %= WORTH[i];
            turns[i].jump(teeth[i]);
        }
        wake();
    }

    /** The number at a place of a wheel. The days have an end, the others go round. */
    private static int number(int wheel, int at) {
        return wheel == 0 ? at : Math.floorMod(at, COUNT[wheel]);
    }

    private static float within(int wheel, float at) {
        return wheel == 0 ? Math.max(0, Math.min(COUNT[0] - 1, at)) : at;
    }

    int minutes() {
        int all = 0;
        for (int i = 0; i < turns.length; i++) {
            all += number(i, teeth[i]) * WORTH[i];
        }
        return all;
    }

    private float pitch() {
        return look.dp(46);
    }

    @Override
    boolean step(float time) {
        boolean moves = false;
        for (int i = 0; i < turns.length; i++) {
            moves |= turns[i].step(time);
            int now = Math.round(within(i, turns[i].value));
            if (now != teeth[i]) {
                teeth[i] = now;
                grain();
                post(changed);
            }
        }
        return moves;
    }

    @Override
    void paint(Canvas canvas) {
        float middle = getHeight() / 2f;
        float half = pitch() / 2;
        float round = look.dp(12);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(look.plate);
        canvas.drawRoundRect(0, middle - half, getWidth(), middle + half, round, round, paint);
        paint.setTypeface(look.mono());
        float wide = getWidth() / (float) turns.length;
        for (int i = 0; i < turns.length; i++) {
            float x = wide * i + wide * 0.42f;
            int near = Math.round(turns[i].value);
            for (int at = near - 2; at <= near + 2; at++) {
                if (i == 0 && (at < 0 || at >= COUNT[0])) {
                    continue;
                }
                float off = at - turns[i].value;
                float far = Math.min(1, Math.abs(off) / 2.2f);
                paint.setTextAlign(Paint.Align.CENTER);
                paint.setTextSize(look.dp(between(27, 17, Math.min(1, Math.abs(off)))));
                paint.setColor(mix(look.text, look.surface, far * 0.9f));
                // They lie on a wheel, so those at its edge are closer together.
                float y = middle + (float) Math.sin(off * 0.62f) * pitch() / 0.62f;
                canvas.drawText(String.valueOf(number(i, at)), x, y - (paint.ascent() + paint.descent()) / 2, paint);
            }
            paint.setTextAlign(Paint.Align.LEFT);
            paint.setTextSize(look.dp(14));
            paint.setColor(look.dull);
            canvas.drawText(UNITS[i], x + look.dp(23), middle - (paint.ascent() + paint.descent()) / 2, paint);
        }
    }

    @Override
    @SuppressWarnings("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN -> {
                claim(true);
                held = Math.max(0, Math.min(turns.length - 1, (int) (event.getX() * turns.length / getWidth())));
                moved = false;
                downY = event.getY();
                stood = turns[held].value;
                turns[held].jump(stood);
                speed = VelocityTracker.obtain();
            }
            case MotionEvent.ACTION_MOVE -> {
                if (held >= 0) {
                    float way = downY - event.getY();
                    moved |= Math.abs(way) > look.dp(6);
                    if (moved) {
                        turns[held].jump(within(held, stood + way / pitch()));
                    }
                }
            }
            case MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                claim(false);
                if (held >= 0 && speed != null) {
                    float to = turns[held].value;
                    if (moved) {
                        speed.addMovement(event);
                        speed.computeCurrentVelocity(1000);
                        to += Math.max(-FAR, Math.min(FAR, -speed.getYVelocity() / pitch() * 0.28f));
                    } else if (event.getActionMasked() == MotionEvent.ACTION_UP) {
                        // A touch takes the number that is there.
                        to = Math.round(to) + Math.round((event.getY() - getHeight() / 2f) / pitch());
                    }
                    turns[held].to(Math.round(within(held, to)));
                }
                held = -1;
                if (speed != null) {
                    speed.recycle();
                    speed = null;
                }
            }
            default -> { }
        }
        if (speed != null) {
            speed.addMovement(event);
        }
        wake();
        return true;
    }
}
