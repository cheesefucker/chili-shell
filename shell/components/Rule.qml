import QtQuick
import qs.services

// A thin line between two parts of an instrument, with knots at its ends.
Rectangle {
    id: root

    readonly property bool upright: height > width

    width: 1
    height: 1
    color: Qt.darker(Theme.textDim, 1.3)

    Repeater {
        model: 2

        Rectangle {
            required property int index

            x: root.upright ? -1 : index * (root.width - 3)
            y: root.upright ? index * (root.height - 3) : -1
            width: 3
            height: 3
            color: Theme.text
        }
    }
}
