import QtQuick
import qs.services

// What is behind everything: the picture of the user, and the frames around what is on it.
Item {
    id: root

    property bool alive: false
    // Somebody is here: the frames stand still soon after the pointer does, and after a
    // minute nothing happens by itself.
    readonly property bool watched: watching.running
    readonly property bool awake: waking.running
    property point hand: Qt.point(-9999, -9999)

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

    function stir(): void {
        waking.restart();
        watching.restart();
    }

    Component.onCompleted: {
        if (alive)
            stir();
    }
    onHandChanged: stir()
    onAliveChanged: {
        if (alive)
            stir();
    }

    // The colours run out of some of the things.
    function spill(): void {
        stains.spill(2);
    }

    function touch(x: real, y: real): void {
        stains.touch(x, y);
    }

    // Looks for other things.
    function change(): void {
        stir();
        vision.item?.change();
    }

    Timer {
        id: waking

        interval: 5000
    }

    Timer {
        id: watching

        interval: 60000
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.surface
    }

    Picture {
        id: photo

        anchors.fill: parent
        path: Daemon.wallpaper
    }

    Stains {
        id: stains

        anchors.fill: parent
        picture: photo
        things: root.things
    }

    Loader {
        id: vision

        anchors.fill: parent
        active: Look.vision
        sourceComponent: Vision {
            picture: photo
            things: root.things
            alive: root.alive && root.awake
            hand: root.hand
        }
    }
}
