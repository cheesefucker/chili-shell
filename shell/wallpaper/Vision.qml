import QtQuick
import qs.effects
import qs.services

// Looks at the wallpaper like a computer: frames jump to the things on it, follow them, let
// go of them and find others. One more frame follows the pointer.
Item {
    id: root

    required property Item picture
    property bool alive: false
    // Where the pointer is, if it is there.
    property point hand: Qt.point(-9999, -9999)

    readonly property int count: 14
    readonly property real tick: 0.05
    // Boxes of the things on this screen: left, top, right, bottom.
    readonly property var things: {
        const found = [];
        const size = Look.picture?.size ?? [0, 0];
        if (width < 100 || height < 100)
            return found;
        if (size[0] > 0 && size[1] > 0) {
            // As the picture is cropped.
            const scale = Math.max(width / size[0], height / size[1]);
            const wide = size[0] * scale, high = size[1] * scale;
            const left = (width - wide) / 2, top = (height - high) / 2;
            for (const [x, y, w, h] of Look.picture.regions) {
                const box = [Math.max(16, left + x * wide), Math.max(16, top + y * high), Math.min(width - 16, left + (x + w) * wide), Math.min(height - 16, top + (y + h) * high)];
                // Most of it has to be on the screen.
                if (box[2] - box[0] > Math.max(24, w * wide * 0.7) && box[3] - box[1] > Math.max(24, h * high * 0.7))
                    found.push(box);
            }
        }
        // There is nothing to see on a plain picture, or it was not searched.
        const short_ = Math.min(width, height);
        for (let i = found.length; i < 8; i++) {
            const w = short_ * (0.06 + 0.16 * Math.random()), h = short_ * (0.06 + 0.16 * Math.random());
            const x = 40 + Math.random() * (width - w - 80), y = 40 + Math.random() * (height - h - 80);
            found.push([x, y, x + w, y + h]);
        }
        return found;
    }
    // What every frame does. The last one belongs to the pointer.
    property var frames: []

    function chance(share: real): bool {
        return Math.random() < share;
    }

    // Finds everything anew.
    function change(): void {
        if (frames.length === 0)
            frames = Array.from({
                length: count + 1
            }, () => ({
                        thing: -1,
                        box: null,
                        left: 0,
                        blink: 0,
                        kind: 0
                    }));
        frames.forEach((frame, i) => {
            if (i === count)
                return;
            frame.thing = -1;
            frame.blink = 0;
            frame.left = 0.1 + i * 0.07;
        });
        burst.restart();
    }

    function free(): int {
        const left = [];
        for (let i = 0; i < things.length; i++)
            if (!frames.some(frame => frame.thing === i))
                left.push(i);
        // The first ones are more notable.
        return left.length > 0 ? left[Math.floor(Math.pow(Math.random(), 1.5) * left.length)] : -1;
    }

    function aim(frame: var, thing: int): void {
        frame.thing = thing;
        frame.left = 2 + Math.random() * 5;
        const box = things[thing];
        const area = (box[2] - box[0]) * (box[3] - box[1]) / (width * height);
        // A large one does not hide the picture.
        frame.kind = area > 0.06 || chance(0.5) ? (chance(0.3) ? 1 : 0) : 2 + Math.floor(Math.random() * 5);
        if (frame.box === null) {
            // Closes in on it.
            const far = 30 + Math.random() * 90;
            frame.box = [box[0] - far, box[1] - far, box[2] + far, box[3] + far];
        }
    }

    function point(frame: var): void {
        const {
            x,
            y
        } = hand;
        if (x < 0 || y < 0) {
            frame.box = null;
            frame.thing = -1;
            return;
        }
        // The smallest thing under the pointer, or just the place around it.
        let best = null, least = width * height * 0.2;
        for (const box of things) {
            const area = (box[2] - box[0]) * (box[3] - box[1]);
            if (x > box[0] && x < box[2] && y > box[1] && y < box[3] && area < least) {
                least = area;
                best = box;
            }
        }
        const goal = best ? best.map((at, i) => at + (i < 2 ? -8 : 8)) : [x - 28, y - 28, x + 28, y + 28];
        frame.box = goal;
        frame.kind = 1;
    }

    // The frame of the pointer does not wait for the others.
    function track(): void {
        const frame = frames[count];
        const item = boxes.itemAt(count);
        if (!frame || item === null)
            return;
        point(frame);
        item.put(frame.box, frame.kind, -1);
    }

    function step(): void {
        if (frames.length === 0)
            change();
        frames.forEach((frame, i) => {
            const item = boxes.itemAt(i);
            if (item === null)
                return;
            if (i === count) {
                track();
                return;
            }
            frame.left -= tick;
            if (frame.blink > 0) {
                // Lost it.
                frame.blink--;
                if (frame.blink === 0) {
                    frame.box = null;
                    frame.left = 0.3 + Math.random() * 1.5;
                }
            } else if (frame.left <= 0) {
                const next = frame.thing < 0 || chance(0.55) ? free() : -1;
                if (next >= 0) {
                    aim(frame, next);
                } else {
                    frame.thing = -1;
                    frame.blink = frame.box ? 6 : 0;
                    frame.left = 0.5;
                }
            }
            if (frame.box === null || frame.thing < 0 && frame.blink === 0) {
                // After a change the old frames wait for their turn where they are.
                item.put(frame.box, frame.kind, frame.thing);
                return;
            }
            const goal = things[frame.thing];
            if (goal)
                // Never quite sure where the edges are.
                frame.box = frame.box.map((at, n) => at + (goal[n] - at) * 0.38 + (chance(0.05) ? (Math.random() - 0.5) * 18 : 0));
            item.put(frame.blink % 2 === 1 ? null : frame.box, frame.kind, frame.thing);
        });
    }

    onThingsChanged: Qt.callLater(change)
    onHandChanged: track()

    // Long enough to finish a change when it does not move otherwise.
    Timer {
        id: burst

        interval: 2500
    }

    Timer {
        interval: root.tick * 1000
        repeat: true
        running: root.visible && (root.alive || burst.running)
        onTriggered: root.step()
    }

    ShaderEffectSource {
        id: photo

        sourceItem: root.picture
        visible: false
        smooth: false
        textureSize: Qt.size(Math.max(1, Math.round(root.width / Theme.dot)), Math.max(1, Math.round(root.height / Theme.dot)))
    }

    Repeater {
        id: boxes

        model: root.count + 1

        Marks {
            id: box

            required property int index
            readonly property var source: photo
            readonly property vector4d place: Qt.vector4d(x / root.width, y / root.height, width / root.width, height / root.height)
            property real kind: 0
            readonly property real lit: index === root.count || index % 5 === 0 ? 1 : 0
            property int number: 0

            function put(edges: var, kind: int, thing: int): void {
                visible = edges !== null;
                if (!visible)
                    return;
                const [left, top, right, bottom] = edges.map(at => Math.round(at / Theme.dot) * Theme.dot);
                x = left;
                y = top;
                width = Math.max(8, right - left);
                height = Math.max(8, bottom - top);
                box.kind = kind;
                number = thing + 1;
            }

            visible: false
            shader: "vision"

            Rectangle {
                visible: box.number > 0 && box.width > 40
                y: -height
                width: tag.implicitWidth + 6
                height: 18
                color: box.lit ? Theme.accent : Theme.text

                Text {
                    id: tag

                    x: 4
                    anchors.verticalCenter: parent.verticalCenter
                    text: String(box.number).padStart(2, "0")
                    color: Theme.surface
                    font.family: Theme.font
                    font.pixelSize: 16
                }
            }
        }
    }
}
