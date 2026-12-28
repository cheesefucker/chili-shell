package chili.link;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;

/** A picture of whole dots with two or three colours, as the shaders of the shell make them. */
abstract class Dots extends Live {
    private static final float[] BAYER = new float[16];

    static {
        for (int i = 0; i < 16; i++) {
            BAYER[i] = coarse((i & 3) / 2, (i >> 2) / 2) * 0.25f + coarse(i & 3, i >> 2);
        }
    }

    protected final int dot;
    protected int across;
    protected int down;
    protected int[] cells = new int[0];
    private final RectF place = new RectF();
    private final Paint plain = new Paint();
    private Bitmap map;

    Dots(Context context, Look look) {
        super(context, look);
        dot = Math.max(2, Math.round(look.dp(10) / 5.8f));
    }

    private static float coarse(int x, int y) {
        float all = x / 2f + y * y * 0.75f;
        return all - (float) Math.floor(all);
    }

    /** Covers that share of the dots. */
    static boolean dither(int x, int y, float level) {
        return BAYER[(y & 3) << 2 | x & 3] + 0.03f < level;
    }

    static float part(float value) {
        return value - (float) Math.floor(value);
    }

    /** The picture is so large, and in the middle of the width. */
    protected void field(float left, float top, float wide, float tall) {
        int x = Math.max(1, (int) (wide / dot));
        int y = Math.max(1, (int) (tall / dot));
        if (x != across || y != down || map == null) {
            across = x;
            down = y;
            cells = new int[x * y];
            map = Bitmap.createBitmap(x, y, Bitmap.Config.ARGB_8888);
        }
        float in = (wide - x * dot) / 2;
        place.set(Math.round(left + in), Math.round(top), Math.round(left + in) + x * dot, Math.round(top) + y * dot);
    }

    abstract void fill();

    @Override
    void paint(Canvas canvas) {
        plain.setFilterBitmap(false);
        if (map == null) {
            return;
        }
        fill();
        map.setPixels(cells, 0, across, 0, 0, across, down);
        canvas.drawBitmap(map, null, place, plain);
    }
}
