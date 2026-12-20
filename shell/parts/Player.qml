import QtQuick
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import qs.components
import qs.effects
import qs.services

// What plays now. The position is a wave that can be dragged.
Part {
    id: root

    icon: "music_note"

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

    onTrackChanged: {
        arrive.jump(0);
        waves?.spawn(0, 60, 1, null);
        waves?.tear(0.8);
    }

    // The position is not announced by the players.
    Timer {
        interval: 1000
        repeat: true
        triggeredOnStart: true
        running: root.playing
        onTriggered: root.player.positionChanged()
    }

    FrameAnimation {
        id: clock

        property real time: 0

        running: root.playing || beat.value > 0.01
        onTriggered: time += Math.min(0.034, frameTime)
    }

    Spring {
        id: beat

        target: root.playing ? 1 : 0
        stiffness: 90
        damping: 12
    }

    Spring {
        id: place

        target: root.sought >= 0 ? root.sought : root.finite ? Players.progress : 0
        stiffness: 260
        damping: 21
        precision: 0.0005
    }

    Spring {
        id: arrive

        target: 1
        stiffness: 60
        damping: 12
    }

    // How loud it is now.
    PwNodePeakMonitor {
        id: ear

        node: SystemStatus.sink
        enabled: root.playing && root.visible
    }

    Spring {
        id: loud

        target: root.playing ? Math.min(1.2, Math.pow(ear.peak, 0.6) * 1.2) : 0
        stiffness: 420
        damping: 26
        precision: 0.01
    }

    Item {
        id: cover

        x: 14
        y: 14
        width: 116
        height: 116

        Image {
            id: art

            anchors.fill: parent
            source: root.player?.trackArtUrl ?? ""
            sourceSize: Qt.size(232, 232)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            visible: status === Image.Ready
        }

        Cover {
            anchors.fill: parent
            picture: art
            visible: art.visible
        }

        Tone {
            anchors.fill: parent
            level: 0.25
            fill: Theme.textDim
            visible: !art.visible

            Icon {
                anchors.centerIn: parent
                text: "album"
                zoom: 3
            }
        }

        Corners {}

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
        x: 146
        y: 12
        width: parent.width - x - 14
        text: root.player === null ? "Nothing is playing" : root.track || root.player.identity
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }

    Label {
        x: 146
        y: 36
        width: parent.width - x - 14
        text: root.player?.trackArtist ?? ""
        textFormat: Text.PlainText
        color: Theme.textDim
        elide: Text.ElideRight
    }

    // With several players it chooses between them.
    Label {
        readonly property var others: Players.all.length > 1 ? Players.all : []

        x: 146
        y: 60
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

    Marks {
        readonly property real power: Math.max(0, loud.value)
        readonly property real time: clock.time
        readonly property real count: 22

        x: 146
        y: 86
        width: 264
        height: 44
        shader: "bands"
    }

    Marks {
        id: field

        readonly property real level: Math.max(0, Math.min(1, place.value))
        readonly property real grab: grip.strength
        readonly property real beat: Math.max(0, beat.value)
        readonly property real time: clock.time
        // Every track has a wave of its own.
        readonly property real seed_: {
            let sum = 0;
            for (const letter of root.track)
                sum = (sum * 31 + letter.charCodeAt(0)) % 997;
            return sum / 99.7;
        }
        readonly property real arrive: arrive.value

        x: 14
        y: 142
        width: 396
        height: 56
        shader: "track"
    }

    Grip {
        id: grip

        anchors.fill: field
        anchors.leftMargin: -14
        anchors.rightMargin: -14
        margin: 14
        enabled: root.finite && (root.player?.canSeek ?? false)
        onMoved: part => {
            root.sought = Math.max(0, Math.min(1, part));
            root.waves?.tear(0.2);
        }
        onDropped: {
            if (root.sought >= 0)
                root.player.position = root.sought * root.player.length;
            root.sought = -1;
        }
        onTurned: step => root.player.position = Math.max(0, Math.min(root.player.length - 1, root.player.position + step * 5))
    }

    Label {
        x: 14
        y: 202
        visible: root.player !== null
        text: root.time(root.sought >= 0 ? root.sought * root.player.length : root.player?.position ?? 0)
    }

    Label {
        x: parent.width - 14 - width
        y: 202
        visible: root.finite
        text: root.time(root.player?.length ?? 0)
        color: Theme.textDim
    }

    Row {
        x: 14
        y: 230
        spacing: 12

        Key {
            width: 52
            icon: "shuffle"
            enabled: root.player?.shuffleSupported ?? false
            active: root.player?.shuffle ?? false
            tone: Theme.accent
            onClicked: root.player.shuffle = !root.player.shuffle
        }
        Key {
            width: 76
            icon: "skip_previous"
            enabled: root.player?.canGoPrevious ?? false
            onClicked: root.player.previous()
        }
        Key {
            width: 88
            icon: root.player?.isPlaying ? "pause" : "play"
            active: true
            enabled: root.player?.canTogglePlaying ?? false
            onClicked: {
                root.waves?.spawn(200, 244, 1, null);
                root.player.togglePlaying();
            }
        }
        Key {
            width: 76
            icon: "skip_next"
            enabled: root.player?.canGoNext ?? false
            onClicked: root.player.next()
        }
        Key {
            width: 52
            icon: root.player?.loopState === MprisLoopState.Track ? "repeat_one" : "repeat"
            enabled: root.player?.loopSupported ?? false
            active: enabled && root.player.loopState !== MprisLoopState.None
            tone: Theme.accent
            onClicked: {
                const order = [MprisLoopState.None, MprisLoopState.Playlist, MprisLoopState.Track];
                root.player.loopState = order[(order.indexOf(root.player.loopState) + 1) % order.length];
            }
        }
    }

    component Key: Button {
        height: 30
    }
}
