import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.notifications
import qs.services

// Notifications that were not closed.
Part {
    id: root

    busy: finger.active

    Words {
        id: name

        x: 18
        height: 50
        text: "Notifications"
    }

    Words {
        x: name.x + name.width + 10
        height: 50
        visible: Notifications.count > 0
        text: Notifications.count
        color: Theme.accent
    }

    Row {
        x: parent.width - width - 14
        y: 9
        spacing: 8

        Button {
            width: 46
            icon: Notifications.silent ? "notifications_off" : "notifications"
            active: Notifications.silent
            onClicked: Notifications.silent = !Notifications.silent
        }

        Button {
            enabled: Notifications.count > 0
            text: "Clear"
            onClicked: Notifications.dismissAll()
        }
    }

    Rule {
        y: 50
        width: parent.width
    }

    Column {
        y: 50 + (parent.height - 50 - height) / 2
        width: parent.width
        spacing: 12
        visible: Notifications.count === 0

        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            text: Notifications.silent ? "notifications_off" : "notifications"
            zoom: 2
            color: Theme.textDim
        }

        Words {
            anchors.horizontalCenter: parent.horizontalCenter
            text: Notifications.silent ? "Silent" : "Nothing new"
            color: Theme.textDim
        }
    }

    // The cards and the list go with the hand here, and not the whole popup.
    Item {
        anchors.fill: list
        z: 1

        PointHandler {
            id: finger

            enabled: Notifications.count > 0
        }
    }

    ListView {
        id: list

        x: 4
        y: 54
        width: parent.width - 8
        height: parent.height - y - 6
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
    }
}
