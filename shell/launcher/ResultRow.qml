import QtQuick
import qs.components
import qs.effects
import qs.services

// Something that was found.
Item {
    id: root

    property var entry: ({})
    required property int index
    property bool selected: false
    signal opened
    signal hovered

    // The keyboard has no press of its own.
    function hit(): void {
        press.hit();
    }

    implicitHeight: 58

    Item {
        id: face

        anchors.fill: parent

        Emblem {
            x: 12
            y: 13
            visible: !root.entry.picture
            image: root.entry.image ?? ""
            icon: root.entry.icon ?? ""
            ink: Theme.text
        }

        Image {
            id: picture

            x: 12
            y: 13
            width: 32
            height: 32
            source: root.entry.picture ?? ""
            sourceSize: Qt.size(64, 64)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
        }

        Column {
            anchors {
                left: parent.left
                leftMargin: 58
                right: mark.left
                rightMargin: 12
                verticalCenter: parent.verticalCenter
            }

            Label {
                width: parent.width
                text: root.entry.title ?? ""
                textFormat: Text.PlainText
                color: Theme.text
                elide: Text.ElideRight
                maximumLineCount: 1
            }

            Label {
                width: parent.width
                visible: text !== ""
                text: root.entry.detail ?? ""
                textFormat: Text.PlainText
                color: root.selected ? Theme.text : Theme.dull
                elide: Text.ElideRight
                maximumLineCount: 1
            }
        }

        Label {
            id: mark

            anchors {
                right: parent.right
                rightMargin: 14
                verticalCenter: parent.verticalCenter
            }
            text: root.entry.tag ?? ""
            color: root.selected ? Theme.text : Theme.dull
        }
    }

    Press {
        id: press

        target: face
        down: area.pressed
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onPositionChanged: root.hovered()
        onClicked: root.opened()
    }
}
