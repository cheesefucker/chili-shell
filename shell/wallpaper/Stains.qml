import QtQuick
import qs.services

// Now and then the colour of a few things on the wallpaper runs out around them, and dries.
Item {
    id: root

    required property Item picture
    // Boxes of the things: left, top, right, bottom.
    required property var things
    property var spots: []
    property real age: 0
    readonly property real life: 3.2

    // Not too large, and not one over another.
    function spill(count: int): void {
        const found = things.filter(box => {
            const share = (box[2] - box[0]) * (box[3] - box[1]) / (width * height);
            return share > 0.003 && share < 0.09;
        });
        const taken = [];
        while (found.length > 0 && taken.length < count) {
            const box = found.splice(Math.floor(Math.random() * found.length), 1)[0];
            if (taken.every(other => box[0] > other[2] || box[2] < other[0] || box[1] > other[3] || box[3] < other[1]))
                taken.push(box);
        }
        show(taken);
    }

    // The smallest thing at this place, or the place itself.
    function touch(x: real, y: real): void {
        const size = box => (box[2] - box[0]) * (box[3] - box[1]);
        const here = things.filter(box => x > box[0] && x < box[2] && y > box[1] && y < box[3]).sort((a, b) => size(a) - size(b));
        show([here[0] ?? [x - 50, y - 50, x + 50, y + 50]]);
    }

    function show(boxes: var): void {
        age = 0;
        spots = boxes.map(box => ({
                    box: box,
                    seed: Math.random() * 90
                }));
    }

    // Half of the frames are enough for something this soft.
    Timer {
        interval: 33
        repeat: true
        running: root.spots.length > 0
        onTriggered: {
            root.age += 0.033;
            if (root.age >= root.life)
                root.spots = [];
        }
    }

    ShaderEffectSource {
        id: paint

        sourceItem: root.spots.length > 0 ? root.picture : null
        visible: false
        smooth: true
        textureSize: Qt.size(Math.ceil(root.width / 2), Math.ceil(root.height / 2))
    }

    Repeater {
        model: root.spots

        ShaderEffect {
            required property var modelData
            readonly property real wide: modelData.box[2] - modelData.box[0]
            readonly property real high: modelData.box[3] - modelData.box[1]
            readonly property ShaderEffectSource source: paint
            readonly property real reach: Math.max(90, Math.min(240, Math.max(wide, high) * 0.8))
            readonly property real seed: modelData.seed
            readonly property real time: root.age
            readonly property real spread: 1 - Math.pow(1 - Math.min(1, root.age / root.life), 2.6)
            readonly property real fade: Math.min(1, root.age / 0.35) * Math.min(1, (root.life - root.age) / 1.5)
            readonly property size size: Qt.size(width, height)
            readonly property vector4d place: Qt.vector4d(x / root.width, y / root.height, width / root.width, height / root.height)
            readonly property vector4d box: Qt.vector4d(width / 2, height / 2, wide / 2, high / 2)

            x: modelData.box[0] - reach * 1.5
            y: modelData.box[1] - reach * 1.5
            width: wide + reach * 3
            height: high + reach * 3
            fragmentShader: Qt.resolvedUrl("../shaders/stain.frag.qsb")
        }
    }
}
