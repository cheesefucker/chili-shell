package chili.link;

import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.IBinder;

import java.util.List;
import java.util.stream.Collectors;

/** Keeps the link alive while no window is open. */
public final class LinkService extends Service {
    static final String TAKE = "chili.link.TAKE";

    private final Runnable watcher = this::tell;
    private String told = "";
    private Core core;

    static void start(Context context) {
        context.startForegroundService(new Intent(context, LinkService.class));
    }

    @Override
    public void onCreate() {
        core = Core.get(this);
        told = text();
        startForeground(Notices.STANDING, core.notices.standing(told), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE);
        core.watch(watcher);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        if (!core.enabled()) {
            stopSelf();
            return START_NOT_STICKY;
        }
        core.start();
        if (intent != null && TAKE.equals(intent.getAction())) {
            core.notices.cancel(intent.getIntExtra("notice", 0));
            core.want(intent.getStringExtra("file"));
        }
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        core.unwatch(watcher);
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private String text() {
        List<Lane> online = core.online();
        if (online.isEmpty()) {
            return core.trouble.isEmpty() ? "No computer is there" : core.trouble;
        }
        return "Linked with " + online.stream().map(lane -> lane.friend.name).collect(Collectors.joining(", "));
    }

    private void tell() {
        String text = text();
        if (!text.equals(told)) {
            told = text;
            core.notices.stand(text);
        }
    }
}
