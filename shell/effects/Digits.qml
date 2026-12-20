import QtQuick
import qs.services

// Four big digits with a shadow, for the time.
Marks {
    id: root

    property string text
    property real cell: 5
    property bool colon_: true
    readonly property string plain: text.replace(":", "")
    readonly property real colon: colon_ ? 1 : 0.2
    readonly property var glyphs: ["ehhhhhe", "4c4444e", "eh1248v", "v2421he", "26aiv22", "vgu11he", "68guhhe", "v124888", "ehhehhe", "ehhf12c"].map(rows => Array.from(rows).map(row => parseInt(row, 32)))
    readonly property var codes: Array.from(plain.padEnd(4)).map(digit => {
        const rows = glyphs[parseInt(digit)] ?? [0, 0, 0, 0, 0, 0, 0];
        return [rows[0] * 32768 + rows[1] * 1024 + rows[2] * 32 + rows[3], rows[4] * 1024 + rows[5] * 32 + rows[6]];
    })
    readonly property vector4d upper: Qt.vector4d(...codes.map(code => code[0]))
    readonly property vector4d lower: Qt.vector4d(...codes.map(code => code[1]))
    property string last: ""
    property vector4d roll
    property real seed_: 0

    shader: "digits"
    implicitWidth: (cell * 22 + Math.floor(cell * 0.8) * 4) * dot_
    implicitHeight: (Math.floor(cell * 1.2) * 6 + cell + Math.max(1, Math.floor(cell * 0.4))) * dot_
    onPlainChanged: {
        const changed = Array.from(plain).map((digit, i) => digit !== last[i] ? 1 : 0);
        last = plain;
        roll = Qt.vector4d(changed[0] ?? 0, changed[1] ?? 0, changed[2] ?? 0, changed[3] ?? 0);
        rolling.start();
    }

    FrameAnimation {
        id: rolling

        onTriggered: {
            const less = entry => Math.max(0, entry - Math.min(0.034, frameTime) * 1.5);
            root.roll = Qt.vector4d(less(root.roll.x), less(root.roll.y), less(root.roll.z), less(root.roll.w));
            root.seed_ += frameTime;
            if (root.roll.x + root.roll.y + root.roll.z + root.roll.w === 0)
                stop();
        }
    }
}
