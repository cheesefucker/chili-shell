import QtQuick
import qs.services

// A plane of one colour that lets a share of what is under it through.
Rectangle {
    property color fill: Theme.text
    property real level: 0.5

    radius: Theme.radius
    color: Qt.alpha(fill, Math.max(0, Math.min(1, level)))
}
