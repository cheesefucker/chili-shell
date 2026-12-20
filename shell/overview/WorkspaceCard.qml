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

    color: Theme.surface
    radius: 12
    border.width: 1
    border.color: current ? Theme.text : Theme.edge
    scale: size.value
    transform: Translate {
        y: (1 - born.value) * 120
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

    Marks {
        readonly property real power: Math.max(0, held.value)

        anchors.fill: parent
        anchors.margins: 4
        shader: "hatch"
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
        x: 5
        y: 5
        z: 1
        width: 34
        height: 30
        radius: Theme.radius
        color: root.active ? Theme.pick : Theme.field

        Label {
            anchors.centerIn: parent
            text: root.workspace
            color: Theme.text
        }
    }
}
