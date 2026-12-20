import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.notifications
import qs.services

// Notifications that were not closed.
Part {
    id: root

    wanted: Notifications.count === 0 ? 44 : list.contentHeight + 58
    Words {
        x: 14
        height: parent.height
        visible: Notifications.count === 0
        text: Notifications.silent ? "Silent, nothing new" : "Nothing new"
        color: Theme.textDim
    }

    Button {
        x: 12
        y: parent.height - height - 12
        width: parent.width - 24
        visible: Notifications.count > 0
        text: "Clear"
        onClicked: Notifications.dismissAll()
    }

    ListView {
        id: list

        x: 4
        width: parent.width - 6
        y: 4
        height: parent.height - 56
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
