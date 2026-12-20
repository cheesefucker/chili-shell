import QtQuick
import Quickshell.Services.Mpris
import qs.components
import qs.effects
import qs.services

// What plays now. The position can be dragged.
Part {
    id: root

    title: "Player"

    readonly property MprisPlayer player: Players.active
    readonly property bool playing: active && (player?.isPlaying ?? false)
    readonly property string track: player?.trackTitle ?? ""
    // A live stream has no length, or an absurd one.
    readonly property bool finite: (player?.lengthSupported ?? false) && player.length > 0 && player.length < 360000
    property real sought: -1
    // Something that is not seen does not move.
    property bool active: true

    function time(seconds: real): string {
        const total = Math.max(0, Math.floor(seconds));
        const minutes = Math.floor(total / 60) % 60;
        const tail = `${total % 60}`.padStart(2, "0");
        const hours = Math.floor(total / 3600);
        return hours > 0 ? `${hours}:${`${minutes}`.padStart(2, "0")}:${tail}` : `${minutes}:${tail}`;
    }

    onTrackChanged: waves?.tear(0.9)

    // The position is not announced by the players.
    Timer {
        interval: 1000
        repeat: true
        triggeredOnStart: true
        running: root.playing
        onTriggered: root.player.positionChanged()
    }

    Spring {
        id: place

        target: root.sought >= 0 ? root.sought : root.finite ? Players.progress : 0
        held: slider.pressed
        stiffness: 400
        damping: 40
        precision: 0.0005
    }

    Item {
        id: cover

        x: 8
        y: 8
        width: 84
        height: 84

        Image {
            id: art

            anchors.fill: parent
            source: root.player?.trackArtUrl ?? ""
            sourceSize: Qt.size(200, 200)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            visible: status === Image.Ready
        }


        Rectangle {
            anchors.fill: parent
            radius: Theme.radius
            color: Theme.field
            visible: !art.visible

            Icon {
                anchors.centerIn: parent
                text: "album"
                zoom: 2
                color: Theme.dull
            }
        }

        MouseArea {
            anchors.fill: parent
            enabled: !Session.locked && (root.player?.canRaise ?? false)
            onClicked: {
                Panels.close();
                root.player.raise();
            }
        }
    }

    Label {
        x: 104
        y: 12
        width: parent.width - x - 14
        text: root.player === null ? "Nothing is playing" : root.track || root.player.identity
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }

    Label {
        x: 104
        y: 34
        width: parent.width - x - 14
        text: root.player?.trackArtist ?? ""
        textFormat: Text.PlainText
        color: Theme.dull
        elide: Text.ElideRight
    }

    // With several players it chooses between them.
    Label {
        readonly property var others: Players.all.length > 1 ? Players.all : []

        x: 104
        y: 56
        visible: others.length > 0
        width: parent.width - x - 14
        text: `${root.player?.identity} ${others.indexOf(root.player) + 1}/${others.length}`
        textFormat: Text.PlainText
        color: Theme.accent
        elide: Text.ElideRight

        MouseArea {
            anchors.fill: parent
            anchors.margins: -4
            onClicked: Players.picked = parent.others[(parent.others.indexOf(root.player) + 1) % parent.others.length]
        }
    }

    Slider {
        id: slider

        x: 8
        y: 100
        width: parent.width - 16
        title: root.time(root.sought >= 0 ? root.sought * root.player.length : root.player?.position ?? 0)
        text: root.time(root.player?.length ?? 0)
        visible: root.finite
        enabled: root.player?.canSeek ?? false
        level: Math.max(0, Math.min(1, place.value))
        onMoved: part => root.sought = Math.max(0, Math.min(1, part))
        onDropped: {
            if (root.sought >= 0)
                root.player.position = root.sought * root.player.length;
            root.sought = -1;
        }
        onTurned: step => root.player.position = Math.max(0, Math.min(root.player.length - 1, root.player.position + step * 5))
    }

    Row {
        x: 8
        y: 134
        spacing: 4

        Key {
            width: 62
            icon: "shuffle"
            enabled: root.player?.shuffleSupported ?? false
            active: root.player?.shuffle ?? false
            onClicked: root.player.shuffle = !root.player.shuffle
        }
        Key {
            width: 82
            icon: "skip_previous"
            enabled: root.player?.canGoPrevious ?? false
            onClicked: root.player.previous()
        }
        Key {
            width: 104
            icon: root.player?.isPlaying ? "pause" : "play"
            active: true
            enabled: root.player?.canTogglePlaying ?? false
            onClicked: root.player.togglePlaying()
        }
        Key {
            width: 82
            icon: "skip_next"
            enabled: root.player?.canGoNext ?? false
            onClicked: root.player.next()
        }
        Key {
            width: 62
            icon: root.player?.loopState === MprisLoopState.Track ? "repeat_one" : "repeat"
            enabled: root.player?.loopSupported ?? false
            active: enabled && root.player.loopState !== MprisLoopState.None
            onClicked: {
                const order = [MprisLoopState.None, MprisLoopState.Playlist, MprisLoopState.Track];
                root.player.loopState = order[(order.indexOf(root.player.loopState) + 1) % order.length];
            }
        }
    }

    component Key: Button {
        height: 32
    }
}
