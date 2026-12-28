package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.MotionEvent;

import java.util.function.IntConsumer;

/** The pages below: a block slides between them, and can be pulled there. */
final class Tabs extends Live {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Spring place = new Spring(0, 420, 27, 0.002f);
    private final Spring press = new Spring(0, 700, 26, 0.005f);
    private final String[] icons;
    private final IntConsumer turned;
    private final int[] tones;
    private int at;
    private boolean held;
    private boolean moved;
    private float downX;

    Tabs(Context context, Look look, IntConsumer turned, String... icons) {
        super(context, look);
        this.icons = icons;
        tones = new int[] {look.sky, look.sun, look.mint};
        this.turned = turned;
        paint.setTextAlign(Paint.Align.CENTER);
        setContentDescription("Pages");
    }

    void show(int at, boolean jump) {
        this.at = at;
        if (jump) {
            place.jump(at);
        } else {
            place.to(at);
        }
        wake();
    }

    @Override
    protected void onMeasure(int width, int height) {
        setMeasuredDimension(MeasureSpec.getSize(width), look.dp(54));
    }

    @Override
    boolean step(float time) {
        press.to(held ? 1 : 0);
        return place.step(time) | press.step(time);
    }

    @Override
    void paint(Canvas canvas) {
        float line = look.dp(1);
        float round = look.dp(14);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(look.plate);
        canvas.drawRoundRect(line, line, getWidth() - line, getHeight() - line, round, round, paint);
        float wide = getWidth() / (float) icons.length;
        // It gets longer while it goes.
        float lag = Math.min(0.5f, Math.abs(place.target() - place.value)) * wide * 0.5f;
        float in = look.dp(5) + press.value * look.dp(1.5f);
        float x = place.value * wide;
        // Every page has its colour.
        int from = Math.max(0, Math.min(tones.length - 2, (int) place.value));
        paint.setColor(mix(tones[from], tones[from + 1], Math.max(0, Math.min(1, place.value - from))));
        canvas.drawRoundRect(Math.max(in, x + in - lag / 2), in, Math.min(getWidth() - in, x + wide - in + lag / 2), getHeight() - in, look.dp(10), look.dp(10), paint);
        paint.setTypeface(look.icons());
        paint.setTextSize(look.dp(25));
        float base = getHeight() / 2f - (paint.ascent() + paint.descent()) / 2;
        for (int i = 0; i < icons.length; i++) {
            float near = Math.max(0, 1 - Math.abs(place.value - i) * 1.6f);
            paint.setColor(mix(mix(look.dull, tones[i], 0.55f), look.surface, near));
            canvas.drawText(icons[i], (i + 0.5f) * wide, base, paint);
        }
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(line);
        paint.setColor(look.edge);
        canvas.drawRoundRect(line, line, getWidth() - line, getHeight() - line, round, round, paint);
    }

    private void go(int to) {
        int now = Math.max(0, Math.min(icons.length - 1, to));
        if (now != at) {
            at = now;
            tick();
            turned.accept(now);
        }
    }

    @Override
    @SuppressWarnings("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        float wide = getWidth() / (float) icons.length;
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN -> {
                held = true;
                moved = false;
                downX = event.getX();
                thud();
            }
            case MotionEvent.ACTION_MOVE -> {
                moved |= Math.abs(event.getX() - downX) > look.dp(10);
                if (moved) {
                    float to = Math.max(0, Math.min(icons.length - 1, event.getX() / wide - 0.5f));
                    go(Math.round(to));
                    place.to(to);
                }
            }
            case MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                held = false;
                if (!moved && event.getActionMasked() == MotionEvent.ACTION_UP) {
                    go((int) (event.getX() / wide));
                }
                place.to(at);
            }
            default -> { }
        }
        wake();
        return true;
    }

    @Override
    public boolean onKeyDown(int code, android.view.KeyEvent event) {
        if (code == android.view.KeyEvent.KEYCODE_DPAD_LEFT || code == android.view.KeyEvent.KEYCODE_DPAD_RIGHT) {
            go(at + (code == android.view.KeyEvent.KEYCODE_DPAD_RIGHT ? 1 : -1));
            place.to(at);
            wake();
            return true;
        }
        return super.onKeyDown(code, event);
    }
}
