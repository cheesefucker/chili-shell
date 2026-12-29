package chili.link;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationChannelGroup;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.Uri;
import android.os.Bundle;
import android.service.notification.StatusBarNotification;
import android.text.format.Formatter;

import java.time.LocalDate;
import java.util.HashSet;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;

import org.json.JSONArray;
import org.json.JSONObject;

/** What the phone tells about the computers. */
final class Notices {
    static final int STANDING = 1;
    private static final int KNOCK = 2;
    private static final int BELL = 3;
    private static final int MIRROR = 4;
    /** The same words of two computers within this time are one notification. */
    private static final long TWINS = 30_000;
    /** A picture is small, whatever the computer sends. */
    private static final int PICTURE = 512 * 1024;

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
        manager.createNotificationChannel(new NotificationChannel("bells", "Reminders of the calendar", NotificationManager.IMPORTANCE_HIGH));
        manager.createNotificationChannelGroup(new NotificationChannelGroup("computers", "From the computers"));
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

    /** A plan that was read from a picture. */
    void planned(String id) {
        Plan plan = Plans.of(context, id);
        if (plan == null) {
            return;
        }
        int notice = next.getAndIncrement();
        Intent open = new Intent(context, EventActivity.class).putExtra("plan", id).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        manager.notify(notice, event(plan.title, new Draft(id, plan).when()).setContentIntent(window(notice, open)).build());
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

    // The calendar.

    private PendingIntent told(String action, String code, Bundle more) {
        // Only the address tells one intent from another.
        Intent intent = new Intent(context, Bells.class).setAction(action).setData(Uri.fromParts("chili", action + code, null)).putExtras(more);
        return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    void ring(Plans.Bell bell) {
        Plans.Seen seen = bell.seen();
        Plan plan = seen.plan();
        String when = Plan.name(seen.day(), LocalDate.now());
        String about = plan.kind.equals(Plan.BIRTHDAY) || plan.kind.equals(Plan.TODO) && plan.minute == null ? "" : ", " + plan.hours();
        Bundle more = new Bundle();
        more.putString("key", bell.key());
        more.putString("plan", seen.id());
        Intent open = new Intent(context, MainActivity.class).putExtra("day", seen.day().toString()).setData(Uri.fromParts("chili", bell.key(), null));
        Notification.Builder notice = new Notification.Builder(context, "bells")
            .setSmallIcon(R.drawable.mark)
            .setCategory(Notification.CATEGORY_REMINDER)
            .setContentTitle(plan.told(seen.day()))
            .setContentText(when + about + (plan.place.isEmpty() ? "" : "  " + plan.place))
            .setContentIntent(window(0, open))
            .setDeleteIntent(told(Bells.CLOSED, bell.key(), more))
            .setAutoCancel(true);
        if (plan.kind.equals(Plan.TODO)) {
            notice.addAction(new Notification.Action.Builder(null, "Done", told(Bells.DONE, bell.key(), more)).build());
        }
        manager.notify(bell.key(), BELL, notice.build());
    }

    void unring(String key) {
        manager.cancel(key, BELL);
    }

    // What the computers show. Every program has a channel, so each can be silenced in the settings of the phone.

    private static String clean(JSONObject notice, String name, int most) {
        String text = notice.optString(name).strip();
        return text.length() > most ? text.substring(0, most) : text;
    }

    void mirror(Friend friend, JSONObject notice) {
        JSONObject mark = notice.optJSONObject("mark");
        if (mark == null) {
            return;
        }
        long id = mark.optLong("id");
        long came = mark.optLong("came");
        String title = clean(notice, "title", 500);
        String body = clean(notice, "body", 4000);
        String app = clean(notice, "app", 60);
        String tag = friend.address + "|" + id;
        for (StatusBarNotification old : manager.getActiveNotifications()) {
            Bundle about = old.getNotification().extras;
            boolean same = old.getId() == MIRROR && !old.getTag().startsWith(friend.address + "|") && System.currentTimeMillis() - old.getPostTime() < TWINS;
            if (same && title.equals(String.valueOf(about.getCharSequence(Notification.EXTRA_TITLE))) && body.equals(String.valueOf(about.getCharSequence(Notification.EXTRA_TEXT)))) {
                return;
            }
        }
        String channel = "app:" + app.toLowerCase(java.util.Locale.ROOT);
        NotificationChannel own = new NotificationChannel(channel, app.isEmpty() ? "Other programs" : app, NotificationManager.IMPORTANCE_DEFAULT);
        own.setGroup("computers");
        manager.createNotificationChannel(own);
        Bundle more = new Bundle();
        more.putString("from", friend.address);
        more.putLong("id", id);
        more.putLong("came", came);
        Notification.Builder told = new Notification.Builder(context, channel)
            .setSmallIcon(R.drawable.mark)
            .setContentTitle(title.isEmpty() ? app : title)
            .setContentText(body)
            .setSubText(app.isEmpty() ? friend.name : app + ", " + friend.name)
            .setStyle(new Notification.BigTextStyle().bigText(body))
            .setOnlyAlertOnce(notice.optBoolean("again"))
            .setDeleteIntent(told(Bells.AWAY, tag + "|" + came, more))
            .addExtras(more);
        int stays = notice.optInt("timeout");
        if (notice.optBoolean("transient")) {
            told.setTimeoutAfter(Math.max(5_000, Math.min(stays, 60_000)));
        }
        String picture = notice.isNull("picture") ? "" : notice.optString("picture");
        if (!picture.isEmpty() && picture.length() <= PICTURE) {
            try {
                byte[] bytes = android.util.Base64.decode(picture, android.util.Base64.DEFAULT);
                BitmapFactory.Options size = new BitmapFactory.Options();
                size.inJustDecodeBounds = true;
                BitmapFactory.decodeByteArray(bytes, 0, bytes.length, size);
                if (size.outWidth > 0 && size.outWidth <= 256 && size.outHeight <= 256) {
                    Bitmap icon = BitmapFactory.decodeByteArray(bytes, 0, bytes.length);
                    told.setLargeIcon(icon);
                }
            } catch (IllegalArgumentException error) {
                android.util.Log.i("chili", "a picture that is not one");
            }
        }
        manager.notify(tag, MIRROR, told.build());
    }

    /** Only these are left on that computer. */
    void living(Friend friend, JSONArray living) {
        Set<String> left = new HashSet<>();
        for (int i = 0; i < living.length(); i++) {
            JSONObject mark = living.optJSONObject(i);
            if (mark != null) {
                left.add(mark.optLong("id") + "|" + mark.optLong("came"));
            }
        }
        for (StatusBarNotification old : manager.getActiveNotifications()) {
            Bundle about = old.getNotification().extras;
            boolean theirs = old.getId() == MIRROR && friend.address.equals(about.getString("from"));
            if (theirs && !left.contains(about.getLong("id") + "|" + about.getLong("came"))) {
                manager.cancel(old.getTag(), MIRROR);
            }
        }
    }

    void cancel(int id) {
        manager.cancel(id);
    }
}
