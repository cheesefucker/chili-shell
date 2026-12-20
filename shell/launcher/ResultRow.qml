import QtQuick
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.services

// Something that was found. The chosen one leans out of the list.
Item {
    id: root

    required property var modelData
    required property int index
    property bool selected: false
    signal opened
    signal hovered

    implicitHeight: 60

    Spring {
        id: out

        target: area.pressed ? -0.4 : root.selected ? 1 : 0
        stiffness: 380
        damping: 17
    }

    Rectangle {
        id: plate

        x: 12 + out.value * 6
        anchors.verticalCenter: parent.verticalCenter
        width: 42
        height: 42
        radius: 14
        scale: 1 + out.value * 0.08
        rotation: out.velocity * 0.6
        color: Theme.mix(Theme.surfaceContainerHigh, Theme.surfaceContainerHighest, Math.max(0, Math.min(1, out.value)))

        IconImage {
            anchors.centerIn: parent
            visible: !!root.modelData.image
            implicitSize: 30
            source: root.modelData.image ?? ""
            asynchronous: true
        }

        ClippingRectangle {
            anchors.fill: parent
            visible: !!root.modelData.picture
            radius: parent.radius
            color: "transparent"

            Image {
                anchors.fill: parent
                source: root.modelData.picture ?? ""
                sourceSize: Qt.size(84, 84)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }

        Icon {
            anchors.centerIn: parent
            visible: !root.modelData.image && !root.modelData.picture
            text: root.modelData.icon
            filled: root.selected
            color: Theme.primary
            font.pixelSize: 22
        }
    }

    Column {
        anchors {
            left: parent.left
            leftMargin: 70 + out.value * 6
            right: mark.left
            rightMargin: 14
            verticalCenter: parent.verticalCenter
        }
        spacing: 3

        Label {
            width: parent.width
            text: root.modelData.title
            textFormat: Text.PlainText
            font.pixelSize: 16
            font.weight: root.selected ? Font.Bold : Font.Medium
            elide: Text.ElideRight
            maximumLineCount: 1
        }

        Label {
            width: parent.width
            visible: text !== ""
            text: root.modelData.detail ?? ""
            textFormat: Text.PlainText
            color: Theme.textDim
            font.pixelSize: 13
            elide: Text.ElideRight
            maximumLineCount: 1
        }
    }

    Label {
        id: mark

        anchors {
            right: parent.right
            rightMargin: 18
            verticalCenter: parent.verticalCenter
        }
        text: root.modelData.tag || (root.selected ? "//" : "")
        color: root.selected ? Theme.primary : Theme.textDim
        font.pixelSize: 13
        font.weight: Font.Bold
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onPositionChanged: root.hovered()
        onClicked: root.opened()
    }
}
