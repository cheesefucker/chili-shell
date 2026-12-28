package chili.link;

import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Shader;
import android.graphics.drawable.Drawable;

import java.util.Random;

/** The ground of the shell: dots in clouds on a plate with a thin line, or a sparse net of them behind everything. */
final class Plate extends Drawable {
    private static final int SIZE = 128;
    private static Bitmap clouds;
    private static int made;

    private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint line = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Look look;
    private final boolean plate;

    Plate(Look look, boolean plate) {
        this.look = look;
        this.plate = plate;
        if (clouds == null || made != look.plate) {
            made = look.plate;
            clouds = clouds(look);
        }
        BitmapShader shader = new BitmapShader(clouds, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT);
        Matrix larger = new Matrix();
        float dot = Math.max(2, look.dp(10) / 6);
        larger.setScale(dot, dot);
        shader.setLocalMatrix(larger);
        fill.setShader(shader);
        fill.setFilterBitmap(false);
        line.setStyle(Paint.Style.STROKE);
        line.setStrokeWidth(Math.max(1, look.dp(1)));
        line.setColor(Live.mix(look.edge, look.dull, 0.45f));
    }

    /** They come together at the ends, so that one picture is enough for all. */
    private static Bitmap clouds(Look look) {
        Random random = new Random(7);
        float[][] nets = new float[2][];
        int[] steps = {8, 16};
        for (int i = 0; i < 2; i++) {
            nets[i] = new float[steps[i] * steps[i]];
            for (int j = 0; j < nets[i].length; j++) {
                nets[i][j] = random.nextFloat();
            }
        }
        int[] cells = new int[SIZE * SIZE];
        int spot = Live.mix(look.plate, look.edge, 0.55f);
        for (int y = 0; y < SIZE; y++) {
            for (int x = 0; x < SIZE; x++) {
                float level = 0.65f * noise(nets[0], steps[0], x, y) + 0.35f * noise(nets[1], steps[1], x, y);
                cells[y * SIZE + x] = Dots.dither(x, y, (level - 0.46f) * 1.7f) ? spot : look.plate;
            }
        }
        return Bitmap.createBitmap(cells, SIZE, SIZE, Bitmap.Config.ARGB_8888);
    }

    private static float noise(float[] net, int step, int x, int y) {
        float u = x * step / (float) SIZE;
        float v = y * step / (float) SIZE;
        int i = (int) u;
        int j = (int) v;
        float a = u - i;
        float b = v - j;
        a *= a * (3 - 2 * a);
        b *= b * (3 - 2 * b);
        float top = Live.between(net[j * step + i], net[j * step + (i + 1) % step], a);
        float low = Live.between(net[(j + 1) % step * step + i], net[(j + 1) % step * step + (i + 1) % step], a);
        return Live.between(top, low, b);
    }

    @Override
    public void draw(Canvas canvas) {
        if (!plate) {
            canvas.drawColor(look.surface);
            line.setStyle(Paint.Style.FILL);
            line.setColor(Live.mix(look.surface, look.edge, 0.75f));
            float step = look.dp(22);
            for (float y = getBounds().top + step / 2; y < getBounds().bottom; y += step) {
                for (float x = getBounds().left + step / 2; x < getBounds().right; x += step) {
                    canvas.drawRect(x, y, x + look.dp(1.4f), y + look.dp(1.4f), line);
                }
            }
            return;
        }
        float in = line.getStrokeWidth() / 2;
        float round = look.dp(14);
        canvas.drawRoundRect(getBounds().left + in, getBounds().top + in, getBounds().right - in, getBounds().bottom - in, round, round, fill);
        canvas.drawRoundRect(getBounds().left + in, getBounds().top + in, getBounds().right - in, getBounds().bottom - in, round, round, line);
    }

    @Override
    public void setAlpha(int alpha) {
        fill.setAlpha(alpha);
        line.setAlpha(alpha);
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        fill.setColorFilter(filter);
        line.setColorFilter(filter);
    }

    @Override
    @SuppressWarnings("deprecation")
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}
