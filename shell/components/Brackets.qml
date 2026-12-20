import QtQuick
import qs.services

// The corners of a target that was found.
Repeater {
    id: root

    property color tone: Theme.text
    property real out: 4
    property real length: 12
    property real thick: 2

    model: 8

    Rectangle {
        required property int index
        readonly property bool far: index % 2 === 1
        readonly property bool below: index % 4 > 1
        readonly property bool upright: index > 3

        x: far ? parent.width + root.out - width : -root.out
        y: below ? parent.height + root.out - height : -root.out
        width: upright ? root.thick : root.length
        height: upright ? root.length : root.thick
        color: root.tone
    }
}
