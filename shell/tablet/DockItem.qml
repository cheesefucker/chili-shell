import QtQuick
import Quickshell
import Quickshell.Widgets
import qs.services

Rectangle {
    id: root

    required property var modelData
    readonly property var windows: modelData.windows
    readonly property bool active: windows.some(w => w.activated)

    implicitWidth: Theme.touchTarget
    implicitHeight: Theme.touchTarget
    radius: 20
    color: active ? Theme.primary : Theme.surfaceContainerHigh
    scale: area.pressed ? 0.92 : 1

    Behavior on scale {
        NumberAnimation {
            duration: 100
        }
    }

    // Launches the app, or goes through its windows one by one.
    function open(): void {
        if (windows.length === 0) {
            modelData.entry.execute();
            return;
        }
        const current = windows.findIndex(w => w.activated);
        windows[(current + 1) % windows.length].activate();
    }

    IconImage {
        anchors.centerIn: parent
        implicitSize: 38
        source: Quickshell.iconPath(root.modelData.entry?.icon || root.modelData.id, "application-x-executable")
    }

    Rectangle {
        anchors {
            horizontalCenter: parent.horizontalCenter
            bottom: parent.bottom
            bottomMargin: 4
        }
        visible: root.windows.length > 0
        width: root.windows.length > 1 ? 14 : 5
        height: 3
        radius: 1.5
        color: root.active ? Theme.primaryText : Theme.primary
    }

    MouseArea {
        id: area

        anchors.fill: parent
        onClicked: root.open()
    }
}
