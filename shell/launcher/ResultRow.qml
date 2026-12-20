import QtQuick
import qs.components
import qs.effects
import qs.services

// Something that was found.
Item {
    id: root

    required property var modelData
    required property int index
    property bool selected: false
    signal opened
    signal hovered

    implicitHeight: 58

    Emblem {
        x: 12
        y: 13
        visible: !root.modelData.picture
        image: root.modelData.image ?? ""
        icon: root.modelData.icon
        ink: Theme.text
    }

    Image {
        id: picture

        x: 12
        y: 13
        width: 32
        height: 32
        source: root.modelData.picture ?? ""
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
            text: root.modelData.title
            textFormat: Text.PlainText
            color: Theme.text
            elide: Text.ElideRight
            maximumLineCount: 1
        }

        Label {
            width: parent.width
            visible: text !== ""
            text: root.modelData.detail ?? ""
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
        text: root.modelData.tag ?? ""
        color: root.selected ? Theme.text : Theme.dull
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onPositionChanged: root.hovered()
        onClicked: root.opened()
    }
}
