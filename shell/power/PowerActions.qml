import QtQuick
import qs.components
import qs.services

// Anything that closes programs has to be tapped twice.
Row {
    id: root

    property var actions: ["lock", "sleep", "logout", "reboot", "poweroff"]
    property real zoom: 1.4
    property int current: -1
    property string armed: ""
    signal hovered(int index)

    readonly property var looks: ({
            lock: ["lock", Tr.t("Lock")],
            sleep: ["bedtime", Tr.t("Sleep")],
            logout: ["logout", Tr.t("Log out")],
            reboot: ["restart_alt", Tr.t("Restart")],
            poweroff: ["power_settings_new", Tr.t("Shut down")]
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

        ActionButton {
            required property string modelData
            required property int index

            zoom: root.zoom
            icon: root.looks[modelData][0]
            title: root.looks[modelData][1]
            current: index === root.current
            warning: root.armed === modelData
            onClicked: root.press(modelData)
            onHovered: root.hovered(index)
        }
    }
}
