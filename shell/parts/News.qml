import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.notifications
import qs.services

// Notifications that were not closed.
Part {
    id: root

    icon: Notifications.silent ? "notifications_off" : "notifications"
    room: Notifications.count > 0 ? 40 : 0
    wanted: Math.max(34, list.contentHeight + 4)

    IconButton {
        x: parent.width - width - 32
        y: -27
        size: 26
        width: 34
        visible: Notifications.count > 0
        icon: "delete"
        onClicked: {
            root.waves?.tear(1);
            Notifications.dismissAll();
        }
    }

    // Nothing but a quiet line.
    Meter {
        x: 14
        y: 9
        width: parent.width - 30
        height: 14
        visible: Notifications.count === 0
        dim: Theme.low
    }

    ListView {
        id: list

        x: 2
        width: parent.width - 4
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
