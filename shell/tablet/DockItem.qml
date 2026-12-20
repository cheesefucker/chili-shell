import QtQuick
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.services

// A place in the dock: an app, or a button with an icon.
Item {
    id: root

    property var app: null
    property string icon
    readonly property var windows: app?.windows ?? []
    readonly property bool active: windows.some(w => w.activated)
    signal clicked

    implicitWidth: Theme.touchTarget
    implicitHeight: Theme.touchTarget

    // Launches the app, or goes through its windows one by one.
    function open(): void {
        if (!app) {
            clicked();
            return;
        }
        if (windows.length === 0) {
            press.kick(9);
            Apps.launch(app.entry);
            return;
        }
        const current = windows.findIndex(w => w.activated);
        windows[(current + 1) % windows.length].activate();
    }

    Spring {
        id: press

        target: area.pressed ? 0.76 : 1
        stiffness: 400
        damping: 12
    }

    Rectangle {
        anchors.fill: parent
        radius: 20
        color: Theme.surfaceContainerHigh
        visible: !root.active
        scale: press.value
    }

    IconImage {
        anchors.centerIn: parent
        visible: root.app !== null
        implicitSize: 38
        source: root.app ? Apps.icon(root.app.entry, root.app.id) : ""
        scale: press.value
        rotation: press.velocity * 2.5
    }

    Icon {
        anchors.centerIn: parent
        visible: root.app === null
        text: root.icon
        font.pixelSize: 28
        scale: press.value
        rotation: press.velocity * 2.5
    }

    // One bar for every window.
    Row {
        anchors {
            horizontalCenter: parent.horizontalCenter
            bottom: parent.bottom
            bottomMargin: 4
        }
        spacing: 3

        Repeater {
            model: Math.min(4, root.windows.length)

            Rectangle {
                width: 7
                height: 4
                radius: 2
                color: root.active ? Theme.surface : Theme.primary
            }
        }
    }

    MouseArea {
        id: area

        anchors.fill: parent
        onClicked: root.open()
    }
}
