import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.notifications
import qs.services

// Notifications that were not closed.
Part {
    id: root

    title: Notifications.silent ? "Notifications, silent" : "Notifications"
    wanted: Notifications.count === 0 ? 44 : list.contentHeight + 8
    actions: Notifications.count > 0 ? 38 : 0

    Words {
        x: 14
        height: parent.height
        visible: Notifications.count === 0
        text: "Nothing new"
        color: Theme.textDim
    }

    IconButton {
        x: parent.width - width - 40
        y: -25
        size: 20
        width: 30
        backed: true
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
        height: parent.height - 6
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
