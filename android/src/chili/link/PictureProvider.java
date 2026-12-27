package chili.link;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileNotFoundException;

/** Gives the picture of the clipboard to the program that pastes it. */
public final class PictureProvider extends ContentProvider {
    static File dir(Context context) {
        File dir = new File(context.getCacheDir(), "pictures");
        dir.mkdirs();
        return dir;
    }

    static Uri uri(String name) {
        return Uri.parse("content://chili.link.pictures/" + name);
    }

    private File file(Uri uri) throws FileNotFoundException {
        String name = uri.getLastPathSegment();
        if (name == null || !name.matches("[0-9]+\\.png")) {
            throw new FileNotFoundException(String.valueOf(uri));
        }
        return new File(dir(getContext()), name);
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        return ParcelFileDescriptor.open(file(uri), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        return "image/png";
    }

    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] of, String order) {
        MatrixCursor about = new MatrixCursor(new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
        try {
            File file = file(uri);
            about.addRow(new Object[] {file.getName(), file.length()});
        } catch (FileNotFoundException error) {
            return about;
        }
        return about;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String where, String[] of) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String where, String[] of) {
        return 0;
    }
}
