package chili.link;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.widget.RemoteViews;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.List;

/** The widget of the home screen: what is on today, and then what comes next. */
public final class Today extends AppWidgetProvider {
    /** How tall the head is and a row, as in the layouts. */
    private static final int HEAD = 54;
    private static final int ROW = 26;
    /** More lines are not read at a glance. */
    private static final int FEW = 4;

    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] ids) {
        draw(Core.get(context));
    }

    @Override
    public void onAppWidgetOptionsChanged(Context context, AppWidgetManager manager, int id, Bundle options) {
        draw(Core.get(context));
    }

    static void draw(Core core) {
        Context context = core.context;
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        for (int id : manager.getAppWidgetIds(new ComponentName(context, Today.class))) {
            int tall = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 110);
            manager.updateAppWidget(id, view(core, Math.max(1, (tall - HEAD) / ROW)));
        }
    }

    private static PendingIntent window(Context context, Intent intent, String code) {
        intent.setData(Uri.fromParts("chili", "widget" + code, null)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private static RemoteViews view(Core core, int most) {
        Context context = core.context;
        LocalDate today = LocalDate.now();
        RemoteViews view = new RemoteViews(context.getPackageName(), R.layout.today);
        view.setTextViewText(R.id.title, Plan.weekday(today.getDayOfWeek()).toUpperCase(java.util.Locale.ROOT) + ", " + today.getDayOfMonth() + " " + Plan.month(today).toUpperCase(java.util.Locale.ROOT));
        view.setOnClickPendingIntent(android.R.id.background, window(context, new Intent(context, MainActivity.class).putExtra("day", today.toString()), "day"));
        view.setOnClickPendingIntent(R.id.add, window(context, new Intent(context, MainActivity.class).putExtra("day", today.toString()).putExtra("add", true), "add"));
        view.removeAllViews(R.id.list);
        Look look = new Look(context);
        long now = Shelf.now();
        List<Plans.Seen> all = new ArrayList<>(core.plans.on(today));
        all.addAll(core.plans.someday());
        all.addAll(core.plans.between(today.plusDays(1), today.plusDays(14)));
        all.removeIf(seen -> seen.over(now));
        int few = Math.min(most, FEW);
        // The last line tells of those that do not fit.
        int fits = all.size() > few ? Math.max(1, few - 1) : all.size();
        for (Plans.Seen seen : all.subList(0, fits)) {
            Plan plan = seen.plan();
            RemoteViews row = new RemoteViews(context.getPackageName(), R.layout.today_row);
            String hour = plan.minute == null ? "" : Plan.hour(plan.minute);
            if (seen.day().isAfter(today)) {
                hour = String.format(java.util.Locale.ROOT, "%02d.%02d", seen.day().getDayOfMonth(), seen.day().getMonthValue());
            } else if (plan.kind.equals(Plan.TODO) && plan.minute == null) {
                hour = "[ ]";
            }
            row.setTextViewText(R.id.hour, hour);
            row.setTextColor(R.id.hour, look.tone(plan));
            row.setTextViewText(R.id.words, plan.told(seen.day()));
            view.addView(R.id.list, row);
        }
        if (fits < all.size() && few > 1) {
            RemoteViews row = new RemoteViews(context.getPackageName(), R.layout.today_row);
            row.setTextViewText(R.id.hour, (all.size() - fits) + " more");
            view.addView(R.id.list, row);
        }
        if (all.isEmpty()) {
            RemoteViews row = new RemoteViews(context.getPackageName(), R.layout.today_row);
            row.setTextViewText(R.id.words, "Nothing is planned");
            row.setViewVisibility(R.id.hour, android.view.View.GONE);
            view.addView(R.id.list, row);
        }
        return view;
    }
}
