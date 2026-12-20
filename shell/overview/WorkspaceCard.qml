import QtQuick
import Quickshell.Hyprland
import qs.components
import qs.effects
import qs.services

// A workspace. An empty one is hatched.
Rectangle {
    id: root

    required property int workspace
    required property var overview
    readonly property var hyprland: Hyprland.workspaces.values.find(w => w.id === workspace) ?? null
    readonly property bool active: workspace === overview.active
    readonly property bool current: workspace === overview.current
    readonly property bool target: overview.hovered === workspace
    readonly property bool empty: (hyprland?.toplevels.values.length ?? 0) === 0

    radius: 24
    color: Theme.surface
    scale: size.value
    transform: Translate {
        y: (1 - born.value) * 120
    }

    onTargetChanged: {
        if (target)
            waves.spawn(width / 2, height / 2, 1, null);
    }

    Spring {
        id: born

        property bool started: false

        target: started ? 1 : 0
        stiffness: 170
        damping: 15
    }

    Timer {
        interval: 1 + root.workspace * 35
        running: true
        onTriggered: {
            born.started = true;
            waves.spawn(root.width / 2, root.height / 2, 0.8, null);
        }
    }

    Spring {
        id: size

        target: area.pressed ? 0.95 : root.target ? 1.04 : 1
        stiffness: 300
        damping: 15
    }

    Spring {
        id: held

        target: root.target ? 1 : 0
        precision: 0.01
    }

    Waves {
        id: waves

        hovered: hover.hovered && root.empty
        point: hover.point.position
    }

    HoverHandler {
        id: hover
    }

    Marks {
        readonly property real power: Math.max(0, held.value)

        anchors.fill: parent
        shader: "hatch"
        waves: waves
        origin: Qt.point(0, 0)
        visible: root.empty || root.target
    }

    MouseArea {
        id: area

        anchors.fill: parent
        onClicked: root.overview.open(root.workspace)
    }

    Repeater {
        model: root.hyprland?.toplevels ?? null

        WindowPreview {
            card: root
            overview: root.overview
        }
    }

    Rectangle {
        x: 12
        y: 12
        z: 1
        width: 40
        height: 34
        radius: 13
        color: root.active ? Theme.primary : Theme.surface
        border.width: root.active ? 0 : 1
        border.color: Theme.ring

        Label {
            anchors.centerIn: parent
            text: root.workspace
            color: root.active ? Theme.surface : Theme.text
            font.weight: Font.Bold
        }
    }
}
