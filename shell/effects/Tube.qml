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
    // How much it is torn before it is warm.
    property real fault: 0.7
    // The hand is a magnet for the picture.
    property bool soft: psy > 0
    // How strange the picture is.
    property real psy: 0.4
    // Opens from a line, like an old screen.
    property bool old: true
    // Lines and stripes of the screen. Small text reads better without them.
    property bool crt: Look.crt
    property real time: Look.time
    readonly property bool glowing: psy > 0 && Look.glow
    // Something inside of it moves by itself.
    property bool alive: psy > 0
    // What is inside changes with every tick.
    property bool restless: false
    readonly property bool watching: alive && visible && warm > 0
    property real rush: 0
    // The room around the picture for its light, and for the shadows of plates without it too.
    property real margin: 46

    // Leaves the trail of the last moments behind.
    property var past: []
    // The copies that follow are made when they are needed for the first time.
    property bool ghosted: false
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

    // What nobody sees does not follow the time.
    Component.onCompleted: time = Look.time
    Connections {
        target: Look
        enabled: root.watching

        function onTimeChanged(): void {
            root.time = Look.time;
        }
    }

    Spring {
        id: press

        target: hand.active ? 1 : 0
        stiffness: hand.active ? 520 : 300
        damping: hand.active ? 38 : 11
        precision: 0.006
    }

    onWatchingChanged: Look.watchers += watching ? 1 : -1
    readonly property bool gliding: moving || following.running
    onGlidingChanged: Look.movers += gliding ? 1 : -1
    Component.onDestruction: {
        if (gliding)
            Look.movers--;
        if (watching)
            Look.watchers--;
    }
    onHeldChanged: {
        if (held)
            rigid = true;
        else if (!following.running)
            rigid = false;
    }
    onMovingChanged: {
        if (moving && Look.trails) {
            ghosted = true;
            following.start();
        }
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

    // Over everything, but it only looks: the press goes on to what is under it.
    Item {
        anchors.fill: parent

        PointHandler {
            id: hand

            property point at

            enabled: root.soft && Look.trails
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onActiveChanged: {
                if (!active)
                    return;
                at = point.position;
            }
            onPointChanged: {
                if (active)
                    at = point.position;
            }
        }
    }

    // The light around what shines, and the streams. They are soft, so a small picture is enough.
    ShaderEffect {
        id: light

        readonly property ShaderEffectSource source: picture
        readonly property size size: Qt.size(width, height)
        readonly property real time: root.glowing && root.visible ? Look.drift : 0

        anchors.fill: parent
        anchors.margins: -root.margin
        visible: root.glowing
        blending: false
        fragmentShader: Qt.resolvedUrl("../shaders/glow.frag.qsb")
    }

    ShaderEffectSource {
        id: small

        sourceItem: root.glowing ? light : null
        hideSource: true
        visible: false
        textureSize: Qt.size(Math.max(1, Math.ceil(light.width / 4)), Math.max(1, Math.ceil(light.height / 4)))
    }

    Repeater {
        model: root.ghosted ? 2 : 0

        Glass {
            required property int index

            ghost: 2 - index
            visible: following.running && root.warm > 0
        }
    }

    Glass {
        ghost: 0
        visible: root.warm > 0
        // Drawn once and shown again, while something else moves. Only then: a change of a layer
        // makes the window draw twice. What is inside of a restless one does that anyway, and
        // the second time is cheaper with a layer.
        layer.enabled: root.psy > 0 && (root.restless || Look.movers > 0) && root.warm === 1 && !following.running && !root.moving
    }

    component Glass: ShaderEffect {
        property real ghost: 0
        readonly property ShaderEffectSource source: picture
        // Something has to be there, even if it is not used.
        readonly property ShaderEffectSource lamp: root.glowing ? small : picture
        readonly property real lit: root.glowing ? 1 : 0
        readonly property real dot_: Theme.dot
        readonly property real crt: root.crt ? 1 : 0
        readonly property real gauss: Look.degauss
        readonly property real flash: root.old && root.warm < 1 ? Math.max(0, 1 - Math.max(0, root.warm - 0.3) * 2.2) : 0
        readonly property real jolt: waves.jolt + (root.psy > 0 && Look.glitches ? root.fault * (1 - root.warm) : 0)
        readonly property real seed: waves.seed + (root.psy > 0 ? root.warm : 0)
        readonly property real grip: root.grip + root.margin
        readonly property real margin: root.margin
        readonly property real strong: root.strong
        readonly property real wide: root.line
        readonly property real tall: Math.max(root.open, 2 / Math.max(1, root.height))
        readonly property real ratio: Screen.devicePixelRatio
        readonly property real psy: root.psy * Look.mood
        readonly property real oil: Look.film
        readonly property vector4d touch: Qt.vector4d(hand.at.x, hand.at.y, press.value, 0)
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
        mesh: GridMesh {
            resolution: Qt.size(1, 24)
        }
        vertexShader: Qt.resolvedUrl("../shaders/tube.vert.qsb")
        fragmentShader: Qt.resolvedUrl("../shaders/tube.frag.qsb")
    }
}
