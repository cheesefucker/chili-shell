import QtQuick
import qs.components
import qs.effects
import qs.services

Part {
    id: root

    readonly property real volume: SystemStatus.volume
    readonly property bool muted: SystemStatus.muted
    property int detent: Math.floor(volume * 10)
    // The mark goes a little past the ends, like rubber.
    property real stretched: -1

    icon: SystemStatus.volumeIcon
    onDetentChanged: waves?.spawn(16 + volume * field.width, field.y + 44, 0.45, null)

    function set(part: real): void {
        const rest = part < 0 ? part : part > 1 ? part - 1 : 0;
        stretched = rest < 0 ? -0.06 * (1 - Math.exp(rest * 5)) : rest > 0 ? 1 + 0.06 * (1 - Math.exp(-rest * 5)) : part;
        SystemStatus.setVolume(part);
    }

    Spring {
        id: mark

        target: root.stretched >= 0 || root.stretched < 0 && grip.pressed ? root.stretched : root.volume
        stiffness: 200
        damping: 13
        precision: 0.0005
    }

    FrameAnimation {
        id: clock

        property real time: 0

        running: root.visible && !root.muted && (Players.active?.isPlaying ?? false) || mark.running
        onTriggered: time += Math.min(0.034, frameTime) * 3
    }

    Marks {
        readonly property real level: root.muted ? 0.02 : Math.max(0, mark.value)
        readonly property real shake: Math.min(1, Math.abs(mark.velocity) * 0.6)
        readonly property real time: clock.time

        x: 14
        y: 12
        width: 270
        height: 76
        shader: "waves"

        Corners {}

        MouseArea {
            anchors.fill: parent
            onClicked: {
                root.waves?.tear(0.5);
                SystemStatus.mute();
            }
        }
    }

    Label {
        readonly property int amount: Math.round(Math.max(0, Math.min(1, mark.value)) * 100)

        x: parent.width - 12 - width
        y: 12
        height: 76
        text: `${amount}`.padStart(2, "0")
        zoom: amount > 99 ? 2 : 3
        color: root.muted ? Theme.textDim : Theme.text
    }

    Marks {
        id: field

        readonly property real level: mark.value
        readonly property real grab: grip.strength
        readonly property real touch: touching.value

        x: 14
        y: 98
        width: 354
        height: 34
        shader: "level"
        fill: root.muted ? Theme.textDim : Theme.text
    }

    Spring {
        id: touching

        target: grip.containsMouse ? grip.mouseX - 14 : -60
        stiffness: 300
        damping: 22
        precision: 0.5
    }

    Grip {
        id: grip

        anchors.fill: field
        anchors.leftMargin: -14
        anchors.rightMargin: -14
        anchors.bottomMargin: -8
        margin: 14
        hoverEnabled: true
        onMoved: part => root.set(part)
        onDropped: root.stretched = -1
        onTurned: step => SystemStatus.setVolume(root.volume + step * 0.03)
    }
}
