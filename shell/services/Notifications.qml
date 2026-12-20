pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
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

    // What a window of the program may be called.
    function namesOf(notification: var): var {
        const called = notification.desktopEntry || notification.appName;
        const entry = called ? DesktopEntries.heuristicLookup(called) : null;
        return [notification.desktopEntry, notification.appName, entry?.id, entry?.startupClass, entry?.name].filter(Boolean).map(name => name.toLowerCase().replace(/\.desktop$/, ""));
    }

    // To the window of the program, on whatever workspace it is.
    function follow(names: var, pid: int): void {
        Compositor.askWindows(windows => {
            const own = windows.filter(window => window.mapped && (window.pid === pid || [window.class, window.initialClass].some(name => names.includes(name.toLowerCase().replace(/\.desktop$/, "")))));
            if (own.length === 0)
                return;
            own.sort((a, b) => a.focusHistoryID - b.focusHistoryID);
            const addresses = own.map(window => window.address.replace("0x", ""));
            Panels.close();
            Compositor.afterPanel(() => {
                // The program itself may have pointed at one of its windows by now.
                const asking = Hyprland.toplevels.values.find(window => window.urgent && addresses.includes(window.address));
                const active = Hyprland.activeToplevel?.address;
                Compositor.focusWindow(asking?.address ?? (addresses.includes(active) ? active : addresses[0]));
            });
        });
    }

    // Default action of the notification and the window it came from.
    function activate(notification: var): void {
        // After it is closed nothing can be asked.
        const names = namesOf(notification), pid = notification.hints["sender-pid"] ?? -1;
        const action = notification.actions.find(action => action.identifier === "default");
        if (action)
            action.invoke();
        if (!action || !notification.resident)
            notification.dismiss();
        follow(names, pid);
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
