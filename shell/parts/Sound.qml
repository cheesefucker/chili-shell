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

    title: muted ? Tr.t("Muted") : Tr.t("Volume")

    function set(part: real): void {
        const rest = part < 0 ? part : part > 1 ? part - 1 : 0;
        stretched = rest < 0 ? -0.06 * (1 - Math.exp(rest * 5)) : rest > 0 ? 1 + 0.06 * (1 - Math.exp(-rest * 5)) : part;
        SystemStatus.setVolume(part);
    }

    onDetentChanged: waves?.spawn(20 + volume * field.width, field.y + field.height * 0.75, 0.55, null)

    MouseArea {
        width: parent.width - 100
        height: 46
        onClicked: SystemStatus.mute()
    }

    Digits {
        x: parent.width - 20 - width
        y: 16
        waves: root.waves
        text: Math.round(Math.max(0, Math.min(1, mark.value)) * 100)
        fill: root.muted ? Theme.hatch : Theme.text
    }

    Spring {
        id: mark

        target: root.stretched >= 0 || root.stretched < 0 && grip.pressed ? root.stretched : root.volume
        stiffness: 300
        damping: 21
        precision: 0.0005
    }

    Marks {
        id: field

        readonly property real level: mark.value
        readonly property real grab: grip.strength
        readonly property real speed: Math.min(8, Math.abs(mark.velocity) * 3)

        x: 20
        y: 46
        width: parent.width - 40
        height: 98
        shader: "level"
        waves: root.waves
        fill: root.muted ? Theme.hatch : Theme.primary
    }

    Grip {
        id: grip

        anchors.fill: field
        anchors.leftMargin: -20
        anchors.rightMargin: -20
        margin: 20
        onMoved: part => root.set(part)
        onDropped: root.stretched = -1
        onTurned: step => SystemStatus.setVolume(root.volume + step * 0.03)
    }
}
