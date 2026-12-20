import QtQuick
import qs.services

// Waves that run over the glass, and the faults of its picture.
Item {
    id: root

    property vector4d wave0
    property vector4d wave1
    property vector4d wave2
    property vector4d tone0
    property vector4d tone1
    property vector4d tone2
    property int next: 0
    property real jolt: 0
    // Changes while there is a fault.
    property real seed: 0

    function spawn(x: real, y: real, power: real, tone: var): void {
        const color = tone ?? Theme.accent;
        root[`tone${next}`] = Qt.vector4d(color.r, color.g, color.b, 1);
        root[`wave${next}`] = Qt.vector4d(x, y, 0, power);
        next = (next + 1) % 3;
        clock.start();
    }

    // Tears the picture for a moment.
    function tear(power: real): void {
        if (!Look.glitches)
            return;
        jolt = Math.max(jolt, power);
        clock.start();
    }

    FrameAnimation {
        id: clock

        function age(wave: vector4d): vector4d {
            if (wave.w === 0)
                return wave;
            const then = wave.z + Math.min(0.034, frameTime);
            return then > 1.3 ? Qt.vector4d(0, 0, 0, 0) : Qt.vector4d(wave.x, wave.y, then, wave.w);
        }

        onTriggered: {
            root.wave0 = age(root.wave0);
            root.wave1 = age(root.wave1);
            root.wave2 = age(root.wave2);
            if (root.jolt > 0) {
                root.jolt = Math.max(0, root.jolt - Math.min(0.034, frameTime) * 3);
                root.seed = (root.seed + frameTime) % 100;
            }
            if (root.wave0.w + root.wave1.w + root.wave2.w === 0 && root.jolt === 0)
                stop();
        }
    }
}
