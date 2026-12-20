import QtQuick
import qs.components
import qs.effects
import qs.services

// Something that was found. The chosen one moves aside.
Item {
    id: root

    required property var modelData
    required property int index
    property bool selected: false
    readonly property color ink: selected ? Theme.surface : Theme.text
    readonly property real lean: Math.round(out.value * 4) * 2
    signal opened
    signal hovered

    implicitHeight: 50

    Spring {
        id: out

        target: area.pressed ? -0.4 : root.selected ? 1 : 0
        stiffness: 420
        damping: 18
    }

    Rectangle {
        x: 10 + root.lean
        y: 7
        width: 36
        height: 36
        color: Theme.surface
        visible: root.selected
    }

    Emblem {
        x: 12 + root.lean
        y: 9
        visible: !root.modelData.picture
        image: root.modelData.image ?? ""
        icon: root.modelData.icon
        ink: root.selected ? Theme.accent : Theme.textDim
    }

    Image {
        id: picture

        x: 12 + root.lean
        y: 9
        width: 32
        height: 32
        source: root.modelData.picture ?? ""
        sourceSize: Qt.size(64, 64)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
    }

    Cover {
        anchors.fill: picture
        dot_: 1
        picture: picture
        visible: !!root.modelData.picture
    }

    Column {
        anchors {
            left: parent.left
            leftMargin: 58 + root.lean
            right: mark.left
            rightMargin: 12
            verticalCenter: parent.verticalCenter
        }

        Label {
            width: parent.width
            text: root.modelData.title
            textFormat: Text.PlainText
            color: root.ink
            elide: Text.ElideRight
            maximumLineCount: 1
        }

        Label {
            width: parent.width
            visible: text !== ""
            text: root.modelData.detail ?? ""
            textFormat: Text.PlainText
            prose: true
            color: root.selected ? Theme.low : Theme.textDim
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
        color: root.selected ? Theme.low : Theme.textDim
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onPositionChanged: root.hovered()
        onClicked: root.opened()
    }
}
