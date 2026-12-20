import QtQuick
import qs.services

// Up to four block digits, with a colon after the first pair if the text has one. Their
// pixels grow and shrink on springs when the text changes.
Marks {
    id: root

    property string text
    property real cell: 5
    property bool hatched: false
    readonly property var glyphs: ["111101101101111", "010110010010111", "111001111100111", "111001111001111", "101101111001001", "111100111001111", "111100111101111", "111001001001001", "111101111101111", "111101111001111"]
    readonly property string plain: text.replace(":", "")
    readonly property real shadow: hatched ? 1 : 0
    readonly property real colonAfter: Math.max(0, text.indexOf(":"))
    property real dots: 1
    property matrix4x4 digit0: Qt.matrix4x4(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    property matrix4x4 digit1: digit0
    property matrix4x4 digit2: digit0
    property matrix4x4 digit3: digit0
    property var pixels: new Array(60).fill(0)
    property var speeds: new Array(60).fill(0)
    property var targets: new Array(60).fill(0)

    function aim(): void {
        for (let n = 0; n < 4; n++) {
            const glyph = glyphs[parseInt(plain[n])] ?? "";
            for (let i = 0; i < 15; i++)
                targets[n * 15 + i] = glyph[i] === "1" ? 1 : 0;
        }
        springs.start();
    }

    function upload(): void {
        for (let n = 0; n < 4; n++)
            root[`digit${n}`] = Qt.matrix4x4(...pixels.slice(n * 15, n * 15 + 15), 0);
    }

    shader: "digits"
    fill: Theme.text
    implicitWidth: cell * (plain.length * 4 - 1 + (colonAfter > 0 ? 2 : 0)) + (hatched ? cell : 0)
    implicitHeight: cell * 5 + (hatched ? cell * 1.2 : 0)
    onPlainChanged: aim()
    Component.onCompleted: aim()

    FrameAnimation {
        id: springs

        onTriggered: {
            const step = Math.min(0.034, frameTime) / 2;
            let busy = false;
            for (let i = 0; i < 60; i++) {
                let v = root.pixels[i], s = root.speeds[i];
                const t = root.targets[i];
                if (v === t && s === 0)
                    continue;
                for (let k = 0; k < 2; k++) {
                    s += ((t - v) * 320 - s * 17) * step;
                    v += s * step;
                }
                if (Math.abs(s) < 0.05 && Math.abs(t - v) < 0.01) {
                    v = t;
                    s = 0;
                } else {
                    busy = true;
                }
                root.pixels[i] = v;
                root.speeds[i] = s;
            }
            root.upload();
            if (!busy)
                stop();
        }
    }
}
