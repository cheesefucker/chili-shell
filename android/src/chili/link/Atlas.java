package chili.link;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.ColorMatrix;
import android.graphics.ColorMatrixColorFilter;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.RectF;
import android.net.Uri;
import android.util.Log;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Where a place is, and the streets around it. Both come from OpenStreetMap, and only for a plan that is looked at. The same as system/map.rs of the shell. */
final class Atlas {
    static final int[] ZOOMS = {4, 19};
    private static final int TILE = 256;
    private static final int LARGEST = 1024 * 1024;
    /** What the servers want to know of a program. */
    private static final String NAME = "desktop-calendar/1.0";
    /** A street does not move often. */
    private static final long FRESH = 30L * 24 * 60 * 60 * 1000;
    /** Nobody asks the search more often than once a second. */
    private static final long PAUSE = 1_100;
    /** The size of a street in the search: what is larger is not where the event is. */
    private static final int STREET = 26;
    /** The places that nobody knows. */
    private static final Set<String> UNKNOWN = Collections.synchronizedSet(new HashSet<>());

    private Atlas() {}

    static boolean unknown(String place) {
        return UNKNOWN.contains(place);
    }

    private static byte[] get(String address) throws IOException {
        HttpURLConnection line = (HttpURLConnection) URI.create(address).toURL().openConnection();
        line.setRequestProperty("User-Agent", NAME);
        line.setConnectTimeout(15_000);
        line.setReadTimeout(20_000);
        try {
            if (line.getResponseCode() != 200) {
                throw new IOException("the answer is " + line.getResponseCode());
            }
            ByteArrayOutputStream to = new ByteArrayOutputStream();
            try (InputStream from = line.getInputStream()) {
                byte[] part = new byte[16 * 1024];
                int count;
                while ((count = from.read(part)) >= 0) {
                    to.write(part, 0, count);
                    if (to.size() > LARGEST) {
                        throw new IOException("the answer is too long");
                    }
                }
            }
            return to.toByteArray();
        } finally {
            line.disconnect();
        }
    }

    private static String full(String part) {
        return part.replaceAll("(?<!\\S)(\\p{L}\\.)+(?!\\S)", " ").strip().replaceAll("\\s+", " ");
    }

    private static List<String> parts(String place) {
        List<String> parts = new ArrayList<>();
        for (String part : place.replaceAll("[«»\"“”„()]", " ").split("[,;]")) {
            String clean = part.strip().replaceAll("\\s+", " ");
            if (!clean.isEmpty()) {
                parts.add(clean);
            }
        }
        return parts;
    }

    /** The name of the house, if more is said than that. */
    static String name(String place) {
        List<String> parts = parts(place);
        String name = parts.isEmpty() ? "" : full(parts.get(0));
        return parts.size() > 1 && name.codePoints().filter(Character::isLetter).count() > 3 ? name : null;
    }

    /** The country by whose clock the phone is set. */
    private static String country() {
        try {
            String region = android.icu.util.TimeZone.getRegion(java.util.TimeZone.getDefault().getID());
            return region.matches("[A-Z]{2}") ? region.toLowerCase(java.util.Locale.ROOT) : null;
        } catch (IllegalArgumentException error) {
            return null;
        }
    }

    /** What to look for: all of it, then without initials, which the map writes out, and then without the names of the house, which the map may not know. */
    static List<String> questions(String place) {
        List<String> parts = parts(place);
        List<String> all = new ArrayList<>();
        for (int from = 0; from < Math.min(4, parts.size()); from++) {
            if (from == 0 || parts.size() - from >= 2) {
                all.add(String.join(", ", parts.subList(from, parts.size())));
            }
            if (from == 0) {
                List<String> full = new ArrayList<>();
                for (String part : parts) {
                    String clean = full(part);
                    if (!clean.isEmpty()) {
                        full.add(clean);
                    }
                }
                String words = String.join(", ", full);
                if (!words.isEmpty() && !words.equals(all.get(0))) {
                    all.add(words);
                }
            }
        }
        return all;
    }

    /** Degrees to the north and to the east in parts of a hundred thousand, or nothing. Not on the main thread. */
    static int[] find(String place) throws IOException {
        boolean part = false;
        List<String> all = questions(place);
        int alone = all.size();
        String name = name(place);
        String country = country();
        // The words behind the name may be wrong. Alone it is only looked for in the own country, since others have such a house too.
        if (name != null && country != null) {
            all.add(name);
        }
        for (int i = 0; i < all.size(); i++) {
            String question = all.get(i);
            String near = i == alone ? "&countrycodes=" + country : "";
            try {
                if (part) {
                    Thread.sleep(PAUSE);
                }
                byte[] answer = get("https://nominatim.openstreetmap.org/search?format=jsonv2&limit=1" + near + "&q=" + Uri.encode(question));
                JSONObject first = new JSONArray(new String(answer, StandardCharsets.UTF_8)).optJSONObject(0);
                // A part of the words may only lead to a street or a house, not to a whole city.
                if (first != null && (!part || first.optInt("place_rank") >= STREET)) {
                    return new int[] {(int) Math.round(first.getDouble("lat") * 1e5), (int) Math.round(first.getDouble("lon") * 1e5)};
                }
            } catch (JSONException error) {
                throw new IOException("the answer is not in order", error);
            } catch (InterruptedException error) {
                throw new IOException("it was stopped", error);
            }
            part = true;
        }
        UNKNOWN.add(place);
        return null;
    }

    /** Where a point is on the map of the whole world, in pixels. */
    static double[] spot(int[] point, int zoom) {
        double whole = (double) ((long) TILE << zoom);
        double turn = Math.toRadians(point[0] / 1e5);
        double tan = Math.tan(turn);
        double up = Math.log(tan + Math.sqrt(tan * tan + 1));
        return new double[] {(point[1] / 1e5 + 180) / 360 * whole, (1 - up / Math.PI) / 2 * whole};
    }

    private static Bitmap tile(Context context, int zoom, int column, int row) throws IOException {
        File shelf = new File(context.getCacheDir(), "tiles");
        Files.createDirectories(shelf.toPath());
        File file = new File(shelf, zoom + "-" + column + "-" + row + ".png");
        if (!file.exists() || System.currentTimeMillis() - file.lastModified() > FRESH) {
            try {
                byte[] bytes = get("https://tile.openstreetmap.org/" + zoom + "/" + column + "/" + row + ".png");
                File part = File.createTempFile("tile", null, shelf);
                try (FileOutputStream to = new FileOutputStream(part)) {
                    to.write(bytes);
                }
                if (!part.renameTo(file)) {
                    Files.deleteIfExists(part.toPath());
                }
            } catch (IOException error) {
                // An old street is better than none.
                if (!file.exists()) {
                    throw error;
                }
                Log.i("chili", "an old tile stays: " + error.getMessage());
            }
        }
        BitmapFactory.Options size = new BitmapFactory.Options();
        size.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(file.getPath(), size);
        Bitmap tile = size.outWidth <= 512 && size.outHeight <= 512 ? BitmapFactory.decodeFile(file.getPath()) : null;
        if (tile == null) {
            Files.deleteIfExists(file.toPath());
            throw new IOException("a tile that is no picture");
        }
        return tile;
    }

    /** The streets around a point in the colours of the app. Not on the main thread. */
    static Bitmap draw(Context context, Look look, int[] point, int zoom, int wide, int tall, float scale) throws IOException {
        Bitmap map = Bitmap.createBitmap(wide, tall, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(map);
        canvas.drawColor(look.surface);
        Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
        paint.setColorFilter(toned(look.surface, look.text));
        double[] at = spot(point, zoom);
        double left = at[0] - wide / 2.0 / scale;
        double top = at[1] - tall / 2.0 / scale;
        int count = 1 << zoom;
        for (int row = (int) Math.floor(top / TILE); row * (double) TILE < top + tall / scale; row++) {
            for (int column = (int) Math.floor(left / TILE); column * (double) TILE < left + wide / scale; column++) {
                if (row < 0 || row >= count) {
                    continue;
                }
                Bitmap tile = tile(context, zoom, Math.floorMod(column, count), row);
                float x = Math.round((column * (double) TILE - left) * scale);
                float y = Math.round((row * (double) TILE - top) * scale);
                float right = Math.round(((column + 1) * (double) TILE - left) * scale);
                float bottom = Math.round(((row + 1) * (double) TILE - top) * scale);
                canvas.drawBitmap(tile, new Rect(0, 0, tile.getWidth(), tile.getHeight()), new RectF(x, y, right, bottom), paint);
            }
        }
        return map;
    }

    /** Dark on light becomes light on dark. */
    private static ColorMatrixColorFilter toned(int ground, int ink) {
        float[] matrix = new float[20];
        for (int i = 0; i < 3; i++) {
            int shift = 16 - 8 * i;
            float from = ground >> shift & 0xff;
            float way = ((ink >> shift & 0xff) - from) * 1.25f;
            matrix[i * 5] = -way * 0.299f / 255;
            matrix[i * 5 + 1] = -way * 0.587f / 255;
            matrix[i * 5 + 2] = -way * 0.114f / 255;
            matrix[i * 5 + 4] = from + way;
        }
        matrix[18] = 1;
        return new ColorMatrixColorFilter(new ColorMatrix(matrix));
    }
}
