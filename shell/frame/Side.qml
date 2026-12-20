import QtQuick
import qs.services

// One side of the border. Its inner edge is a string that swings when something hits it,
// and that may be pulled out at one place.
ShaderEffect {
    id: root

    // The screen, the inside of the border, and where this strip is on the screen.
    required property size area
    required property vector4d inner
    property point place: Qt.point(x, y)
    property bool vertical: false
    property real at: 0
    property real pull: 0
    property real spread: 70

    readonly property int count: 64
    readonly property real along: vertical ? area.height : area.width
    readonly property real pitch: along / (count - 1)
    // How far the string comes out now, at its highest point.
    property real most: 0
    property var offsets: new Array(count).fill(0)
    property var speeds: new Array(count).fill(0)

    readonly property real upright: vertical ? 1 : 0
    readonly property real radius: Daemon.frameRounding
    readonly property color fill: Theme.surface
    readonly property color line: Theme.text
    readonly property real dot_: Theme.dot
    readonly property size size: Qt.size(width, height)
    readonly property point offset: place
    property matrix4x4 points0: Qt.matrix4x4(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    property matrix4x4 points1: points0
    property matrix4x4 points2: points0
    property matrix4x4 points3: points0

    fragmentShader: Qt.resolvedUrl("../shaders/frame.frag.qsb")
    onAtChanged: {
        if (pull !== 0)
            swing.start();
    }
    onPullChanged: swing.start()

    // The string is fixed in the corners.
    function ease(i: int): real {
        const start = vertical ? inner.y : inner.x;
        const end = vertical ? inner.w : inner.z;
        return Math.max(0, Math.min(1, (i * pitch - start - 40) / 60, (end - 40 - i * pitch) / 60));
    }

    // Plucks the string.
    function hit(where: real, power: real): void {
        const middle = where / pitch;
        for (let i = Math.max(1, Math.floor(middle - 5)); i <= Math.min(count - 2, middle + 5); i++) {
            const far = (i - middle) * pitch / 20;
            speeds[i] += power * Math.exp(-far * far / 6) * ease(i);
        }
        swing.start();
    }

    // The furthest it comes out between two points.
    function reach(from: real, to: real): real {
        let far = 0;
        for (let i = Math.max(0, Math.floor(from / pitch)); i <= Math.min(count - 1, Math.ceil(to / pitch)); i++)
            far = Math.max(far, offsets[i]);
        return far;
    }

    FrameAnimation {
        id: swing

        onTriggered: {
            const n = root.count, u = root.offsets, s = root.speeds;
            const step = Math.min(0.034, frameTime) / 3;
            // The same string whatever the distance between the points.
            const tension = Math.min(2400, 360000 / (root.pitch * root.pitch));
            // What is in the corners does not move.
            const first = Math.max(1, Math.ceil(((root.vertical ? root.inner.y : root.inner.x) + 40) / root.pitch));
            const last = Math.min(n - 2, Math.floor(((root.vertical ? root.inner.w : root.inner.z) - 40) / root.pitch));
            let live = false, peak = 0;
            for (let round = 0; round < 3; round++) {
                for (let i = first; i <= last; i++) {
                    const far = (i * root.pitch - root.at) / root.spread;
                    const goal = root.pull === 0 || Math.abs(far) > 4 ? 0 : root.pull * Math.exp(-far * far);
                    s[i] += ((goal - u[i]) * 190 + (u[i - 1] + u[i + 1] - 2 * u[i]) * tension - s[i] * 13) * step;
                    u[i] += s[i] * step;
                    live = live || Math.abs(s[i]) > 0.6;
                    peak = Math.max(peak, Math.abs(u[i]));
                }
            }
            root.most = peak;
            root.points0 = Qt.matrix4x4(...u.slice(0, 16));
            root.points1 = Qt.matrix4x4(...u.slice(16, 32));
            root.points2 = Qt.matrix4x4(...u.slice(32, 48));
            root.points3 = Qt.matrix4x4(...u.slice(48, 64));
            if (!live)
                stop();
        }
    }
}
