import QtQuick
import qs.services

// The head of a popup: its icon on the tab, sometimes a name, and what it is closed with.
Item {
    id: root

    property string icon
    property string title
    property bool pinned: false
    default property alias content: extra.data
    readonly property real tab: title === "" ? 34 : 34 + label.implicitWidth + 8
    readonly property real gap: cross.width + extra.width + 8

    signal closed

    height: 28

    Icon {
        x: 8
        y: 2
        text: root.icon
        color: Theme.surface
    }

    Label {
        id: label

        x: 36
        y: 0
        height: 28
        text: root.title
        color: Theme.surface
    }

    Row {
        id: extra

        anchors.right: cross.left
        height: 26
    }

    Rectangle {
        id: cross

        anchors.right: parent.right
        anchors.rightMargin: 2
        y: 2
        width: 26
        height: 24
        color: area.containsMouse ? Theme.error : root.pinned ? Theme.accent : Theme.low

        Rectangle {
            anchors.centerIn: parent
            width: 8
            height: 8
            color: Theme.surface
            visible: root.pinned && !area.containsMouse
        }

        Label {
            anchors.centerIn: parent
            anchors.horizontalCenterOffset: 1
            visible: !root.pinned || area.containsMouse
            text: "×"
            color: area.containsMouse ? Theme.surface : Theme.text
        }

        MouseArea {
            id: area

            anchors.fill: parent
            hoverEnabled: true
            onClicked: root.closed()
        }
    }
}
