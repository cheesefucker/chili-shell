import QtQuick
import QtQuick.Layouts
import Quickshell.Services.Mpris
import Quickshell.Widgets
import qs.components
import qs.control
import qs.services

Item {
    id: root

    readonly property MprisPlayer player: Players.active

    function time(seconds: real): string {
        const total = Math.max(0, Math.floor(seconds));
        const minutes = Math.floor(total / 60) % 60;
        const tail = `${total % 60}`.padStart(2, "0");
        const hours = Math.floor(total / 3600);
        return hours > 0 ? `${hours}:${`${minutes}`.padStart(2, "0")}:${tail}` : `${minutes}:${tail}`;
    }

    implicitHeight: 280

    Column {
        anchors.centerIn: parent
        visible: root.player === null
        spacing: 12

        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "queue_music"
            color: Theme.primary
            font.pixelSize: 64
        }

        Label {
            text: Tr.t("Nothing is playing")
            color: Theme.textDim
            font.pixelSize: 17
        }
    }

    RowLayout {
        anchors.fill: parent
        visible: root.player !== null
        spacing: 28

        ClippingRectangle {
            implicitWidth: 280
            implicitHeight: 280
            radius: 32
            color: Theme.surfaceContainerHigh

            Icon {
                anchors.centerIn: parent
                text: "music_note"
                color: Theme.primary
                font.pixelSize: 96
            }

            Image {
                anchors.fill: parent
                source: root.player?.trackArtUrl ?? ""
                sourceSize: Qt.size(560, 560)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 6

            Flow {
                Layout.fillWidth: true
                visible: Players.all.length > 1
                spacing: 8

                Repeater {
                    model: Players.all

                    Tag {
                        required property MprisPlayer modelData

                        text: modelData.identity
                        active: modelData === root.player
                        interactive: true
                        onClicked: Players.picked = modelData
                    }
                }
            }

            Item {
                Layout.fillHeight: true
            }

            Line {
                text: root.player?.trackTitle || root.player?.identity || ""
                font.pixelSize: 24
            }

            Line {
                visible: text !== ""
                text: root.player?.trackArtist ?? ""
                color: Theme.primary
                font.pixelSize: 17
            }

            Line {
                visible: text !== ""
                text: root.player?.trackAlbum ?? ""
                color: Theme.textDim
                font.pixelSize: 14
                font.weight: Font.Normal
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 14
                spacing: 12

                Label {
                    text: root.time(root.player?.position ?? 0)
                    color: Theme.textDim
                    font.pixelSize: 13
                    font.features: ({
                            tnum: 1
                        })
                }

                PlayerTrack {
                    Layout.fillWidth: true
                    player: root.player
                    ink: Theme.primary
                }

                Label {
                    // A live stream has no length, or an absurd one.
                    visible: (root.player?.lengthSupported ?? false) && root.player.length < 360000
                    text: root.time(root.player?.length ?? 0)
                    color: Theme.textDim
                    font.pixelSize: 13
                }
            }

            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 10
                spacing: 12

                Switch {
                    icon: "shuffle"
                    enabled: root.player?.shuffleSupported ?? false
                    on: root.player?.shuffle ?? false
                    onClicked: root.player.shuffle = !root.player.shuffle
                }

                IconButton {
                    size: 56
                    icon: "skip_previous"
                    filled: true
                    iconSize: 30
                    enabled: root.player?.canGoPrevious ?? false
                    onClicked: root.player.previous()
                }

                IconButton {
                    size: 68
                    radius: root.player?.isPlaying ? 24 : 34
                    icon: root.player?.isPlaying ? "pause" : "play_arrow"
                    filled: true
                    iconSize: 36
                    color: Theme.primary
                    ink: Theme.primaryText
                    enabled: root.player?.canTogglePlaying ?? false
                    onClicked: root.player.togglePlaying()
                }

                IconButton {
                    size: 56
                    icon: "skip_next"
                    filled: true
                    iconSize: 30
                    enabled: root.player?.canGoNext ?? false
                    onClicked: root.player.next()
                }

                Switch {
                    icon: root.player?.loopState === MprisLoopState.Track ? "repeat_one" : "repeat"
                    enabled: root.player?.loopSupported ?? false
                    on: enabled && root.player.loopState !== MprisLoopState.None
                    onClicked: {
                        const order = [MprisLoopState.None, MprisLoopState.Playlist, MprisLoopState.Track];
                        root.player.loopState = order[(order.indexOf(root.player.loopState) + 1) % order.length];
                    }
                }
            }

            Item {
                Layout.fillHeight: true
            }
        }
    }

    component Line: Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }

    component Switch: IconButton {
        property bool on: false

        size: 48
        color: on ? Theme.secondaryContainer : "transparent"
        ink: on ? Theme.secondaryContainerText : Theme.textDim
    }
}
