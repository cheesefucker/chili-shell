import QtQuick
import qs.effects
import qs.services

// The list of what was found, with one plate that springs to the chosen row.
ListView {
    id: root

    signal opened(var item, bool alternative)

    boundsBehavior: Flickable.StopAtBounds
    spacing: 4
    highlightFollowsCurrentItem: false
    highlightMoveDuration: 0

    highlight: Rectangle {
        width: root.width
        height: (root.currentItem?.height ?? 0) + Math.min(10, Math.abs(place.velocity) * 0.01)
        y: place.value
        radius: 20
        color: Theme.surfaceContainerHigh
        visible: root.count > 0

        Spring {
            id: place

            target: root.currentItem?.y ?? 0
            stiffness: 420
            damping: 26
            precision: 0.05
        }

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 4
            height: 22 + Math.min(24, Math.abs(place.velocity) * 0.03)
            radius: 2
            color: Theme.primary
        }
    }

    delegate: ResultRow {
        width: root.width
        selected: ListView.isCurrentItem
        onHovered: root.currentIndex = index
        onOpened: root.opened(modelData, false)
    }
}
