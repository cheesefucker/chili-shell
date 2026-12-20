import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// Swipes from the edges of the screen in tablet mode, as on a phone. Above everything, so that
// they also work in fullscreen programs.
PanelWindow {
    id: root

    readonly property int thickness: Math.max(12, Daemon.frameThickness)
    // Lets the keyboard keep its lowest keys.
    required property real keyboardHeight

    anchors {
        left: true
        top: true
        right: true
        bottom: true
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "chili-edges"
    mask: Region {
        Region {
            item: left
        }
        Region {
            item: right
        }
        Region {
            item: top
        }
        Region {
            item: bottom
        }
    }

    Side {
        id: left

        direction: Qt.vector2d(1, 0)
    }

    Side {
        id: right

        direction: Qt.vector2d(-1, 0)
        x: root.width - width
    }

    Edge {
        id: top

        screen: root.screen
        panel: "shade"
        direction: Qt.vector2d(0, 1)
        reach: root.height * 0.8
        x: root.thickness
        width: root.width - 2 * x
        height: root.thickness
        tappable: true
    }

    // The apps follow the finger. If it stops, the workspaces come instead.
    Edge {
        id: bottom

        screen: root.screen
        panel: "launcher"
        direction: Qt.vector2d(0, -1)
        reach: root.height
        holdable: true
        x: root.thickness
        y: root.height - height
        width: root.width - 2 * x
        height: root.keyboardHeight > 0 ? 0 : root.thickness + 6
        onHeld: Panels.recents(root.screen.name)
    }

    // Where the bottom one is.
    Rectangle {
        x: Math.round((root.width - width) / 2)
        y: root.height - height - 3
        width: bottom.active ? 260 : 200
        height: 4
        radius: 2
        visible: bottom.height > 0
        color: bottom.active ? Theme.accent : Theme.text
        opacity: 0.8

        Behavior on width {
            NumberAnimation {
                duration: 120
            }
        }
    }

    // Goes back.
    component Side: Edge {
        id: side

        readonly property real far: Math.max(0, Math.min(1, pulled / 110))

        screen: root.screen
        y: root.thickness
        width: root.thickness
        height: root.height - root.keyboardHeight - 2 * root.thickness
        onSwiped: Panels.back()

        Rectangle {
            x: side.direction.x > 0 ? side.width + 34 * side.far - width : -34 * side.far
            y: Math.round(side.at.y - height / 2)
            width: 48
            height: 48
            radius: 24
            color: Theme.surface
            border.width: 2
            border.color: side.far === 1 ? Theme.accent : Theme.textDim
            visible: side.active && side.far > 0
            opacity: side.far

            Icon {
                anchors.centerIn: parent
                text: side.direction.x > 0 ? "chevron_left" : "chevron_right"
                color: side.far === 1 ? Theme.accent : Theme.text
            }
        }
    }
}
