import QtQuick
import Quickshell
import qs.effects

// The list of what was found, with one plate that springs to the chosen row. Under the pointer
// it is there at once.
ListView {
    id: root

    property var items: []
    signal opened(var item, bool alternative)

    // Rows stay while something else is typed, and only show something else.
    model: ScriptModel {
        values: root.items.map((item, index) => index)
    }

    boundsBehavior: Flickable.StopAtBounds
    highlightFollowsCurrentItem: false
    highlightMoveDuration: 0

    highlight: Charge {
        function land(): void {
            place.jump(place.target);
        }

        y: Math.round(place.value / 2) * 2
        width: root.width
        height: root.currentItem?.height ?? 0
        visible: root.count > 0

        Spring {
            id: place

            target: root.currentItem?.y ?? 0
            stiffness: 520
            damping: 44
            precision: 0.05
        }
    }

    delegate: ResultRow {
        entry: root.items[index] ?? {}
        width: root.width
        selected: ListView.isCurrentItem
        onHovered: {
            if (root.currentIndex === index)
                return;
            root.currentIndex = index;
            root.highlightItem?.land();
        }
        onOpened: root.opened(entry, false)
    }
}
