import QtQuick
import QtQuick.Effects
import qs.services

// The plate of everything that floats over the windows.
Rectangle {
    id: root

    property bool raised: true

    radius: 26
    color: Theme.surface
    border.width: 1
    border.color: Theme.ring

    RectangularShadow {
        z: -1
        visible: root.raised
        anchors.fill: parent
        radius: root.radius
        offset.y: 10
        blur: 26
        color: "#4d000000"
    }
}
