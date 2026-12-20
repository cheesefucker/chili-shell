import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.notifications
import qs.services

// Notifications that were not closed.
Part {
    id: root

    title: Notifications.count === 0 ? "No notifications" : Notifications.silent ? "Notifications, silent" : "Notifications"
    wanted: list.contentHeight + 6

    IconButton {
        x: parent.width - width - 32
        y: -25
        size: 24
        width: 28
        ink: hovered ? Theme.text : Theme.surface
        visible: Notifications.count > 0
        icon: "delete"
        onClicked: {
            Notifications.dismissAll();
        }
    }

    ListView {
        id: list

        x: 4
        width: parent.width - 6
        height: parent.height - 2
        clip: true
        boundsBehavior: Flickable.DragOverBounds
        model: ScriptModel {
            values: Notifications.all
        }
        delegate: NotificationCard {
            required property var modelData
            required property int index

            notification: modelData
            width: list.width
            delay: Math.min(6, index) * 60
            expanded: true
            plain: true
            divided: index > 0
        }
        displaced: Transition {
            Motion {
                property: "y"
            }
        }
    }
}
