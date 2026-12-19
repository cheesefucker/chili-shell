pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Services.Notifications

Singleton {
    id: root

    // Newest first.
    readonly property var all: server.trackedNotifications.values.slice().reverse()
    readonly property int count: all.length
    property var popups: []
    property bool silent: false
    property var arrived: ({})

    function dismissAll(): void {
        for (const notification of all)
            notification.dismiss();
    }

    function hide(notification: var): void {
        popups = popups.filter(other => other !== notification);
        if (notification?.transient)
            notification.expire();
    }

    // Default action of the notification, or just closes it.
    function activate(notification: var): void {
        const action = notification.actions.find(action => action.identifier === "default");
        if (action)
            action.invoke();
        if (!action || !notification.resident)
            notification.dismiss();
    }

    // Seconds on the screen, zero for until closed.
    function lifetime(notification: var): real {
        if (notification.urgency === NotificationUrgency.Critical)
            return 0;
        return notification.expireTimeout > 0 ? notification.expireTimeout / 1000 : notification.expireTimeout === 0 ? 0 : Daemon.notifications.timeout;
    }

    function icon(notification: var): string {
        if (notification.image)
            return notification.image;
        const name = notification.appIcon || DesktopEntries.heuristicLookup(notification.desktopEntry || notification.appName)?.icon || "";
        if (!name || name.startsWith("/") || name.includes("://"))
            return name.startsWith("/") ? `file://${name}` : name;
        return Quickshell.iconPath(name, true);
    }

    NotificationServer {
        id: server

        keepOnReload: true
        persistenceSupported: true
        actionsSupported: true
        bodyMarkupSupported: true
        bodyHyperlinksSupported: true
        imageSupported: true
        inlineReplySupported: true
        onNotification: notification => {
            notification.tracked = true;
            root.arrived = Object.assign({}, root.arrived, {
                [notification.id]: new Date()
            });
            notification.closed.connect(() => {
                root.popups = root.popups.filter(other => other !== notification);
                delete root.arrived[notification.id];
            });
            const urgent = notification.urgency === NotificationUrgency.Critical;
            if (!notification.lastGeneration && (urgent || !root.silent))
                root.popups = [notification, ...root.popups.filter(other => other !== notification)].slice(0, 4);
        }
    }
}
