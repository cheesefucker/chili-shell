import QtQuick
import Quickshell.Services.Mpris
import Quickshell.Widgets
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

    function time(seconds: real): string {
        const total = Math.max(0, Math.floor(seconds));
        const minutes = Math.floor(total / 60) % 60;
        const tail = `${total % 60}`.padStart(2, "0");
        const hours = Math.floor(total / 3600);
        return hours > 0 ? `${hours}:${`${minutes}`.padStart(2, "0")}:${tail}` : `${minutes}:${tail}`;
    }

    onTrackChanged: {
        arrive.jump(0);
        waves?.spawn(width, 140, 1.2, null);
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
        stiffness: 120
        damping: 12
    }

    ClippingRectangle {
        id: cover

        x: parent.width - 22 - width
        y: 18
        width: 60
        height: 60
        radius: root.playing ? 18 : 30
        color: Theme.surfaceContainerHigh

        Behavior on radius {
            Motion {}
        }

        Icon {
            anchors.centerIn: parent
            text: "music_note"
            color: Theme.primary
            font.pixelSize: 28
        }

        Image {
            anchors.fill: parent
            source: root.player?.trackArtUrl ?? ""
            sourceSize: Qt.size(120, 120)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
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
        x: 22
        y: 16
        width: cover.x - x - 14
        height: 32
        text: root.player === null ? Tr.t("Nothing is playing") : root.track || root.player.identity
        textFormat: Text.PlainText
        font.pixelSize: 21
        elide: Text.ElideRight
    }

    // With several players the second line chooses between them.
    Label {
        readonly property var others: Players.all.length > 1 ? Players.all : []

        x: 22
        y: 50
        width: cover.x - x - 14
        text: [root.player?.trackArtist, others.length > 0 ? `${root.player?.identity} (${others.indexOf(root.player) + 1}/${others.length})` : ""].filter(Boolean).join(" · ")
        textFormat: Text.PlainText
        color: Theme.textDim
        elide: Text.ElideRight

        MouseArea {
            anchors.fill: parent
            anchors.margins: -4
            enabled: parent.others.length > 0
            onClicked: Players.picked = parent.others[(parent.others.indexOf(root.player) + 1) % parent.others.length]
        }
    }

    Marks {
        id: field

        readonly property real level: Math.max(0, Math.min(1, place.value))
        readonly property real grab: grip.strength
        readonly property real beat: Math.max(0, beat.value)
        readonly property real time: clock.time
        // Every track has a wave of its own.
        readonly property real seed: {
            let sum = 0;
            for (const letter of root.track)
                sum = (sum * 31 + letter.charCodeAt(0)) % 997;
            return sum / 99.7;
        }
        readonly property real arrive: arrive.value

        x: 20
        y: 88
        width: parent.width - 40
        height: 106
        shader: "track"
        waves: root.waves
    }

    Grip {
        id: grip

        anchors.fill: field
        anchors.leftMargin: -20
        anchors.rightMargin: -20
        margin: 20
        enabled: root.finite && (root.player?.canSeek ?? false)
        onMoved: part => root.sought = Math.max(0, Math.min(1, part))
        onDropped: {
            if (root.sought >= 0)
                root.player.position = root.sought * root.player.length;
            root.sought = -1;
        }
        onTurned: step => root.player.position = Math.max(0, Math.min(root.player.length - 1, root.player.position + step * 5))
    }

    Label {
        x: 22
        y: 202
        visible: root.player !== null
        text: root.time(root.sought >= 0 ? root.sought * root.player.length : root.player?.position ?? 0)
        font.pixelSize: 14
    }

    Label {
        x: parent.width - 22 - width
        y: 202
        visible: root.finite
        text: root.time(root.player?.length ?? 0)
        color: Theme.textDim
        font.pixelSize: 14
    }

    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 236
        spacing: 10

        Switch {
            icon: "shuffle"
            enabled: root.player?.shuffleSupported ?? false
            active: root.player?.shuffle ?? false
            onClicked: root.player.shuffle = !root.player.shuffle
        }

        Key {
            width: 76
            text: "<<"
            enabled: root.player?.canGoPrevious ?? false
            onClicked: root.player.previous()
        }

        Key {
            id: play

            width: 88
            radius: 26 - 12 * Math.max(0, Math.min(1, beat.value))
            color: Theme.primary
            enabled: root.player?.canTogglePlaying ?? false
            onClicked: root.player.togglePlaying()

            // A bar and an arrow that becomes a second bar.
            Label {
                x: parent.width / 2 - 12
                height: parent.height
                text: "|"
                color: Theme.surface
                font.pixelSize: 24
                font.weight: Font.Bold
            }

            Repeater {
                model: ["|", ">"]

                Label {
                    required property string modelData
                    required property int index
                    readonly property real part: Math.max(0, Math.min(1, index === 0 ? beat.value : 1 - beat.value))

                    x: play.width / 2 - 2
                    height: play.height
                    text: modelData
                    color: Theme.surface
                    opacity: part
                    scale: part
                    font.pixelSize: 24
                    font.weight: Font.Bold
                }
            }
        }

        Key {
            width: 76
            text: ">>"
            enabled: root.player?.canGoNext ?? false
            onClicked: root.player.next()
        }

        Switch {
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
        height: 52
        radius: 18
        font.pixelSize: 18
    }

    component Switch: IconButton {
        property bool active: false

        size: 52
        color: "transparent"
        ink: active ? Theme.primary : Theme.textDim
        filled: active
    }
}
