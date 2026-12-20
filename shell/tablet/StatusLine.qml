import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.effects
import qs.gestures
import qs.services

// The time and the state of the system. A tap or a pull brings the shade.
Item {
    id: root

    required property ShellScreen screen

    clip: true

    Tube {
        anchors.fill: parent
        margin: 0
        // It is there all day, so it does not move by itself.
        alive: false

        Rectangle {
            anchors.fill: parent
            color: Theme.surface
        }

        Edge {
            anchors.fill: parent
            screen: root.screen
            panel: "shade"
            direction: Qt.vector2d(0, 1)
            reach: root.screen.height * 0.8
            tappable: true
        }

        RowLayout {
            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
                leftMargin: 24
                rightMargin: 24
            }
            height: Theme.statusHeight
            spacing: 16

            Words {
                text: `${Time.hours}:${Time.minutes}`
                font.pixelSize: 20
            }

            Label {
                Layout.fillWidth: true
                text: Time.longDate
                color: Theme.textDim
            }

            IconButton {
                size: Theme.statusHeight
                visible: Daemon.penUsed
                icon: "stylus"
                onClicked: Panels.toggle("pen")
            }

            IconButton {
                size: Theme.statusHeight
                icon: "keyboard"
                active: Daemon.keyboardVisible
                onClicked: Daemon.send({
                    cmd: "keyboard",
                    keyboard: "toggle"
                })
            }

            Icon {
                visible: Notifications.silent || Notifications.count > 0
                text: Notifications.silent ? "notifications_off" : "notifications"
            }

            Icon {
                text: SystemStatus.networkIcon
            }

            Icon {
                visible: SystemStatus.hasBluetooth
                text: SystemStatus.bluetoothIcon
            }

            Icon {
                visible: SystemStatus.sink !== null
                text: SystemStatus.volumeIcon
            }

            Icon {
                visible: SystemStatus.hasBattery
                text: SystemStatus.batteryIcon
                color: SystemStatus.batteryLow ? Theme.error : Theme.text
            }

            Words {
                visible: SystemStatus.hasBattery
                text: `${SystemStatus.batteryPercent}%`
                color: SystemStatus.batteryLow ? Theme.error : Theme.text
            }
        }
    }
}
