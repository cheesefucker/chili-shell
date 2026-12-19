import QtQuick
import qs.services

Rectangle {
    id: root

    property alias text: label.text
    property alias size: label.font.pixelSize
    property bool active: false
    property bool interactive: false
    signal clicked

    implicitWidth: label.implicitWidth + 2 * size
    implicitHeight: label.implicitHeight + size
    radius: height / 2
    color: active ? Theme.primary : Theme.surfaceContainerHighest

    Label {
        id: label

        anchors.centerIn: parent
        color: root.active ? Theme.primaryText : Theme.textDim
        font.pixelSize: 12
        font.weight: Font.Medium
    }

    MouseArea {
        anchors.fill: parent
        enabled: root.interactive
        onClicked: root.clicked()
    }
}
