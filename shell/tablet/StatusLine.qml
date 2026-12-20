import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

Item {
    id: root

    clip: true

    MouseArea {
        anchors.fill: parent
        onClicked: Panels.toggle("control")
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

        Label {
            id: clock

            text: `${Time.hours}:${Time.minutes}`
            font.family: Daemon.monoFont
        }

        Label {
            Layout.fillWidth: true
            text: Time.longDate
            color: Theme.textDim

            MouseArea {
                x: -clock.width - 40
                width: parent.contentWidth - x + 16
                height: parent.height
                onClicked: Panels.toggle("dashboard")
            }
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
            filled: true
            color: SystemStatus.batteryLow ? Theme.error : Theme.text
        }

        Label {
            visible: SystemStatus.hasBattery
            text: `${SystemStatus.batteryPercent}%`
        }
    }
}
