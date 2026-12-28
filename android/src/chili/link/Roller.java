package chili.link;

import android.content.Context;
import android.view.MotionEvent;
import android.view.VelocityTracker;

import java.util.function.IntConsumer;

/** A ribbed roller that turns months; thrown, it goes on for one or two of them. */
final class Roller extends Dots {
    /** So many small teeth are felt on the way of a month. */
    private static final int TEETH = 18;
    private static final int FAR = 2;

    private final IntConsumer turned;
    private final Spring turn = new Spring(0, 160, 22, 0.002f);
    private final Spring grab = new Spring(0, 260, 20, 0.002f);
    private VelocityTracker speed;
    private boolean held;
    private boolean moved;
    /** The hand has let it go, and it still rolls. */
    private boolean rolls;
    private int tooth;
    private float downX;
    private float stood;
    private int at;

    Roller(Context context, Look look, IntConsumer turned) {
        super(context, look);
        this.turned = turned;
        setContentDescription("Months");
    }

    /** Somebody else has turned the page. */
    void go(int by) {
        at += by;
        rolls = false;
        turn.to(at);
        wake();
    }

    @Override
    protected void onSizeChanged(int wide, int tall, int oldWide, int oldTall) {
        field(0, 0, wide, tall);
    }

    @Override
    boolean step(float time) {
        grab.to(held ? 1 : 0);
        boolean moves = turn.step(time) | grab.step(time);
        // What is thrown clicks on its way.
        int now = Math.round(turn.value);
        if (now != at && (held || moves)) {
            boolean far = held || Math.abs(turn.target() - at) >= 0.5f;
            if (far) {
                int by = now - at;
                at = now;
                notch();
                post(() -> turned.accept(by));
            }
        }
        int passed = (int) Math.floor(turn.value * TEETH);
        if (passed != tooth && (held || rolls)) {
            grain();
        }
        tooth = passed;
        rolls &= moves;
        return moves;
    }

    @Override
    void fill() {
        for (int x = 0; x < across; x++) {
            float side = (x + 0.5f) / across * 2 - 1;
            float bent = (float) Math.sqrt(Math.max(0, 1 - side * side * 0.97f));
            float rib = (float) Math.asin(side * 0.985f) * 9 + turn.value * 9;
            boolean high = part(rib) < 0.45f;
            boolean mark = high && Math.floorMod((int) Math.floor(rib), 9) == 4;
            float light = bent * (high ? 0.95f : 0.35f) * (0.72f + 0.28f * grab.value);
            for (int y = 0; y < down; y++) {
                int cell = dither(x, y, light) ? high ? look.dull : look.low : look.surface;
                if (mark && y > down / 4 && y < down - 1 - down / 4) {
                    cell = look.hot;
                }
                if (y == 0 || y == down - 1) {
                    cell = mix(look.surface, look.dull, bent);
                }
                cells[y * across + x] = cell;
            }
        }
    }

    @Override
    @SuppressWarnings("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        // The ribs in the middle go exactly as far as the finger.
        float pitch = getWidth() * 0.46f;
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN -> {
                claim(true);
                thud();
                held = true;
                rolls = false;
                moved = false;
                downX = event.getX();
                stood = turn.value;
                turn.jump(stood);
                speed = VelocityTracker.obtain();
            }
            case MotionEvent.ACTION_MOVE -> {
                float way = downX - event.getX();
                moved |= Math.abs(way) > look.dp(6);
                turn.jump(stood + way / pitch);
            }
            case MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                claim(false);
                held = false;
                rolls = true;
                if (!moved && event.getActionMasked() == MotionEvent.ACTION_UP) {
                    float part = event.getX() / getWidth();
                    turn.to(Math.round(stood) + (part < 0.4f ? -1 : part > 0.6f ? 1 : 0));
                } else {
                    speed.addMovement(event);
                    speed.computeCurrentVelocity(1000);
                    float throwing = Math.max(-FAR, Math.min(FAR, -speed.getXVelocity() / pitch * 0.2f));
                    turn.to(Math.round(turn.value + throwing));
                }
                speed.recycle();
                speed = null;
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
