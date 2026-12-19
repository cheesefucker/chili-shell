import QtQuick
import qs.components
import qs.services

// Anything that closes programs has to be tapped twice.
Row {
    id: root

    property var actions: ["lock", "sleep", "logout", "reboot", "poweroff"]
    property real size: 96
    property int current: -1
    property string armed: ""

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

    spacing: 12

    Timer {
        id: timer

        interval: 3000
        onTriggered: root.armed = ""
    }

    Repeater {
        model: root.actions

        Column {
            id: entry

            required property string modelData
            required property int index
            readonly property bool armed: root.armed === modelData

            width: root.size
            spacing: 8

            Rectangle {
                width: root.size
                height: root.size
                radius: entry.armed || area.pressed ? width / 2 : 28
                color: entry.armed ? Theme.error : entry.index === root.current ? Theme.secondaryContainer : Theme.surfaceContainerHigh

                Behavior on radius {
                    NumberAnimation {
                        duration: Theme.durationShort
                    }
                }
                Behavior on color {
                    ColorAnimation {
                        duration: Theme.durationShort
                    }
                }

                Icon {
                    anchors.centerIn: parent
                    text: root.looks[entry.modelData][0]
                    filled: entry.armed
                    color: entry.armed ? Theme.surface : Theme.primary
                    font.pixelSize: root.size * 0.36
                }

                MouseArea {
                    id: area

                    anchors.fill: parent
                    onClicked: root.press(entry.modelData)
                }
            }

            Label {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: entry.armed ? Tr.t("Once more") : root.looks[entry.modelData][1]
                color: entry.armed ? Theme.error : Theme.textDim
                font.pixelSize: 12
                font.weight: Font.Medium
                elide: Text.ElideRight
            }
        }
    }
}
