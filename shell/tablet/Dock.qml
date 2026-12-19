import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// Grows out of the bottom border. Shows pinned apps first, then the other running ones.
Item {
    id: root

    readonly property var apps: {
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

    Rectangle {
        anchors.fill: parent
        topLeftRadius: 32
        topRightRadius: 32
        color: Theme.surface
    }

    Fillet {
        x: -width
    }

    Fillet {
        x: root.width
        mirrored: true
    }

    RowLayout {
        id: row

        anchors.centerIn: parent
        spacing: 12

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
            icon: "keyboard"
            onClicked: Daemon.send({
                cmd: "keyboard",
                keyboard: "show"
            })
        }
    }

    // Rounds the inner corner between the dock and the border.
    component Fillet: Shape {
        id: fillet

        property bool mirrored: false

        width: Daemon.frameRounding
        height: Daemon.frameRounding
        y: root.height - Daemon.frameThickness - height
        preferredRendererType: Shape.CurveRenderer
        transform: Scale {
            origin.x: fillet.width / 2
            xScale: fillet.mirrored ? -1 : 1
        }

        ShapePath {
            fillColor: Theme.surface
            strokeColor: "transparent"
            startX: fillet.width
            startY: 0

            PathLine {
                x: fillet.width
                y: fillet.height
            }
            PathLine {
                x: 0
                y: fillet.height
            }
            PathArc {
                x: fillet.width
                y: 0
                radiusX: fillet.width
                radiusY: fillet.height
                direction: PathArc.Counterclockwise
            }
        }
    }
}
