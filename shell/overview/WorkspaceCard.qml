import QtQuick
import Quickshell.Hyprland
import qs.components
import qs.services

Rectangle {
    id: root

    required property int workspace
    required property var overview
    readonly property var hyprland: Hyprland.workspaces.values.find(w => w.id === workspace) ?? null
    readonly property bool active: workspace === overview.active
    readonly property bool target: overview.hovered === workspace

    radius: 24
    color: target ? Theme.primaryContainer : Theme.surfaceContainerHigh

    Behavior on color {
        ColorAnimation {
            duration: Theme.durationShort
        }
    }

    Label {
        anchors.centerIn: parent
        text: root.workspace
        color: Theme.textDim
        opacity: 0.5
        font.pixelSize: root.height * 0.3
        font.weight: Font.Bold
    }

    MouseArea {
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
        anchors.fill: parent
        anchors.margins: -4
        visible: root.active || root.workspace === root.overview.current
        radius: parent.radius + 4
        color: "transparent"
        border.width: 3
        border.color: root.workspace === root.overview.current ? Theme.primary : Theme.secondaryContainer
    }
}
