import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.services

ColumnLayout {
    id: root

    spacing: 10

    RowLayout {
        Layout.fillWidth: true

        Label {
            Layout.fillWidth: true
            text: Notifications.count > 0 ? Tr.t("Notifications") : Tr.t("No notifications")
            color: Notifications.count > 0 ? Theme.text : Theme.textDim
            font.pixelSize: 16
        }

        Tag {
            interactive: true
            visible: Notifications.count > 0
            implicitHeight: 40
            size: 13
            text: Tr.t("Clear")
            onClicked: Notifications.dismissAll()
        }
    }

    ListView {
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        spacing: 8
        boundsBehavior: Flickable.StopAtBounds
        model: ScriptModel {
            values: Notifications.all
        }
        delegate: NotificationCard {
            required property var modelData

            notification: modelData
            width: ListView.view.width
            expanded: true
        }

        displaced: Transition {
            Motion {
                property: "y"
            }
        }
    }
}
