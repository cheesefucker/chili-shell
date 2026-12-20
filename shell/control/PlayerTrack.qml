import QtQuick
import QtQuick.Shapes
import Quickshell.Services.Mpris

// The position in the track: a wave for what has been played, and a line for the rest.
Item {
    id: root

    property MprisPlayer player: null
    property color ink
    readonly property real progress: player?.lengthSupported && player.length > 0 ? Math.min(1, player.position / player.length) : 0
    readonly property real done: width * progress

    implicitHeight: 14

    // The position is not announced by the players.
    Timer {
        interval: 1000
        repeat: true
        running: root.visible && (root.player?.isPlaying ?? false)
        onTriggered: root.player.positionChanged()
    }

    Item {
        width: root.done
        height: parent.height
        clip: true

        Shape {
            ShapePath {
                strokeColor: root.ink
                strokeWidth: 3
                fillColor: "transparent"

                PathPolyline {
                    path: {
                        const points = [];
                        for (let x = 0; x <= root.width; x += 3)
                            points.push(Qt.point(x, 7 + 3.5 * Math.sin(x / 5)));
                        return points;
                    }
                }
            }
        }
    }

    Rectangle {
        x: root.done + 4
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, parent.width - x)
        height: 3
        radius: 1.5
        color: root.ink
        opacity: 0.3
    }

    MouseArea {
        anchors.fill: parent
        anchors.margins: -6
        enabled: root.player?.canSeek ?? false
        onClicked: event => root.player.position = root.player.length * Math.max(0, Math.min(1, (event.x - 6) / root.width))
    }
}
