import QtQuick
import qs.services

// Waves that run over the marks of a popup, and the pointer that pushes them aside.
Item {
    id: root

    property vector4d wave0
    property vector4d wave1
    property vector4d wave2
    property vector4d tone0
    property vector4d tone1
    property vector4d tone2
    property int next: 0
    property int flash: 0
    // How strongly the pointer pushes.
    property real softness: 1
    property point point: Qt.point(0, 0)
    property bool hovered: false
    readonly property vector3d pointer: Qt.vector3d(point.x, point.y, Math.max(0, hover.value) * softness)

    function spawn(x: real, y: real, power: real, tone: var): void {
        const color = tone ?? Theme.flashes[flash++ % Theme.flashes.length];
        root[`tone${next}`] = Qt.vector4d(color.r, color.g, color.b, 1);
        root[`wave${next}`] = Qt.vector4d(x, y, 0, power);
        next = (next + 1) % 3;
        clock.start();
    }

    Spring {
        id: hover

        target: root.hovered ? 1 : 0
        stiffness: 180
        damping: 20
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
            if (root.wave0.w + root.wave1.w + root.wave2.w === 0)
                stop();
        }
    }
}
