import QtQuick
import qs.components
import qs.effects
import qs.services

// The list of what was found, with one plate that springs to the chosen row. Under the pointer
// it is there at once.
ListView {
    id: root

    signal opened(var item, bool alternative)

    boundsBehavior: Flickable.StopAtBounds
    highlightFollowsCurrentItem: false
    highlightMoveDuration: 0

    highlight: Rectangle {
        function land(): void {
            place.jump(place.target);
        }

        x: 2
        y: Math.round(place.value / 2) * 2
        width: root.width - 4
        height: root.currentItem?.height ?? 0
        radius: Theme.radius
        color: Theme.pick
        visible: root.count > 0

        Brackets {
            out: 0
        }

        Spring {
            id: place

            target: root.currentItem?.y ?? 0
            stiffness: 520
            damping: 44
            precision: 0.05
        }
    }

    delegate: ResultRow {
        width: root.width
        selected: ListView.isCurrentItem
        onHovered: {
            if (root.currentIndex === index)
                return;
            root.currentIndex = index;
            root.highlightItem?.land();
        }
        onOpened: root.opened(modelData, false)
    }
}
