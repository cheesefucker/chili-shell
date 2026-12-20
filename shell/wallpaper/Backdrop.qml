import QtQuick
import qs.services

// What is behind everything: the picture of the user, and the frames around what is on it.
Item {
    id: root

    property bool alive: false
    property point hand: Qt.point(-9999, -9999)

    // Looks for other things.
    function change(): void {
        vision.item?.change();
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.surface
    }

    Picture {
        id: photo

        anchors.fill: parent
        path: Daemon.wallpaper
    }

    Loader {
        id: vision

        anchors.fill: parent
        active: Look.vision
        sourceComponent: Vision {
            picture: photo
            alive: root.alive
            hand: root.hand
        }
    }
}
