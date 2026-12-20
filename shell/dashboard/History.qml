import QtQuick
import QtQuick.Layouts
import qs.services

// The latest values as columns, the newest at the right.
Item {
    id: root

    property var values: []
    required property int length
    // What fills the height, if the values are lower.
    property real floor: 1
    readonly property real peak: Math.max(floor, ...values)

    Layout.fillWidth: true
    implicitHeight: 56

    Repeater {
        model: root.length

        Rectangle {
            required property int index
            readonly property real value: root.values[index - root.length + root.values.length] ?? 0

            width: root.width / root.length - 2
            height: Math.max(3, root.height * value / root.peak)
            x: index * root.width / root.length + 1
            y: root.height - height
            radius: Math.min(width, height) / 2
            color: value > 0 ? Theme.primary : Theme.surfaceContainerHighest
        }
    }
}
