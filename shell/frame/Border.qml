import QtQuick
import qs.effects
import qs.services

// The border around the screen. Its inner edges are strings: whatever comes out of them or
// hits them makes them swing, and they bend to the pointer and to the volume at the right.
Item {
    id: root

    required property real leftInset
    required property real topInset
    required property real bottomInset
    readonly property real rightInset: Daemon.frameThickness

    // Where the edges are pulled out, and how far.
    property real leftAt: 0
    property real leftPull: 0
    property real rightAt: 0
    property real rightPull: 0

    readonly property int count: 64
    readonly property var edges: ({
            left: [left, height],
            right: [right, height],
            top: [top, width],
            bottom: [bottom, width]
        })

    signal moved

    onLeftAtChanged: swing.start()
    onLeftPullChanged: swing.start()
    onRightAtChanged: swing.start()
    onRightPullChanged: swing.start()

    // Plucks a string.
    function hit(edge: string, at: real, power: real): void {
        const [side, length] = edges[edge] ?? [null, 0];
        if (side === null)
            return;
        const pitch = length / (count - 1);
        const middle = at / pitch;
        for (let i = Math.max(1, Math.floor(middle - 5)); i <= Math.min(count - 2, middle + 5); i++) {
            const far = (i - middle) * pitch / 20;
            side.speeds[i] += power * Math.exp(-far * far / 6) * side.ease(i);
        }
        swing.start();
    }

    // How far the right border comes out between two heights.
    function bulge(upper: real, lower: real): real {
        const pitch = height / (count - 1);
        let most = 0;
        for (let i = Math.max(0, Math.floor(upper / pitch)); i <= Math.min(count - 1, Math.ceil(lower / pitch)); i++)
            most = Math.max(most, right.offsets[i]);
        return most;
    }

    FrameAnimation {
        id: swing

        onTriggered: {
            const step = Math.min(0.034, frameTime) / 3;
            let busy = left.swing(step, root.leftAt, root.leftPull, 70);
            busy = right.swing(step, root.rightAt, root.rightPull, 92) || busy;
            busy = top.swing(step, 0, 0, 1) || busy;
            busy = bottom.swing(step, 0, 0, 1) || busy;
            root.moved();
            if (!busy)
                stop();
        }
    }

    component Side: ShaderEffect {
        id: side

        property bool vertical: false
        readonly property real upright: vertical ? 1 : 0
        readonly property real along: vertical ? root.height : root.width
        readonly property real pitch: along / (root.count - 1)
        readonly property real radius: Daemon.frameRounding
        readonly property color fill: Theme.surface
        readonly property vector4d inner: Qt.vector4d(root.leftInset, root.topInset, root.width - root.rightInset, root.height - root.bottomInset)
        readonly property size size: Qt.size(width, height)
        readonly property point offset: Qt.point(x, y)
        property matrix4x4 points0: Qt.matrix4x4(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
        property matrix4x4 points1: points0
        property matrix4x4 points2: points0
        property matrix4x4 points3: points0
        property var offsets: new Array(root.count).fill(0)
        property var speeds: new Array(root.count).fill(0)
        property real most: 0

        // The string is fixed in the corners.
        function ease(i: int): real {
            const start = vertical ? root.topInset : root.leftInset;
            const end = along - (vertical ? root.bottomInset : root.rightInset);
            const at = i * pitch;
            return Math.max(0, Math.min(1, (at - start - 40) / 60, (end - 40 - at) / 60));
        }

        function swing(step: real, at: real, pull: real, spread: real): bool {
            const n = root.count, u = offsets, s = speeds;
            // The same string whatever the distance between the points.
            const tension = Math.min(2400, 900 * 400 / (pitch * pitch));
            let live = false;
            for (let round = 0; round < 3; round++) {
                for (let i = 1; i < n - 1; i++) {
                    const far = (i * pitch - at) / spread;
                    const goal = pull === 0 || Math.abs(far) > 4 ? 0 : pull * Math.exp(-far * far);
                    s[i] += ((goal - u[i]) * 190 + (u[i - 1] + u[i + 1] - 2 * u[i]) * tension - s[i] * 13) * step;
                    u[i] += s[i] * step;
                    if (round === 2 && Math.abs(s[i]) > 0.6)
                        live = true;
                }
            }
            let peak = 0;
            for (let i = 1; i < n - 1; i++)
                peak = Math.max(peak, Math.abs(u[i]));
            most = peak;
            points0 = Qt.matrix4x4(...u.slice(0, 16));
            points1 = Qt.matrix4x4(...u.slice(16, 32));
            points2 = Qt.matrix4x4(...u.slice(32, 48));
            points3 = Qt.matrix4x4(...u.slice(48, 64));
            return live;
        }

        blending: true
        fragmentShader: Qt.resolvedUrl("../shaders/frame.frag.qsb")
    }

    // The strips meet where the corners are over.
    Side {
        id: left

        vertical: true
        width: Math.ceil(root.leftInset + Math.max(Daemon.frameRounding, most + 2))
        height: root.height
    }

    Side {
        id: right

        vertical: true
        x: root.width - width
        width: Math.ceil(root.rightInset + Math.max(Daemon.frameRounding, most + 2))
        height: root.height
    }

    Side {
        id: top

        x: left.width
        width: root.width - left.width - right.width
        height: Math.ceil(root.topInset + most + 2)
    }

    Side {
        id: bottom

        x: left.width
        y: root.height - height
        width: root.width - left.width - right.width
        height: Math.ceil(root.bottomInset + most + 2)
    }
}
