import QtQuick
import qs.effects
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
    highlightFollowsCurrentItem: false

    highlight: Rectangle {
        x: across.value
        y: down.value
        width: root.cellWidth
        height: root.cellHeight
        radius: 18
        color: Theme.primary

        Spring {
            id: across

            target: root.currentItem?.x ?? 0
            stiffness: 420
            damping: 26
            precision: 0.05
        }

        Spring {
            id: down

            target: root.currentItem?.y ?? 0
            stiffness: 420
            damping: 26
            precision: 0.05
        }
    }

    delegate: Item {
        id: tile

        required property var modelData
        required property int index

        width: root.cellWidth
        height: root.cellHeight

        Text {
            anchors.centerIn: parent
            text: tile.modelData.title
            font.pixelSize: root.cell * 0.5
            scale: size.value
            rotation: size.velocity * 4

            Spring {
                id: size

                target: area.pressed ? 0.8 : tile.index === root.currentIndex ? 1.2 : 1
                stiffness: 380
                damping: 13
            }
        }

        MouseArea {
            id: area

            anchors.fill: parent
            hoverEnabled: true
            onPositionChanged: root.currentIndex = tile.index
            onClicked: root.opened(tile.modelData)
        }
    }
}
