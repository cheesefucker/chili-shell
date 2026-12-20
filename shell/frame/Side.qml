import QtQuick
import qs.services

// One side of the border. The inner edge of the top and the bottom is a string that swings
// when something hits it.
ShaderEffect {
    id: root

    // The screen, the inside of the border, and where this strip is on the screen.
    required property size area
    required property vector4d inner
    property point place: Qt.point(x, y)

    readonly property int count: 64
    readonly property real pitch: area.width / (count - 1)
    // How far the string comes out now, at its highest point.
    property real most: 0
    property var offsets: new Array(count).fill(0)
    property var speeds: new Array(count).fill(0)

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

    // The string is fixed in the corners.
    function ease(i: int): real {
        return Math.max(0, Math.min(1, (i * pitch - inner.x - 40) / 60, (inner.z - 40 - i * pitch) / 60));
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

    FrameAnimation {
        id: swing

        onTriggered: {
            const n = root.count, u = root.offsets, s = root.speeds;
            const step = Math.min(0.034, frameTime) / 3;
            // The same string whatever the distance between the points.
            const tension = Math.min(2400, 360000 / (root.pitch * root.pitch));
            // What is in the corners does not move.
            const first = Math.max(1, Math.ceil((root.inner.x + 40) / root.pitch));
            const last = Math.min(n - 2, Math.floor((root.inner.z - 40) / root.pitch));
            let live = false, peak = 0;
            for (let round = 0; round < 3; round++) {
                for (let i = first; i <= last; i++) {
                    s[i] += (-u[i] * 190 + (u[i - 1] + u[i + 1] - 2 * u[i]) * tension - s[i] * 13) * step;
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
