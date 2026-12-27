package chili.link;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.text.format.Formatter;

import java.util.concurrent.atomic.AtomicInteger;

/** What the phone tells about the computers. */
final class Notices {
    static final int STANDING = 1;
    private static final int KNOCK = 2;

    private final Context context;
    private final NotificationManager manager;
    private final AtomicInteger next = new AtomicInteger(10);

    Notices(Context context) {
        this.context = context;
        manager = context.getSystemService(NotificationManager.class);
        NotificationChannel standing = new NotificationChannel("standing", "The link is on", NotificationManager.IMPORTANCE_MIN);
        standing.setShowBadge(false);
        manager.createNotificationChannel(standing);
        manager.createNotificationChannel(new NotificationChannel("events", "Files, links and pairing", NotificationManager.IMPORTANCE_HIGH));
    }

    private Notification.Builder event(String title, String text) {
        return new Notification.Builder(context, "events")
            .setSmallIcon(R.drawable.mark)
            .setContentTitle(title)
            .setContentText(text)
            .setAutoCancel(true);
    }

    private PendingIntent window(int code, Intent intent) {
        return PendingIntent.getActivity(context, code, intent, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private PendingIntent home() {
        return window(0, new Intent(context, MainActivity.class));
    }

    /** The one that stays while the link is on. */
    Notification standing(String text) {
        Intent clip = new Intent(context, SendActivity.class).setAction(SendActivity.CLIPBOARD).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        return new Notification.Builder(context, "standing")
            .setSmallIcon(R.drawable.mark)
            .setContentTitle(text)
            .setContentIntent(home())
            .setOngoing(true)
            .addAction(new Notification.Action.Builder(null, "Send the clipboard", window(1, clip)).build())
            .build();
    }

    void stand(String text) {
        manager.notify(STANDING, standing(text));
    }

    void say(String title, String text) {
        manager.notify(next.getAndIncrement(), event(title, text).setContentIntent(home()).build());
    }

    void link(String from, String url) {
        int id = next.getAndIncrement();
        Intent open = new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        manager.notify(id, event("A link from " + from, url).setContentIntent(window(id, open)).build());
    }

    void offer(String from, String file, String name, long size) {
        int id = next.getAndIncrement();
        Intent take = new Intent(context, LinkService.class).setAction(LinkService.TAKE).putExtra("file", file).putExtra("notice", id);
        PendingIntent save = PendingIntent.getForegroundService(context, id, take, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification notice = event(from + " sends a file", name + ", " + Formatter.formatShortFileSize(context, size))
            .setContentIntent(save)
            .addAction(new Notification.Action.Builder(null, "Save", save).build())
            .build();
        manager.notify(id, notice);
    }

    void saved(String from, String name, Uri uri, String type) {
        int id = next.getAndIncrement();
        Intent open = new Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, type == null ? "application/octet-stream" : type)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_GRANT_READ_URI_PERMISSION);
        manager.notify(id, event("Saved from " + from, name).setContentIntent(window(id, open)).build());
    }

    void knock(String name, String code) {
        manager.notify(KNOCK, event(name + " wants to pair", "The code is " + code).setContentIntent(home()).build());
    }

    void knocked() {
        manager.cancel(KNOCK);
    }

    void cancel(int id) {
        manager.cancel(id);
    }
}
