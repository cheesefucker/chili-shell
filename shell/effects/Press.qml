import QtQuick
import qs.services

// Makes something next to it answer to a press: it sinks, and its picture is torn for a moment.
ShaderEffect {
    id: root

    required property Item target
    property bool down: false
    // How deep it is. Whole dots only.
    readonly property real sunk: Math.round(sinking.value * 2)
    readonly property real room: 12
    readonly property ShaderEffectSource source: shot
    readonly property size size: Qt.size(width, height)
    property real age: 1
    property real seed: 0

    function hit(): void {
        if (!Look.glitches)
            return;
        seed = Math.floor(Math.random() * 90);
        healing.restart();
    }

    x: target.x - room
    y: target.y - room
    width: target.width + 2 * room
    height: target.height + 2 * room
    visible: healing.running
    fragmentShader: Qt.resolvedUrl("../shaders/tear.frag.qsb")
    // At once, and not when it is let go.
    onDownChanged: {
        if (down)
            hit();
    }

    transform: Translate {
        y: root.sunk
    }

    NumberAnimation {
        id: healing

        target: root
        property: "age"
        from: 0
        to: 1
        duration: 260
    }

    Spring {
        id: sinking

        target: root.down && Look.trails ? 1 : 0
        stiffness: root.down ? 1400 : 500
        damping: root.down ? 60 : 14
        precision: 0.02
    }

    ShaderEffectSource {
        id: shot

        sourceItem: root.visible ? root.target : null
        sourceRect: Qt.rect(-root.room, -root.room, root.width, root.height)
        hideSource: root.visible
        visible: false
    }
}
