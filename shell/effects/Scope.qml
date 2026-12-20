import QtQuick
import qs.services

// The latest values as a line.
Marks {
    id: root

    property var values: []
    property int length: 40
    readonly property real count: length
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
}
