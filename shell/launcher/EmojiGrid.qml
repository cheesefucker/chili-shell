import QtQuick
import qs.effects
import qs.services

GridView {
    id: root

    property real cell: 52
    signal opened(var item)

    readonly property int columns: Math.max(1, Math.floor(width / cell))

    cellWidth: width / columns
    cellHeight: cell
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    highlightFollowsCurrentItem: false

    highlight: Rectangle {
        function land(): void {
            across.jump(across.target);
            down.jump(down.target);
        }

        x: Math.round(across.value / 2) * 2
        y: Math.round(down.value / 2) * 2
        width: root.cellWidth
        height: root.cellHeight
        radius: Theme.radius
        color: Theme.pick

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
            scale: size.value * (tile.index === root.currentIndex ? 1.2 : 1)

            Spring {
                id: size

                target: area.pressed ? 0.7 : 1
                stiffness: 380
                damping: 13
            }
        }

        MouseArea {
            id: area

            anchors.fill: parent
            hoverEnabled: true
            onPositionChanged: {
                if (root.currentIndex === tile.index)
                    return;
                root.currentIndex = tile.index;
                root.highlightItem?.land();
            }
            onClicked: root.opened(tile.modelData)
        }
    }
}
