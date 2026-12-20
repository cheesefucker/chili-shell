import QtQuick
import qs.services

// What is behind everything: the picture of the user, and the graphs over it.
Item {
    id: root

    property bool alive: false
    property point hand: Qt.point(-9999, -9999)

    // Turns the graph into another one.
    function change(): void {
        graph.item?.change();
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.surface
    }

    Picture {
        anchors.fill: parent
        path: Daemon.wallpaper
    }

    Loader {
        id: graph

        anchors.fill: parent
        active: Look.graph
        sourceComponent: Graph {
            alive: root.alive
            hand: root.hand
        }
    }
}
