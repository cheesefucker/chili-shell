import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// Grows out of the bottom border. Shows pinned apps first, then the other running ones.
BottomPanel {
    id: root

    readonly property var apps: {
        // Looking an entry up does not subscribe to the list, which loads later.
        DesktopEntries.applications.values;
        const windows = ToplevelManager.toplevels.values;
        const result = Daemon.dockApps.map(id => ({
                    id: id,
                    entry: DesktopEntries.heuristicLookup(id),
                    windows: []
                }));
        for (const window of windows) {
            const entry = DesktopEntries.heuristicLookup(window.appId);
            const id = entry?.id ?? window.appId;
            let app = result.find(a => (a.entry?.id ?? a.id) === id);
            if (!app) {
                app = {
                    id: id,
                    entry: entry,
                    windows: []
                };
                result.push(app);
            }
            app.windows.push(window);
        }
        return result.filter(a => a.entry || a.windows.length > 0);
    }

    width: row.implicitWidth + 2 * 16
    height: Theme.dockHeight

    RowLayout {
        id: row

        anchors.centerIn: parent
        spacing: 12

        DockButton {
            icon: "apps"
            onClicked: Panels.toggle("launcher")
        }

        Repeater {
            model: root.apps

            DockItem {}
        }

        Rectangle {
            visible: root.apps.length > 0
            implicitWidth: 2
            implicitHeight: 36
            radius: 1
            color: Theme.surfaceContainerHighest
        }

        DockButton {
            icon: "stylus"
            visible: Daemon.penUsed
            onClicked: Panels.toggle("pen")
        }

        DockButton {
            icon: "select_window"
            onClicked: Panels.toggle("overview")
        }

        DockButton {
            icon: "keyboard"
            onClicked: Daemon.send({
                cmd: "keyboard",
                keyboard: "show"
            })
        }
    }
}
