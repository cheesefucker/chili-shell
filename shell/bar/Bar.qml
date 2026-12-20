import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Services.SystemTray
import qs.components
import qs.services

Item {
    id: root

    required property ShellScreen screen
    required property TrayMenu menu

    width: Theme.barWidth

    ColumnLayout {
        anchors {
            fill: parent
            topMargin: 12
            bottomMargin: 12
            leftMargin: 8
            rightMargin: 8
        }
        spacing: 10

        Group {
            padding: 8
            interactive: true
            onClicked: Panels.toggle("launcher")

            Logo {
                Layout.alignment: Qt.AlignHCenter
            }
        }

        Workspaces {
            screen: root.screen
        }

        Item {
            Layout.fillHeight: true
        }

        Group {
            visible: SystemTray.items.values.length > 0

            HoverHandler {
                onHoveredChanged: root.menu.trayHovered = hovered
            }

            Repeater {
                model: SystemTray.items

                TrayItem {
                    menu: root.menu
                }
            }
        }

        Group {
            spacing: 0

            Label {
                Layout.alignment: Qt.AlignHCenter
                text: Time.hours
                color: Theme.primary
                font.family: Daemon.monoFont
                font.pixelSize: 17
                font.weight: Font.Bold
            }

            Label {
                Layout.alignment: Qt.AlignHCenter
                text: Time.minutes
                color: Theme.primary
                font.family: Daemon.monoFont
                font.pixelSize: 17
                font.weight: Font.Bold
            }

            Label {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 4
                text: Time.shortDate
                color: Theme.textDim
                font.pixelSize: 10
                font.weight: Font.Medium
            }
        }

        Group {
            interactive: true
            onClicked: Panels.toggle("control")

            Label {
                Layout.alignment: Qt.AlignHCenter
                visible: text !== ""
                text: KeyboardLayout.layout
                font.pixelSize: 13
            }

            Icon {
                Layout.alignment: Qt.AlignHCenter
                visible: Notifications.silent || Notifications.count > 0
                text: Notifications.silent ? "notifications_off" : "notifications"
            }

            Icon {
                Layout.alignment: Qt.AlignHCenter
                text: SystemStatus.networkIcon
            }

            Icon {
                Layout.alignment: Qt.AlignHCenter
                visible: SystemStatus.hasBluetooth
                text: SystemStatus.bluetoothIcon
            }

            Icon {
                Layout.alignment: Qt.AlignHCenter
                visible: SystemStatus.sink !== null
                text: SystemStatus.volumeIcon
            }

            Icon {
                Layout.alignment: Qt.AlignHCenter
                visible: SystemStatus.hasBattery
                text: SystemStatus.batteryIcon
                filled: true
                color: SystemStatus.batteryLow ? Theme.error : Theme.text
            }
        }
    }
}
