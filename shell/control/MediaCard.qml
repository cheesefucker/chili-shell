import QtQuick
import QtQuick.Layouts
import Quickshell.Services.Mpris
import Quickshell.Widgets
import qs.components
import qs.services

Rectangle {
    id: root

    readonly property MprisPlayer player: Players.active
    readonly property color ink: Theme.primaryContainerText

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

            PlayerTrack {
                Layout.fillWidth: true
                Layout.topMargin: 6
                player: root.player
                ink: root.ink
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
