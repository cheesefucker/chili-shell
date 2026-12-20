import QtQuick
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import qs.components
import qs.effects
import qs.services

// What plays now. The position is a wave that can be dragged.
Part {
    id: root

    readonly property MprisPlayer player: Players.active
    readonly property bool playing: active && (player?.isPlaying ?? false)
    readonly property string track: player?.trackTitle ?? ""
    // A live stream has no length, or an absurd one.
    readonly property bool finite: (player?.lengthSupported ?? false) && player.length > 0 && player.length < 360000
    property real sought: -1
    // Something that is not seen does not move.
    property bool active: true

    function time_(seconds: real): string {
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
        damping: 34
        precision: 0.01
    }

    Spring {
        id: place

        target: root.sought >= 0 ? root.sought : root.finite ? Players.progress : 0
        held: grip.held
        stiffness: 400
        damping: 40
        precision: 0.0005
    }

    Item {
        id: cover

        x: 18
        y: 18
        width: 145
        height: 145

        Image {
            id: art

            anchors.fill: parent
            source: root.player?.trackArtUrl ?? ""
            sourceSize: Qt.size(290, 290)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            visible: false
        }

        ShaderEffectSource {
            id: picture

            sourceItem: art
            visible: false
        }

        Marks {
            readonly property ShaderEffectSource source: picture
            readonly property real time: (root.playing ? root.quick : root.time)
            readonly property real beat: Math.max(0, Math.min(1, loud.value))

            anchors.fill: parent
            shader: "melt"
            visible: art.status === Image.Ready
        }

        Scope {
            anchors.fill: parent
            time: (root.playing ? root.quick : root.time) * 0.6
            look: 1
            part: 0.1
            visible: art.status !== Image.Ready
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: -4
            radius: 14
            color: "transparent"
            border.width: 1
            border.color: Theme.textDim
        }

        MouseArea {
            anchors.fill: parent
            enabled: root.player?.canRaise ?? false
            onClicked: {
                Panels.close();
                root.player.raise();
            }
        }
    }

    Words {
        x: 185
        y: 18
        width: parent.width - x - 18
        text: root.player === null ? "Nothing is playing" : root.track || root.player.identity
        elide: Text.ElideRight
    }

    Words {
        x: 185
        y: 45
        width: parent.width - x - 18
        text: root.player?.trackArtist ?? ""
        color: Theme.textDim
        elide: Text.ElideRight
    }

    // With several players it chooses between them.
    Words {
        readonly property var others: Players.all.length > 1 ? Players.all : []

        x: 185
        y: 73
        width: parent.width - x - 18
        text: others.length > 0 ? `${root.player?.identity} ${others.indexOf(root.player) + 1}/${others.length}` : root.player?.trackAlbum ?? ""
        color: others.length > 0 ? Theme.accent : Theme.textDim
        elide: Text.ElideRight

        MouseArea {
            anchors.fill: parent
            anchors.margins: -4
            enabled: parent.others.length > 0
            onClicked: Players.picked = parent.others[(parent.others.indexOf(root.player) + 1) % parent.others.length]
        }
    }

    Marks {
        readonly property real power: Math.max(0, loud.value)
        readonly property real time: (root.playing ? root.quick : root.time)
        readonly property real count: 32

        x: 185
        y: 105
        width: 320
        height: 58
        shader: "bands"
    }

    Rule {
        y: 180
        width: parent.width
    }

    Marks {
        id: field

        readonly property real level: root.finite ? Math.max(0, Math.min(1, place.value)) : 0
        readonly property real grab: grip.strength
        readonly property real beat: Math.max(0, Math.min(1, loud.value))
        readonly property real time: (root.playing ? root.quick : root.time)
        readonly property real seed_: {
            let sum = 0;
            for (const letter of root.track)
                sum = (sum * 31 + letter.charCodeAt(0)) % 997;
            return sum / 99.7;
        }

        x: 18
        y: 188
        width: parent.width - 35
        height: 60
        shader: "track"
        opacity: root.player === null ? 0.35 : 1
    }

    Grip {
        id: grip

        anchors.fill: field
        anchors.leftMargin: -18
        anchors.rightMargin: -18
        margin: 18
        level: place.value
        enabled: root.finite && (root.player?.canSeek ?? false)
        onMoved: part => root.sought = Math.max(0, Math.min(1, part))
        onDropped: {
            if (root.sought >= 0)
                root.player.position = root.sought * root.player.length;
            root.sought = -1;
        }
        onTurned: step => root.player.position = Math.max(0, Math.min(root.player.length - 1, root.player.position + step * 5))
    }

    Words {
        x: 18
        y: 251
        visible: root.player !== null
        text: root.time_(root.sought >= 0 ? root.sought * root.player.length : root.player?.position ?? 0)
    }

    Words {
        x: parent.width - 18 - width
        y: 251
        visible: root.finite
        text: root.time_(root.player?.length ?? 0)
        color: Theme.textDim
    }

    Row {
        x: 18
        y: 280
        spacing: 4

        Key {
            width: 73
            icon: "shuffle"
            enabled: root.player?.shuffleSupported ?? false
            active: root.player?.shuffle ?? false
            onClicked: root.player.shuffle = !root.player.shuffle
        }
        Key {
            width: 103
            icon: "skip_previous"
            enabled: root.player?.canGoPrevious ?? false
            onClicked: root.player.previous()
        }
        Key {
            width: 125
            icon: root.player?.isPlaying ? "pause" : "play"
            active: true
            enabled: root.player?.canTogglePlaying ?? false
            onClicked: root.player.togglePlaying()
        }
        Key {
            width: 103
            icon: "skip_next"
            enabled: root.player?.canGoNext ?? false
            onClicked: root.player.next()
        }
        Key {
            width: 73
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
        height: 33
    }
}
