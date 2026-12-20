import QtQuick
import qs.effects
import qs.services

// The list of what was found, with one plate that springs to the chosen row.
ListView {
    id: root

    signal opened(var item, bool alternative)

    boundsBehavior: Flickable.StopAtBounds
    highlightFollowsCurrentItem: false
    highlightMoveDuration: 0

    highlight: Rectangle {
        // Thin while it runs.
        readonly property real thin: Math.min(10, Math.round(Math.abs(place.velocity) * 0.004)) * 2

        x: thin
        y: Math.round(place.value / 2) * 2
        width: root.width - 2 * thin
        height: root.currentItem?.height ?? 0
        color: Theme.text
        visible: root.count > 0

        Spring {
            id: place

            target: root.currentItem?.y ?? 0
            stiffness: 520
            damping: 32
            precision: 0.05
        }
    }

    delegate: ResultRow {
        width: root.width
        selected: ListView.isCurrentItem
        onHovered: root.currentIndex = index
        onOpened: root.opened(modelData, false)
    }
}
