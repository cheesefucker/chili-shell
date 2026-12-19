import QtQuick
import QtQuick.Layouts
import Quickshell.Widgets
import qs.components
import qs.services

Rectangle {
    id: root

    required property var modelData
    required property int index
    property bool selected: false
    signal opened
    signal hovered

    implicitHeight: 64
    radius: 20
    color: selected ? Theme.secondaryContainer : "transparent"

    RowLayout {
        anchors {
            fill: parent
            leftMargin: 16
            rightMargin: 16
        }
        spacing: 16

        Rectangle {
            implicitWidth: 42
            implicitHeight: 42
            radius: 14
            color: Theme.surfaceContainerHigh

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

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3

            Label {
                Layout.fillWidth: true
                text: root.modelData.title
                textFormat: Text.PlainText
                font.pixelSize: 16
                elide: Text.ElideRight
                maximumLineCount: 1
            }

            Label {
                Layout.fillWidth: true
                visible: text !== ""
                text: root.modelData.detail ?? ""
                textFormat: Text.PlainText
                color: Theme.textDim
                font.pixelSize: 13
                font.weight: Font.Normal
                elide: Text.ElideRight
                maximumLineCount: 1
            }
        }

        Tag {
            visible: text !== ""
            text: root.modelData.tag
            active: root.selected
        }
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        onPositionChanged: root.hovered()
        onClicked: root.opened()
    }
}
