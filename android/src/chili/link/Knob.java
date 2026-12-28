package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.Bundle;
import android.view.MotionEvent;
import android.view.accessibility.AccessibilityNodeInfo;

import java.util.function.IntConsumer;

/** A knob with some positions: it is turned around, or pulled up and down, and a touch is the next one. */
final class Knob extends Dots {
    private static final float ROUND = 0.75f;

    private final IntConsumer turned;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Spring turn = new Spring(0, 520, 24, 0.001f);
    private final Spring grab = new Spring(0, 260, 20, 0.002f);
    private String icon = "";
    private String told = "";
    private int at;
    private int count = 2;
    private int tone;
    private boolean fresh = true;
    private boolean held;
    private boolean moved;
    private boolean round;
    private int stood;
    private float way;
    private int tooth;
    private float lastX;
    private float lastY;

    Knob(Context context, Look look, IntConsumer turned) {
        super(context, look);
        this.turned = turned;
        paint.setTextAlign(Paint.Align.CENTER);
        setFocusable(true);
    }

    /** The next time it stands somewhere at once. */
    void anew() {
        fresh = true;
    }

    void show(int at, int count, int tone, String icon, String told) {
        this.at = at;
        this.count = count;
        this.tone = tone;
        this.icon = icon;
        this.told = told;
        float part = at / (float) Math.max(1, count - 1);
        if (fresh) {
            turn.jump(part);
            fresh = false;
        } else {
            turn.to(part);
        }
        setContentDescription(icon.replace('_', ' ') + " " + told);
        wake();
    }

    private float size() {
        return Math.min(getWidth(), getHeight() - look.dp(24));
    }

    @Override
    protected void onMeasure(int width, int height) {
        int wide = MeasureSpec.getSize(width);
        setMeasuredDimension(wide, Math.min(wide, look.dp(100)) + look.dp(24));
    }

    @Override
    protected void onSizeChanged(int wide, int tall, int oldWide, int oldTall) {
        field((wide - size()) / 2, 0, size(), size());
    }

    @Override
    boolean step(float time) {
        grab.to(held ? 1 : 0);
        return turn.step(time) | grab.step(time);
    }

    @Override
    void fill() {
        float far = across / 2 - 1f;
        float body = far - 6 + grab.value;
        float now = (turn.value - 0.5f) * ROUND;
        int last = Math.max(Math.min(count, 25) - 1, 1);
        float full = (float) (2 * Math.PI);
        double way = now * full;
        float toX = (float) Math.sin(way);
        float toY = (float) -Math.cos(way);
        for (int i = 0; i < cells.length; i++) {
            int x = i % across;
            int y = i / across;
            float dx = x + 0.5f - across / 2f;
            float dy = y + 0.5f - down / 2f;
            float r = (float) Math.hypot(dx, dy);
            cells[i] = 0;
            if (r > far) {
                continue;
            }
            float a = (float) Math.atan2(dx, -dy) / full;
            if (r > far - 3) {
                float part = a / ROUND + 0.5f;
                int mark = Math.round(part * last);
                if (mark >= 0 && mark <= last && Math.abs(part - mark / (float) last) * ROUND * full * r < 1.1f) {
                    cells[i] = mark / (float) last <= turn.value + 0.001f ? tone : look.low;
                }
            }
            float teeth = part((a - now) * 24 + 48) >= 0.5f ? 0.8f : 0;
            if (r <= body - teeth) {
                float light = 0.42f - 0.3f * (dx * 0.503f + dy * 0.864f) / body;
                light += r >= body * 0.72f ? 0.16f : 0;
                light -= Math.abs(r - body * 0.72f) < 0.7f ? 0.1f : 0;
                cells[i] = dither(x, y, light + 0.15f * grab.value) ? look.dull : look.low;
                if (r > body - teeth - 1) {
                    cells[i] = mix(look.dull, look.text, grab.value);
                }
                float along = dx * toX + dy * toY;
                float off = Math.abs(dy * toX - dx * toY);
                if (off < 1.3f && along > body * 0.35f && along < body - 1.5f) {
                    cells[i] = look.hot;
                }
            }
        }
    }

    @Override
    void paint(Canvas canvas) {
        super.paint(canvas);
        float y = size() + look.dp(17);
        paint.setTypeface(look.mono());
        paint.setTextSize(look.dp(13));
        float wide = paint.measureText(told);
        float middle = getWidth() / 2f + look.dp(11);
        paint.setColor(look.text);
        canvas.drawText(told, middle, y, paint);
        paint.setTypeface(look.icons());
        paint.setTextSize(look.dp(16));
        paint.setColor(look.dull);
        canvas.drawText(icon, middle - wide / 2 - look.dp(13), y + look.dp(2.5f), paint);
    }

    private void go(int to) {
        int now = Math.max(0, Math.min(count - 1, to));
        if (now != at) {
            at = now;
            // With many positions these are the small teeth.
            if (count > 24) {
                grain();
            } else {
                notch();
            }
            turned.accept(now);
        }
    }

    @Override
    @SuppressWarnings("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        float x = event.getX() - getWidth() / 2f;
        float y = event.getY() - size() / 2;
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN -> {
                claim(true);
                thud();
                held = true;
                moved = false;
                stood = at;
                way = 0;
                tooth = 0;
                // On its edge the finger goes around with it, and from its middle up is more.
                round = Math.hypot(x, y) > size() * 0.24f;
            }
            case MotionEvent.ACTION_MOVE -> {
                if (round) {
                    double by = Math.atan2(y, x) - Math.atan2(lastY, lastX);
                    by -= Math.round(by / (2 * Math.PI)) * 2 * Math.PI;
                    way += (float) by;
                    moved |= Math.abs(way) > 0.12f;
                    float step = Math.max(0.16f, ROUND * 2 * (float) Math.PI / Math.max(1, count - 1));
                    go(stood + Math.round(way / Math.min(step, 0.7f)));
                } else {
                    way += x - lastX - (y - lastY);
                    moved |= Math.abs(way) > look.dp(6);
                    go(stood + Math.round(way / look.dp(count > 24 ? 7 : 18)));
                }
                int passed = (int) Math.floor(round ? way / 0.09f : way / look.dp(4));
                if (passed != tooth) {
                    tooth = passed;
                    grain();
                }
            }
            case MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                claim(false);
                held = false;
                if (!moved && event.getActionMasked() == MotionEvent.ACTION_UP) {
                    performClick();
                }
            }
            default -> { }
        }
        lastX = x;
        lastY = y;
        wake();
        return true;
    }

    @Override
    public boolean performClick() {
        super.performClick();
        go((at + 1) % count);
        return true;
    }

    @Override
    public void onInitializeAccessibilityNodeInfo(AccessibilityNodeInfo info) {
        super.onInitializeAccessibilityNodeInfo(info);
        info.setClassName("android.widget.SeekBar");
        info.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_FORWARD);
        info.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_BACKWARD);
    }

    @Override
    public boolean performAccessibilityAction(int action, Bundle arguments) {
        if (action == AccessibilityNodeInfo.ACTION_SCROLL_FORWARD || action == AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD) {
            go(at + (action == AccessibilityNodeInfo.ACTION_SCROLL_FORWARD ? 1 : -1));
            return true;
        }
        return super.performAccessibilityAction(action, arguments);
    }
}
