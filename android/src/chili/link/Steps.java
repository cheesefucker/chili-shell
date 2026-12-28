package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;

/** How many questions there are, and which one is asked now. */
final class Steps extends Live {
    private static final int COUNT = 3;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Spring at = new Spring(0, 320, 24, 0.002f);

    Steps(Context context, Look look) {
        super(context, look);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }

    void show(int now) {
        at.to(now);
        wake();
    }

    @Override
    boolean step(float time) {
        return at.step(time);
    }

    @Override
    void paint(Canvas canvas) {
        float step = look.dp(18);
        for (int i = 0; i < COUNT; i++) {
            float near = Math.max(0, 1 - Math.abs(at.value - i));
            paint.setColor(mix(look.low, look.accent, Math.min(1, Math.max(0, at.value - i + 1))));
            canvas.drawCircle(getWidth() / 2f + (i - (COUNT - 1) / 2f) * step, getHeight() / 2f, look.dp(3 + 1.6f * near), paint);
        }
    }
}
