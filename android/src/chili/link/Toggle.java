package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;

/** A switch with a block that gets longer on its way and snaps between the ends. As a box it is a thing to do. */
final class Toggle extends Live {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Spring knob = new Spring(0, 620, 27, 0.002f);
    private final boolean box;
    private int tone;
    private boolean started;

    Toggle(Context context, Look look, boolean box) {
        super(context, look);
        this.box = box;
        tone = look.accent;
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        paint.setTextAlign(Paint.Align.CENTER);
    }

    Toggle tone(int tone) {
        this.tone = tone;
        return this;
    }

    Toggle show(boolean on) {
        if (started) {
            knob.to(on ? 1 : 0);
        } else {
            knob.jump(on ? 1 : 0);
            started = true;
        }
        wake();
        return this;
    }

    @Override
    protected void onMeasure(int width, int height) {
        setMeasuredDimension(look.dp(box ? 26 : 50), look.dp(26));
    }

    @Override
    boolean step(float time) {
        return knob.step(time);
    }

    @Override
    void paint(Canvas canvas) {
        float line = look.dp(1.5f);
        float wide = getWidth() - line;
        float tall = getHeight() - line;
        float on = Math.max(0, Math.min(1, knob.value));
        if (box) {
            float in = look.dp(2);
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(line);
            paint.setColor(mix(tone, look.edge, on));
            canvas.drawRoundRect(line + in, line + in, wide - in, tall - in, look.dp(6), look.dp(6), paint);
            paint.setStyle(Paint.Style.FILL);
            float half = getWidth() / 2f;
            float size = (half - look.dp(3)) * knob.value;
            if (size > 0) {
                paint.setColor(look.dull);
                canvas.drawRoundRect(half - size, half - size, half + size, half + size, look.dp(5), look.dp(5), paint);
                paint.setTypeface(look.icons());
                paint.setTextSize(look.dp(18) * on + 0.1f);
                paint.setColor(look.surface);
                canvas.drawText("check", half, half - (paint.ascent() + paint.descent()) / 2, paint);
            }
            return;
        }
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(mix(look.surface, tone, on));
        canvas.drawRoundRect(line, line, wide, tall, tall / 2, tall / 2, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(line);
        paint.setColor(mix(look.dull, tone, on));
        canvas.drawRoundRect(line, line, wide, tall, tall / 2, tall / 2, paint);
        paint.setStyle(Paint.Style.FILL);
        float size = tall - look.dp(9);
        float stretch = size * (1 + 0.7f * (1 - Math.abs(on * 2 - 1)));
        float room = getWidth() - 2 * look.dp(5) - stretch;
        float x = look.dp(5) + room * knob.value;
        paint.setColor(mix(look.dull, look.surface, on));
        canvas.drawRoundRect(x, (getHeight() - size) / 2, x + stretch, (getHeight() + size) / 2, size / 2, size / 2, paint);
    }
}
