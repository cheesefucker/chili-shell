package chili.link;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

import org.json.JSONArray;

/** Reminds of the plans. The phone does it itself, so the computers may be off. */
public final class Bells extends BroadcastReceiver {
    static final String RING = "chili.link.RING";
    static final String CLOSED = "chili.link.CLOSED";
    static final String DONE = "chili.link.DONE";
    static final String AWAY = "chili.link.AWAY";

    @Override
    public void onReceive(Context context, Intent intent) {
        Core core = Core.get(context);
        String action = String.valueOf(intent.getAction());
        String key = intent.getStringExtra("key");
        switch (action) {
            case CLOSED -> close(core, key);
            case DONE -> {
                core.notices.unring(key);
                close(core, key);
                core.plans.done(intent.getStringExtra("plan"), true);
                core.planned();
            }
            case AWAY -> core.away(intent.getStringExtra("from"), intent.getLongExtra("id", 0), intent.getLongExtra("came", 0));
            // The time has come, or the clock is another one.
            default -> {
                ring(core);
                Today.draw(core);
            }
        }
    }

    private static SharedPreferences kept(Core core) {
        return core.context.getSharedPreferences("bells", Context.MODE_PRIVATE);
    }

    private static Set<String> set(Core core, String name) {
        return new HashSet<>(kept(core).getStringSet(name, Set.of()));
    }

    /** They are not needed for long. */
    private static void keep(Core core, String name, Set<String> keys) {
        String past = LocalDate.now().minusDays(14).toString();
        keys.removeIf(key -> !key.matches("[0-9A-Za-z]{1,64}@\\d{4}-\\d\\d-\\d\\d@\\d{1,6}") || key.split("@")[1].compareTo(past) < 0);
        kept(core).edit().putStringSet(name, keys).apply();
    }

    /** Rings what is due, and sets the clock for the next one. */
    static synchronized void ring(Core core) {
        long now = Shelf.now();
        Set<String> rung = set(core, "rung");
        List<Plans.Bell> due = new ArrayList<>(core.plans.bells(now, rung));
        due.removeIf(bell -> bell.at() > now);
        for (int i = 0; i < due.size(); i++) {
            Plans.Bell bell = due.get(i);
            rung.add(bell.key());
            // After a rest only the last of one event rings.
            boolean last = due.subList(i + 1, due.size()).stream().noneMatch(next -> next.seen().equals(bell.seen()));
            if (last) {
                core.notices.ring(bell);
            }
        }
        if (!due.isEmpty()) {
            keep(core, "rung", rung);
        }
        // At midnight there is another day in the widget.
        long next = Plan.moment(LocalDate.now().plusDays(1), 0);
        List<Plans.Bell> waiting = core.plans.bells(now, rung);
        if (!waiting.isEmpty()) {
            next = Math.min(next, waiting.get(0).at());
        }
        AlarmManager alarms = core.context.getSystemService(AlarmManager.class);
        Intent ring = new Intent(core.context, Bells.class).setAction(RING);
        PendingIntent wake = PendingIntent.getBroadcast(core.context, 0, ring, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        long at = Math.max(next, now + 1) * 1000;
        if (alarms.canScheduleExactAlarms()) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, wake);
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, wake);
        }
    }

    /** A hand has closed it, so the computers do not have to show it. */
    private static synchronized void close(Core core, String key) {
        if (key != null) {
            Set<String> closed = set(core, "closed");
            closed.add(key);
            keep(core, "closed", closed);
            core.sayAll("plans", Wire.of("word", "seen", "keys", new JSONArray(List.of(key))));
        }
    }

    static synchronized Set<String> closed(Core core) {
        return set(core, "closed");
    }

    /** These were closed on another device. */
    static synchronized void seen(Core core, JSONArray keys) {
        Set<String> rung = set(core, "rung");
        Set<String> closed = set(core, "closed");
        for (int i = 0; i < keys.length(); i++) {
            String key = keys.optString(i);
            core.notices.unring(key);
            rung.add(key);
            closed.add(key);
        }
        keep(core, "rung", rung);
        keep(core, "closed", closed);
        ring(core);
    }
}
