import QtQuick
import qs.components
import qs.services

GridView {
    id: root

    property real cell: 56
    signal opened(var item)

    readonly property int columns: Math.max(1, Math.floor(width / cell))

    cellWidth: width / columns
    cellHeight: cell
    clip: true
    boundsBehavior: Flickable.StopAtBounds

    delegate: Rectangle {
        id: tile

        required property var modelData
        required property int index

        width: root.cellWidth
        height: root.cellHeight
        radius: 18
        color: index === root.currentIndex ? Theme.secondaryContainer : "transparent"

        Text {
            anchors.centerIn: parent
            text: tile.modelData.title
            font.pixelSize: root.cell * 0.55
        }

        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            onPositionChanged: root.currentIndex = tile.index
            onClicked: root.opened(tile.modelData)
        }
    }
}
