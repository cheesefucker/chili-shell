import QtQuick
import qs.services

// A dark glass for what is drawn by a beam.
Rectangle {
    default property alias content: inside.data

    radius: 9
    color: Qt.darker(Theme.surface, 1.8)
    border.width: 1
    border.color: Theme.edge

    Item {
        id: inside

        anchors.fill: parent
        anchors.margins: 5
    }
}
