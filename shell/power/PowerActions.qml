import QtQuick
import qs.components
import qs.services

// Anything that closes programs has to be tapped twice.
Row {
    id: root

    property var actions: ["lock", "sleep", "logout", "reboot", "poweroff"]
    property int current: -1
    property string armed: ""
    signal hovered(int index)

    spacing: 2

    readonly property var looks: ({
            lock: ["lock", "Lock"],
            sleep: ["bedtime", "Sleep"],
            logout: ["logout", "Log out"],
            reboot: ["restart_alt", "Restart"],
            poweroff: ["power_settings_new", "Off"]
        })

    function press(action: string): void {
        if (action === "lock" || action === "sleep" || armed === action) {
            armed = "";
            Session.run(action);
        } else {
            armed = action;
            timer.restart();
        }
    }

    Timer {
        id: timer

        interval: 3000
        onTriggered: root.armed = ""
    }

    Repeater {
        model: root.actions

        Tile {
            required property string modelData
            required property int index

            width: 112
            height: 112
            icon: root.looks[modelData][0]
            title: root.looks[modelData][1]
            active: index === root.current || root.armed === modelData
            pulsing: root.armed === modelData
            tone: root.armed === modelData ? Theme.error : Theme.pick
            onClicked: root.press(modelData)
            onEntered: root.hovered(index)
        }
    }
}
