import QtQuick
import qs.services

// A small screen with the latest values, or with one value as cells or heat.
Marks {
    id: root

    property var values: []
    property int length: 40
    property real part: 0
    property bool busy: false

    property string look: "line"
    readonly property real kind: ["line", "columns", "cells", "heat"].indexOf(look)
    readonly property real count: length
    readonly property real level: Math.max(0, Math.min(1, share.value))
    property real time: 0
    property matrix4x4 values0: Qt.matrix4x4(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    property matrix4x4 values1: values0
    property matrix4x4 values2: values0

    shader: "scope"
    onValuesChanged: {
        const all = new Array(Math.max(0, 48 - length)).fill(0);
        const shown = values.slice(-length).map(entry => Math.max(0, Math.min(1, entry || 0)));
        const row = [...new Array(length - shown.length).fill(0), ...shown, ...all];
        values0 = Qt.matrix4x4(...row.slice(0, 16));
        values1 = Qt.matrix4x4(...row.slice(16, 32));
        values2 = Qt.matrix4x4(...row.slice(32, 48));
    }

    Spring {
        id: share

        target: root.part
        stiffness: 120
        damping: 13
        precision: 0.001
    }

    // Heat flickers slowly, like the rest of a small screen.
    Timer {
        interval: 90
        repeat: true
        running: root.busy && root.visible
        onTriggered: root.time += 0.05 + root.level * 0.1
    }
}
