package chili.link;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** The link is there after a restart and an update. */
public final class Boot extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        Core core = Core.get(context);
        Bells.ring(core);
        Today.draw(core);
        if (core.enabled()) {
            LinkService.start(context);
        }
    }
}
