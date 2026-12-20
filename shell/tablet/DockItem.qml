import QtQuick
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

    readonly property real sunk: Math.round(press.value * 3) * 2

    Spring {
        id: press

        target: area.pressed ? 1 : 0
        stiffness: 500
        damping: 12
    }

    Tone {
        anchors.fill: parent
        fill: Theme.low
        level: 0.3 + Math.max(0, press.value) * 0.7
        visible: !root.active && level > 0.35
    }

    Emblem {
        id: sign

        anchors.centerIn: parent
        anchors.verticalCenterOffset: root.sunk - 2
        size: root.app ? 40 : 32
        image: root.app ? Apps.icon(root.app.entry, root.app.id) : ""
        icon: root.icon
    }

    Press {
        target: sign
        down: area.pressed
    }

    // One bar for every window.
    Row {
        anchors {
            horizontalCenter: parent.horizontalCenter
            bottom: parent.bottom
            bottomMargin: 4
        }
        spacing: 2

        Repeater {
            model: Math.min(4, root.windows.length)

            Rectangle {
                width: 8
                height: 4
                color: Theme.accent
            }
        }
    }

    MouseArea {
        id: area

        anchors.fill: parent
        onClicked: root.open()
    }
}
