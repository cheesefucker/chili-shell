import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.effects
import qs.services

// Floats above the bottom border. Shows pinned apps first, then the other running ones. The
// light flows to the active one.
Item {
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

    readonly property int chosen: apps.findIndex(app => app.windows.some(w => w.activated))
    readonly property Item lit: {
        items.count;
        return items.itemAt(chosen);
    }
    property int last: -1

    width: Math.round(row.width / 2) * 2 + 24
    height: Theme.dockHeight

    onChosenChanged: {
        if (chosen < 0)
            return;
        const right = chosen > last;
        last = chosen;
        head.stiffness = right ? 190 : 420;
        head.damping = right ? 20 : 30;
        tail.stiffness = right ? 420 : 190;
        tail.damping = right ? 30 : 20;
    }

    Tube {
        width: parent.width
        height: Theme.touchTarget + 24
        place: Qt.point(0, root.y)

        Surface {
            anchors.fill: parent

            MouseArea {
                anchors.fill: parent
            }

            Spring {
                id: head

                target: root.lit?.x ?? head.value
                precision: 0.05
            }

            Spring {
                id: tail

                target: (root.lit?.x ?? head.value) + (root.lit ? Theme.touchTarget : 0)
                precision: 0.05
            }

            Rectangle {
                x: row.x + Math.round(Math.min(head.value, tail.value) / 2) * 2
                anchors.verticalCenter: parent.verticalCenter
                width: Math.round(Math.max(0, tail.value - head.value) / 2) * 2
                // Thin while it runs.
                height: Theme.touchTarget - Math.min(11, Math.round(Math.abs(head.velocity) * 0.008)) * 2
                radius: Theme.radius
                color: Theme.pick
            }

            Row {
                id: row

                x: 12
                y: 12
                spacing: 10

                DockItem {
                    icon: "apps"
                    onClicked: Panels.toggle("launcher")
                }

                Repeater {
                    id: items

                    model: root.apps

                    DockItem {
                        required property var modelData

                        app: modelData
                    }
                }

                Rectangle {
                    width: 1
                    height: Theme.touchTarget
                    visible: root.apps.length > 0
                    color: Theme.edge
                }

                DockItem {
                    icon: "stylus"
                    visible: Daemon.penUsed
                    onClicked: Panels.toggle("pen")
                }

                DockItem {
                    icon: "select_window"
                    onClicked: Panels.toggle("overview")
                }

                DockItem {
                    icon: "keyboard"
                    onClicked: Daemon.send({
                        cmd: "keyboard",
                        keyboard: "show"
                    })
                }
            }
        }
    }
}
