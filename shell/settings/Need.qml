import QtQuick
import Quickshell
import qs.components
import qs.services

// Whether something is here, and what gets it.
Row {
    id: root

    required property string name
    readonly property string now: Health.state(name)
    readonly property bool busy: Health.busy.includes(name)
    readonly property var remedy: Health.remedy(name)
    signal pressed

    height: 34
    spacing: 8

    IconButton {
        id: copy

        anchors.verticalCenter: parent.verticalCenter
        visible: !!root.remedy.text && !root.busy
        icon: copied.running ? "check" : "content_copy"
        ink: copied.running ? Theme.accent : Theme.dull
        onClicked: {
            Quickshell.clipboardText = root.remedy.text;
            copied.restart();
        }

        Timer {
            id: copied

            interval: 1200
        }
    }

    Button {
        height: parent.height
        visible: !!root.remedy.action && !root.busy
        enabled: !Health.working
        text: root.remedy.action ?? ""
        onClicked: {
            root.pressed();
            Health.mend(root.name);
        }
    }

    Icon {
        width: 34
        height: parent.height
        visible: root.busy || root.now === "ok" || root.now === "login" || !root.remedy.action
        text: root.busy || root.now === "login" ? "hourglass_top" : root.now === "ok" ? "check" : "warning"
        color: root.now === "ok" || root.busy ? Theme.accent : root.now === "login" ? Theme.dull : Theme.error
    }
}
