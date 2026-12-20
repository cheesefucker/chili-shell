import QtQuick
import Quickshell.Hyprland
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.popups
import qs.services

// A workspace in the room: a plate with the wallpaper, and its windows above, each at its own
// height. The last used one is the highest. Wires go to them from the name of the workspace.
Item {
    id: root

    // A number, or the place of a special one.
    required property int workspace
    required property var overview
    readonly property var hyprland: Hyprland.workspaces.values.find(w => w.name === overview.nameOf(workspace)) ?? null
    readonly property var windows: hyprland?.toplevels.values ?? []
    readonly property int filled: windows.length
    readonly property bool current: workspace === overview.current
    readonly property bool target: overview.hovered === workspace
    // Places from the middle.
    readonly property real far: workspace - overview.place
    readonly property real near: Math.max(0, 1 - Math.abs(far))
    readonly property matrix4x4 stand: overview.stand(far)
    readonly property real wide: overview.wide
    readonly property real high: overview.high
    readonly property real part: overview.part
    // From the one that was not used for the longest time.
    readonly property var order: windows.slice().sort((a, b) => (b.lastIpcObject?.focusHistoryID ?? 0) - (a.lastIpcObject?.focusHistoryID ?? 0)).map(window => window.address)
    property bool carrying: false
    // Windows that have a picture.
    property int pictured: 0
    readonly property bool ready: pictured >= filled && picture.status !== Image.Loading

    function covers(at: point): bool {
        const inside = overview.under(stand, at, 0);
        return Math.abs(inside.x) < wide / 2 && Math.abs(inside.y) < high / 2;
    }

    // How high a window is.
    function lift(address: string): real {
        const step = Math.min(130, 330 / Math.max(1, filled));
        return (90 + order.indexOf(address) * step) * part * (0.35 + 0.65 * near);
    }

    // Out of sight there is nothing to draw.
    visible: carrying || Math.abs(far) < 2.6
    z: 100 - Math.abs(far) * 10
    opacity: current && part < 1 ? 1 : Math.min(1, part * 1.5) * Math.max(0, Math.min(1, 2.6 - Math.abs(far)))

    Spring {
        id: held

        target: root.target && !root.current ? 1 : 0
        stiffness: 300
        damping: 16
        precision: 0.01
    }

    Item {
        id: plate

        width: root.wide
        height: root.high
        transform: Matrix4x4 {
            matrix: root.stand.times(root.overview.shift(-root.wide / 2, -root.high / 2, -120 * held.value))
        }

        ClippingRectangle {
            anchors.fill: parent
            color: Theme.surface
            // The desktop has no corners of its own.
            radius: 34 * Math.min(1, root.part)

            Image {
                id: picture

                anchors.fill: parent
                source: Daemon.config.wallpaper.enabled && Daemon.state.wallpaper ? `file://${Daemon.state.wallpaper.split("/").map(encodeURIComponent).join("/")}` : ""
                sourceSize: Qt.size(root.wide, root.high)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }

            Rectangle {
                anchors.fill: parent
                color: Theme.surface
                opacity: Math.min(1, root.part) * (root.target ? 0.35 : 0.62 + 0.14 * (1 - root.near))
            }

            Marks {
                readonly property real power: Math.max(0, held.value)

                anchors.fill: parent
                anchors.margins: 12
                shader: "hatch"
                opacity: 0.5 * Math.min(1, root.part)
                visible: root.filled === 0 && root.part > 0.05
            }
        }

        Rectangle {
            anchors.fill: parent
            color: "transparent"
            radius: 34
            antialiasing: true
            border.width: root.target ? 6 : 3
            border.color: root.target || root.near > 0.5 ? root.target ? Theme.accent : Theme.text : Theme.textDim
            opacity: Math.min(1, root.part * 2)
        }

        TapHandler {
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: root.overview.enter(root.workspace)
        }

        Swipe {
            scene: root.overview.swipe
        }
    }

    // The name stands over the upper edge.
    Item {
        id: tag

        readonly property real up: 150 * Math.min(1, root.part)
        readonly property point socket: root.overview.seen(root.stand, 0, -root.high / 2 - 34, -up)

        width: Math.max(190, title.implicitWidth + 60)
        height: 92
        opacity: Math.max(0, root.part * 2 - 1)
        transform: Matrix4x4 {
            matrix: root.stand.times(root.overview.shift(-tag.width / 2, -root.high / 2 - 34 - tag.height, -tag.up))
        }

        Rectangle {
            anchors.fill: parent
            radius: 18
            color: Theme.surface
            border.width: 3
            border.color: root.target ? Theme.accent : root.near > 0.5 ? Theme.text : Theme.textDim
        }

        Words {
            id: title

            anchors.fill: parent
            horizontalAlignment: Text.AlignHCenter
            text: root.overview.titleOf(root.workspace)
            font.pixelSize: 64
            color: root.workspace === root.overview.active ? Theme.accent : Theme.text
        }
    }

    Repeater {
        model: root.hyprland?.toplevels ?? null

        WindowPreview {
            station: root
            overview: root.overview
            socket: tag.socket
        }
    }
}
