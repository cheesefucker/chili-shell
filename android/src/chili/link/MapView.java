package chili.link;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.util.Log;
import android.view.View;

import java.io.IOException;
import java.util.Arrays;

/** The place of a plan on a map, or in words why there is none. */
final class MapView extends View {
    private static final String FROM = "© OpenStreetMap";

    private final Look look;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final Path round = new Path();
    private int[] point;
    private int zoom = 17;
    private String told = "";
    private Bitmap map;
    /** What the map was made for, or is made for now. */
    private String made = "";

    MapView(Context context, Look look) {
        super(context);
        this.look = look;
        paint.setTypeface(look.mono());
        setContentDescription("The map");
    }

    /** Without a point there are only words. */
    void show(int[] at, String words) {
        if (!Arrays.equals(point, at)) {
            point = at;
            map = null;
            made = "";
        }
        told = words;
        make();
        invalidate();
    }

    void nearer(int by) {
        zoom = Math.max(Atlas.ZOOMS[0], Math.min(Atlas.ZOOMS[1], zoom + by));
        make();
    }

    @Override
    protected void onSizeChanged(int wide, int tall, int w, int h) {
        round.reset();
        round.addRoundRect(0, 0, wide, tall, look.dp(14), look.dp(14), Path.Direction.CW);
        make();
    }

    private void make() {
        int wide = getWidth();
        int tall = getHeight();
        if (point == null || wide == 0 || tall == 0) {
            return;
        }
        int[] at = point;
        int near = zoom;
        String wanted = Arrays.toString(at) + near + " " + wide + " " + tall;
        if (wanted.equals(made)) {
            return;
        }
        made = wanted;
        // The words on the tiles are for a screen with fewer dots.
        float scale = Math.max(1, look.dp(100) / 200f);
        Core.background(() -> {
            Bitmap ready = null;
            try {
                ready = Atlas.draw(getContext(), look, at, near, wide, tall, scale);
            } catch (IOException | RuntimeException error) {
                Log.i("chili", "no map: " + error.getMessage());
            }
            Bitmap come = ready;
            post(() -> {
                if (!wanted.equals(made)) {
                    return;
                }
                if (come == null) {
                    // It is tried again when somebody comes back.
                    made = "";
                    told = "The map can not be read now";
                } else {
                    map = come;
                }
                invalidate();
            });
        });
    }

    @Override
    protected void onDraw(Canvas canvas) {
        int wide = getWidth();
        int tall = getHeight();
        canvas.save();
        canvas.clipPath(round);
        canvas.drawColor(look.plate);
        paint.setTextAlign(Paint.Align.CENTER);
        if (point == null || map == null) {
            paint.setColor(look.dull);
            paint.setTextSize(look.dp(14));
            canvas.drawText(told, wide / 2f, tall / 2f + look.dp(5), paint);
            canvas.restore();
            return;
        }
        paint.setColor(0xffffffff);
        canvas.drawBitmap(map, null, new android.graphics.RectF(0, 0, wide, tall), paint);
        // The tip of the pin is on the place.
        paint.setTypeface(look.icons());
        for (int i = 0; i < 2; i++) {
            float size = look.dp(i == 0 ? 50 : 42);
            paint.setTextSize(size);
            paint.setColor(i == 0 ? look.surface : look.accent);
            canvas.drawText("location_on", wide / 2f, tall / 2f + look.dp(i == 0 ? 3 : 0), paint);
        }
        paint.setTypeface(look.mono());
        paint.setTextSize(look.dp(11));
        float length = paint.measureText(FROM);
        paint.setColor(look.surface & 0xd0ffffff);
        canvas.drawRect(wide - length - look.dp(14), tall - look.dp(20), wide, tall, paint);
        paint.setColor(look.dull);
        canvas.drawText(FROM, wide - length / 2 - look.dp(7), tall - look.dp(6), paint);
        canvas.restore();
    }
}
