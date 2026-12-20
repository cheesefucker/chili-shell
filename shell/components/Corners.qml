import QtQuick
import qs.services

// Brackets around a picture.
Repeater {
    model: 8

    Rectangle {
        required property int index
        readonly property bool far: index % 2 === 1
        readonly property bool below: index % 4 > 1
        readonly property bool upright: index > 3

        x: far ? parent.width + 4 - width : -4
        y: below ? parent.height + 4 - height : -4
        width: upright ? 2 : 14
        height: upright ? 14 : 2
        color: Theme.text
    }
}
