import QtQuick
import qs.services

// The latest values from 0 to 1 as bars on springs, the newest at the right.
Marks {
    id: root

    property var values: []
    property int length: 24
    property var heights: new Array(48).fill(0)
    property var speeds: new Array(48).fill(0)
    readonly property real count: length
    property matrix4x4 values0: Qt.matrix4x4(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    property matrix4x4 values1: values0
    property matrix4x4 values2: values0

    shader: "history"
    onValuesChanged: springs.start()

    FrameAnimation {
        id: springs

        onTriggered: {
            const step = Math.min(0.034, frameTime) / 2;
            const shift = root.length - root.values.length;
            let busy = false;
            for (let i = 0; i < root.length; i++) {
                const goal = Math.max(0, Math.min(1, root.values[i - shift] ?? 0));
                let v = root.heights[i], s = root.speeds[i];
                for (let k = 0; k < 2; k++) {
                    s += ((goal - v) * 120 - s * 14) * step;
                    v += s * step;
                }
                if (Math.abs(s) < 0.02 && Math.abs(goal - v) < 0.004) {
                    v = goal;
                    s = 0;
                } else {
                    busy = true;
                }
                root.heights[i] = v;
                root.speeds[i] = s;
            }
            root.values0 = Qt.matrix4x4(...root.heights.slice(0, 16));
            root.values1 = Qt.matrix4x4(...root.heights.slice(16, 32));
            root.values2 = Qt.matrix4x4(...root.heights.slice(32, 48));
            if (!busy)
                stop();
        }
    }
}
