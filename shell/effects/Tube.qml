import QtQuick
import qs.services

// Shows what is inside of it as a picture on an old screen.
Item {
    id: root

    default property alias content: body.data
    readonly property alias waves: waves
    // From 0, when it is dark, to 1.
    property real warm: 1
    // Where it is held, and how fast it moves.
    property real grip: height / 2
    property bool moving: false
    // Held by the pointer: the picture stays in one piece, only the glow is late.
    property bool held: false
    property bool rigid: false
    property point place: Qt.point(0, 0)
    property bool faulty: true
    property real strong: 0
    // How strange the picture is.
    property real psy: 1
    // Opens from a line, like an old screen.
    property bool old: psy === 0
    property real time: Math.random() * 60
    property real rush: 0
    // The room around the picture for its light.
    property real margin: psy > 0 ? 36 : 8

    // Leaves the trail of the last moments behind.
    property var past: []
    property matrix4x4 trail: Qt.matrix4x4(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)

    readonly property real line: !old ? 1 : Math.max(0.004, Math.min(1, warm / 0.3))
    readonly property real open: {
        if (!old)
            return 1;
        const part = Math.max(0, Math.min(1, (warm - 0.3) / 0.7));
        return 1 - Math.pow(1 - part, 3);
    }

    Waves {
        id: waves
    }

    Connections {
        target: Look
        enabled: root.faulty && root.visible

        function onGlitched(): void {
            if (Math.random() < 0.3)
                waves.tear(0.5);
        }
    }

    // Not every frame: it should flicker, and leave the battery alone.
    Timer {
        interval: 60
        repeat: true
        running: root.psy > 0 && root.visible && root.warm > 0 && !SystemStatus.onBattery
        onTriggered: root.time = (root.time + 0.06) % 3600
    }

    onHeldChanged: {
        if (held)
            rigid = true;
        else if (!following.running)
            rigid = false;
    }
    onMovingChanged: {
        if (moving)
            following.start();
    }

    FrameAnimation {
        id: following

        onTriggered: {
            const all = root.past;
            all.unshift(root.place);
            if (all.length > 17)
                all.pop();
            if (all.length > 1)
                root.rush += (Math.hypot(all[0].x - all[1].x, all[0].y - all[1].y) / Math.max(0.001, frameTime) - root.rush) * 0.35;
            const x = [], y = [];
            let rest = 0;
            for (let i = 0; i < 8; i++) {
                const then = all[Math.min(all.length - 1, i * 2)];
                x.push(then.x - root.place.x);
                y.push(then.y - root.place.y);
                rest = Math.max(rest, Math.abs(x[i]), Math.abs(y[i]));
            }
            root.trail = Qt.matrix4x4(...x, ...y);
            if (!root.moving && rest < 0.1) {
                root.past = [];
                root.rush = 0;
                root.trail = Qt.matrix4x4(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
                root.rigid = root.held;
                stop();
            }
        }
    }

    Item {
        id: body

        anchors.fill: parent
    }

    ShaderEffectSource {
        id: picture

        sourceItem: body
        sourceRect: Qt.rect(-root.margin, -root.margin, root.width + 2 * root.margin, root.height + 2 * root.margin)
        hideSource: true
        visible: false
    }

    Repeater {
        model: 3

        ShaderEffect {
            required property int index
            readonly property real ghost: 2 - index
            readonly property ShaderEffectSource source: picture
            readonly property real dot_: Theme.dot
            readonly property real crt: Look.crt ? 1 : 0
            readonly property real gauss: Look.degauss
            readonly property real flash: root.old && root.warm < 1 ? Math.max(0, 1 - Math.max(0, root.warm - 0.3) * 2.2) : 0
            readonly property real jolt: waves.jolt + (root.psy > 0 && Look.glitches ? 0.7 * (1 - root.warm) : 0)
            readonly property real seed: waves.seed + (root.psy > 0 ? root.warm : 0)
            readonly property real grip: root.grip + root.margin
            readonly property real margin: root.margin
            readonly property real strong: root.strong
            readonly property real wide: root.line
            readonly property real tall: Math.max(root.open, 2 / Math.max(1, root.height))
            readonly property real ratio: Screen.devicePixelRatio
            readonly property real psy: root.psy
            readonly property real time: root.time
            readonly property real rush: root.rush
            readonly property size size: Qt.size(width, height)
            readonly property color ink: Theme.text
            readonly property color dim: Theme.textDim
            readonly property vector4d wave0: waves.wave0
            readonly property vector4d wave1: waves.wave1
            readonly property vector4d wave2: waves.wave2
            readonly property vector4d tone0: waves.tone0
            readonly property vector4d tone1: waves.tone1
            readonly property vector4d tone2: waves.tone2
            readonly property matrix4x4 trail: ghost === 0 && root.rigid ? Qt.matrix4x4(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) : root.trail

            anchors.fill: parent
            anchors.margins: -root.margin
            opacity: !root.old ? Math.min(1, root.warm * 1.5) : 1
            visible: root.warm > 0 && (ghost === 0 || following.running && (Look.crt || root.psy > 0))
            mesh: GridMesh {
                resolution: Qt.size(1, 24)
            }
            vertexShader: Qt.resolvedUrl("../shaders/tube.vert.qsb")
            fragmentShader: Qt.resolvedUrl("../shaders/tube.frag.qsb")
        }
    }
}
