import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.notifications
import qs.services

// Notifications that were not closed, each one by itself.
Part {
    id: root

    Surface {
        id: head

        width: parent.width
        height: 48
        radius: 24

        Label {
            x: 20
            height: parent.height
            text: Notifications.count > 0 ? Tr.t("Notifications") : `// ${Tr.t("No notifications")}`
            color: Notifications.count > 0 ? Theme.text : Theme.textDim
            font.pixelSize: 16
        }

        Button {
            anchors {
                right: count.left
                rightMargin: 14
                verticalCenter: parent.verticalCenter
            }
            visible: Notifications.count > 0
            implicitHeight: 32
            text: Tr.t("Clear")
            font.pixelSize: 13
            onClicked: Notifications.dismissAll()
        }

        Digits {
            id: count

            x: parent.width - 20 - width
            y: 11
            visible: Notifications.count > 0
            waves: root.waves
            text: Math.min(99, Notifications.count)
        }
    }

    ListView {
        id: list

        // Shadows and flying cards need some room at the sides.
        x: -14
        y: 58
        width: parent.width + 28
        height: parent.height - y
        leftMargin: 14
        rightMargin: 14
        topMargin: 2
        bottomMargin: 20
        clip: contentHeight > height
        spacing: 10
        boundsBehavior: Flickable.DragOverBounds
        model: ScriptModel {
            values: Notifications.all
        }
        delegate: NotificationCard {
            required property var modelData
            required property int index

            notification: modelData
            width: list.width - 28
            delay: Math.min(6, index) * 60
            expanded: true
        }

        displaced: Transition {
            Motion {
                property: "y"
            }
        }
    }
}
