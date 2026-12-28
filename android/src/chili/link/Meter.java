package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;

/** A round gauge of dots with its number inside. */
final class Meter extends Dots {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Spring level = new Spring(0, 90, 16, 0.001f);
    private String name = "";
    private String told = "";
    private boolean bad;
    private int tone;

    Meter(Context context, Look look) {
        super(context, look);
        paint.setTypeface(look.mono());
        paint.setTextAlign(Paint.Align.CENTER);
    }

    void show(String name, int percent, String more, boolean bad, int tone) {
        this.tone = tone;
        this.name = name;
        this.bad = bad;
        told = percent + more;
        level.to(Math.max(0, Math.min(100, percent)) / 100f);
        setContentDescription(name + " " + percent + "%");
        wake();
    }

    @Override
    protected void onMeasure(int width, int height) {
        int wide = MeasureSpec.getSize(width);
        setMeasuredDimension(wide, Math.min(wide, look.dp(76)) + look.dp(14));
    }

    @Override
    protected void onSizeChanged(int wide, int tall, int oldWide, int oldTall) {
        float size = tall - look.dp(14);
        field((wide - size) / 2, 0, size, size);
    }

    @Override
    boolean step(float time) {
        return level.step(time);
    }

    @Override
    void fill() {
        float far = across / 2f - 1;
        int tone = bad ? look.error : this.tone;
        for (int i = 0; i < cells.length; i++) {
            float x = i % across + 0.5f - across / 2f;
            float y = i / across + 0.5f - down / 2f;
            float r = (float) Math.hypot(x, y);
            cells[i] = 0;
            if (r > far || r < far - 5) {
                continue;
            }
            float part = (float) (Math.atan2(x, -y) / (2 * Math.PI)) / 0.75f + 0.5f;
            if (part < 0 || part > 1) {
                continue;
            }
            boolean on = part <= level.value;
            boolean gap = part(part * 24) > 0.72f;
            cells[i] = gap ? 0 : on ? dither(i % across, i / across, 0.6f + 0.5f * part) ? tone : mix(look.surface, tone, 0.5f) : dither(i % across, i / across, 0.5f) ? look.low : look.surface;
        }
    }

    @Override
    void paint(Canvas canvas) {
        super.paint(canvas);
        float size = getHeight() - look.dp(14);
        paint.setTextSize(look.dp(17));
        paint.setColor(bad ? look.error : look.text);
        canvas.drawText(told, getWidth() / 2f, size / 2 + look.dp(6), paint);
        paint.setTextSize(look.dp(11));
        paint.setColor(look.dull);
        canvas.drawText(name, getWidth() / 2f, getHeight() - look.dp(6), paint);
    }
}
