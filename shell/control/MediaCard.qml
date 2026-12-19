import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import Quickshell.Services.Mpris
import Quickshell.Widgets
import qs.components
import qs.services

Rectangle {
    id: root

    readonly property MprisPlayer player: Players.active
    readonly property color ink: Theme.primaryContainerText
    readonly property real progress: player?.lengthSupported && player.length > 0 ? Math.min(1, player.position / player.length) : 0

    visible: player !== null
    implicitHeight: 112
    radius: 24
    color: Theme.primaryContainer

    // Opens the player itself.
    MouseArea {
        anchors.fill: parent
        enabled: !Session.locked && (root.player?.canRaise ?? false)
        onClicked: {
            Panels.close();
            root.player.raise();
        }
    }

    // The position is not announced by the players.
    Timer {
        interval: 1000
        repeat: true
        running: root.visible && (root.player?.isPlaying ?? false)
        onTriggered: root.player.positionChanged()
    }

    RowLayout {
        anchors {
            fill: parent
            margins: 18
        }
        spacing: 16

        ClippingRectangle {
            implicitWidth: 76
            implicitHeight: 76
            radius: 20
            color: Theme.surfaceContainerHigh

            Icon {
                anchors.centerIn: parent
                text: "music_note"
                color: Theme.primary
                font.pixelSize: 32
            }

            Image {
                anchors.fill: parent
                source: root.player?.trackArtUrl ?? ""
                sourceSize: Qt.size(152, 152)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3

            Label {
                Layout.fillWidth: true
                text: root.player?.trackTitle || root.player?.identity || ""
                textFormat: Text.PlainText
                color: root.ink
                font.pixelSize: 16
                elide: Text.ElideRight
            }

            Label {
                Layout.fillWidth: true
                text: [root.player?.trackArtist, root.player?.identity].filter(Boolean).join(" · ")
                textFormat: Text.PlainText
                color: root.ink
                opacity: 0.8
                font.pixelSize: 13
                font.weight: Font.Normal
                elide: Text.ElideRight
            }

            Item {
                id: track

                Layout.fillWidth: true
                Layout.topMargin: 6
                implicitHeight: 14

                readonly property real done: width * root.progress

                Item {
                    width: track.done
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
                                    for (let x = 0; x <= track.width; x += 3)
                                        points.push(Qt.point(x, 7 + 3.5 * Math.sin(x / 5)));
                                    return points;
                                }
                            }
                        }
                    }
                }

                Rectangle {
                    x: track.done + 4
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
                    onClicked: event => root.player.position = root.player.length * Math.max(0, Math.min(1, (event.x - 6) / track.width))
                }
            }
        }

        IconButton {
            size: 36
            icon: "skip_previous"
            filled: true
            iconSize: 28
            ink: root.ink
            color: "transparent"
            enabled: root.player?.canGoPrevious ?? false
            onClicked: root.player.previous()
        }

        IconButton {
            size: 52
            radius: root.player?.isPlaying ? 18 : 26
            icon: root.player?.isPlaying ? "pause" : "play_arrow"
            filled: true
            iconSize: 28
            ink: Theme.primaryText
            color: Theme.primary
            onClicked: root.player.togglePlaying()
        }

        IconButton {
            size: 36
            icon: "skip_next"
            filled: true
            iconSize: 28
            ink: root.ink
            color: "transparent"
            enabled: root.player?.canGoNext ?? false
            onClicked: root.player.next()
        }
    }
}
