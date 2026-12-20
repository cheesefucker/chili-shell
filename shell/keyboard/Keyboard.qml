import QtQuick
import qs.components
import qs.effects
import qs.services
import "layouts.js" as Layouts

// The on-screen keyboard. One touch area covers all keys, so fingers may overlap,
// slide between keys and hold one key while tapping another.
Item {
    id: root

    property bool split: Daemon.keyboard.split
    property string page: "letters"
    property int shift: 0 // 0 off, 1 for the next key, 2 locked
    property var mods: ({}) // modifier -> 1 for the next key, 2 locked
    property int languageIndex: 0
    property bool tools: !local

    readonly property var languages: Daemon.keyboard.layouts
    readonly property string language: languages[languageIndex % languages.length]
    readonly property var rows: {
        const all = Layouts.rows(language, page, languages.length > 1);
        return local ? all.map(row => row.filter(key => !key.mod && !useless.includes(key.key))) : all;
    }
    readonly property list<string> useless: ["Tab", "Left", "Down", "Up", "Right"]
    readonly property real gap: 8
    readonly property real toolHeight: tools ? 48 : 0
    readonly property real rowHeight: (height - toolHeight - (rows.length - (tools ? 0 : 1)) * gap) / rows.length
    readonly property real hole: split && page !== "number" ? width * 0.26 : 0
    readonly property real keysWidth: page === "number" ? Math.min(width, rowHeight * 6.5) : width

    // Reports the keys instead of pressing them in the focused window.
    property bool local: false

    signal hideRequested
    signal typed(key: string, action: string)

    function send(spec: var, action: string, char: string): void {
        const key = char || spec.key;
        const active = Object.keys(mods).filter(mod => mods[mod] > 0);
        const single = key.length === 1;
        // With Ctrl or Super held a shifted letter means the Shift key itself.
        const upper = shift > 0 && single && key.toUpperCase() !== key;
        if (local) {
            typed(upper ? key.toUpperCase() : key, action);
            return;
        }
        if (shift > 0 && !upper)
            active.push("shift");
        Daemon.send({
            cmd: "key",
            key: upper ? key.toUpperCase() : key,
            action: action,
            mods: active,
            layout: language
        });
    }

    function releaseSticky(): void {
        if (shift === 1)
            shift = 0;
        const locked = {};
        for (const mod of Object.keys(mods)) {
            if (mods[mod] === 2)
                locked[mod] = 2;
        }
        mods = locked;
    }

    function act(spec: var): void {
        switch (spec.action) {
        case "shift":
            shift = shift === 0 ? 1 : shift === 1 && shiftTimer.running ? 2 : 0;
            shiftTimer.restart();
            break;
        case "layer":
            page = page === "letters" ? "symbols" : "letters";
            break;
        case "more":
            page = page === "more" ? "symbols" : "more";
            break;
        case "language":
            languageIndex = (languageIndex + 1) % languages.length;
            break;
        case "hide":
            hideRequested();
            break;
        }
    }

    function toggleMod(mod: string): void {
        const next = Object.assign({}, mods);
        next[mod] = ((next[mod] ?? 0) + 1) % 3;
        mods = next;
        modTimer.mod = mod;
        modTimer.restart();
    }

    // Super on its own opens the launcher, so an unused one is sent as a tap.
    Timer {
        id: modTimer

        property string mod

        interval: 4000
        onTriggered: {
            if (root.mods[mod] === 1)
                root.releaseSticky();
        }
    }

    Timer {
        id: shiftTimer

        interval: 350
    }

    Connections {
        target: Daemon

        function onTextFieldChanged(): void {
            if (Daemon.textField === "number")
                root.page = "number";
            else if (root.page === "number")
                root.page = "letters";
            root.shift = 0;
            root.mods = {};
        }
    }

    Component.onCompleted: {
        if (Daemon.textField === "number")
            page = "number";
    }

    Row {
        id: toolRow

        visible: root.tools
        width: parent.width
        height: 40
        spacing: root.gap

        Repeater {
            model: Layouts.tools

            Key {
                required property var modelData

                spec: Object.assign({
                    kind: "tool"
                }, modelData)
                down: touch.isDown(this)
                width: 72
                height: 40
            }
        }
    }

    Key {
        id: splitKey

        anchors.right: parent.right
        visible: root.tools
        width: 64
        height: 40
        engaged: root.split
        down: touch.isDown(this)
        spec: ({
                kind: "tool",
                icon: "splitscreen_left",
                action: "split"
            })
    }

    Column {
        id: board

        anchors {
            bottom: parent.bottom
            horizontalCenter: parent.horizontalCenter
        }
        width: root.keysWidth
        spacing: root.gap

        Repeater {
            model: root.rows

            Row {
                id: row

                required property var modelData
                readonly property real units: modelData.reduce((sum, key) => sum + key.width, 0)
                readonly property real unit: (board.width - root.hole - (modelData.length - 1) * root.gap) / units
                // The key after which the keyboard is split.
                readonly property int middle: {
                    let sum = 0;
                    return modelData.findIndex(key => (sum += key.width) >= units / 2 - 0.01);
                }

                spacing: root.gap

                Repeater {
                    model: row.modelData

                    Item {
                        id: cell

                        required property var modelData
                        required property int index
                        readonly property bool widened: root.hole > 0 && index === row.middle

                        width: modelData.width * row.unit + (widened ? root.hole : 0)
                        height: root.rowHeight

                        Key {
                            objectName: "key"
                            width: cell.modelData.width * row.unit
                            height: parent.height
                            spec: cell.modelData
                            down: touch.isDown(this)
                            upper: root.shift > 0
                            engaged: spec.action === "shift" ? root.shift > 0 : (root.mods[spec.mod] ?? 0) > 0
                            locked: spec.action === "shift" && root.shift === 2
                        }

                        // A split space bar keeps its other half under the right thumb.
                        Key {
                            visible: cell.widened && spec.key === "space"
                            x: root.hole + width
                            width: cell.modelData.width * row.unit / 2
                            height: parent.height
                            spec: cell.modelData
                            down: touch.isDown(this)
                        }
                    }
                }
            }
        }
    }

    MultiPointTouchArea {
        id: touch

        // point id -> { key, held, popup, x, travel, used }
        property var presses: ({})

        function isDown(key: Item): bool {
            return Object.values(presses).some(press => press.key === key);
        }

        // Finds the key under a point, or the closest one in its row.
        function keyAt(x: real, y: real): Item {
            if (root.tools && y < root.toolHeight - root.gap / 2) {
                if (x >= splitKey.x)
                    return splitKey;
                return closest(toolRow.children.filter(child => child.spec), x, toolRow.x);
            }
            const line = Math.max(0, Math.min(root.rows.length - 1, Math.floor((y - board.y + root.gap / 2) / (root.rowHeight + root.gap))));
            const lines = board.children.filter(child => child.modelData);
            const keys = [];
            for (const cell of lines[line].children) {
                for (const key of cell.children ?? []) {
                    if (key.spec && key.visible)
                        keys.push(key);
                }
            }
            return closest(keys, x, 0);
        }

        function closest(keys: var, x: real, offset: real): Item {
            let best = null;
            let distance = 80;
            for (const key of keys) {
                const left = key.mapToItem(root, 0, 0).x;
                const away = Math.max(left - x, x - left - key.width, 0);
                if (away < distance) {
                    best = key;
                    distance = away;
                }
            }
            return best;
        }

        function changed(): void {
            presses = Object.assign({}, presses);
        }

        function begin(point: var): void {
            // A new finger finishes the letter under the previous one.
            for (const press of Object.values(presses))
                finish(press);
            const key = keyAt(point.x, point.y);
            if (!key)
                return;
            const spec = key.spec;
            const press = {
                key: key,
                spec: spec,
                x: point.x,
                held: false,
                done: false,
                travelled: false
            };
            presses[point.pointId] = press;
            changed();
            // A wave would give a password away.
            if (!root.local) {
                const middle = key.mapToItem(root, key.width / 2, key.height / 2);
                waves.spawn(middle.x, middle.y, 1, null);
            }
            if (spec.repeat) {
                press.held = true;
                root.send(spec, "press", "");
            } else if (spec.action === "split") {
                root.split = !root.split;
                press.done = true;
            } else if (spec.action) {
                root.act(spec);
                press.done = true;
            } else if (spec.mod) {
                root.toggleMod(spec.mod);
                press.done = true;
            } else if (spec.hold) {
                holdTimer.press = press;
                holdTimer.restart();
            }
        }

        function move(point: var): void {
            const press = presses[point.pointId];
            if (!press || press.done)
                return;
            if (popup.press === press) {
                popup.select(point.x);
                return;
            }
            if (press.spec.key === "space") {
                // Sliding along the space bar moves the cursor.
                const step = 18;
                while (Math.abs(point.x - press.x) >= (press.travelled ? step : 2 * step)) {
                    const right = point.x > press.x;
                    press.travelled = true;
                    press.x += (right ? 1 : -1) * step;
                    root.send({
                        key: right ? "Right" : "Left"
                    }, "tap", "");
                }
                return;
            }
            if (press.held)
                return;
            const key = keyAt(point.x, point.y);
            if (key && key !== press.key && key.spec.key && !key.spec.repeat) {
                press.key = key;
                press.spec = key.spec;
                holdTimer.stop();
                if (key.spec.hold) {
                    holdTimer.press = press;
                    holdTimer.restart();
                }
                changed();
            }
        }

        function finish(press: var): void {
            if (press.done)
                return;
            press.done = true;
            if (holdTimer.press === press)
                holdTimer.stop();
            if (press.held) {
                root.send(press.spec, "release", "");
            } else if (popup.press === press) {
                root.send(press.spec, "tap", popup.current);
                popup.press = null;
            } else if (!press.travelled) {
                root.send(press.spec, "tap", "");
            }
            root.releaseSticky();
        }

        function end(point: var): void {
            const press = presses[point.pointId];
            if (!press)
                return;
            finish(press);
            delete presses[point.pointId];
            changed();
        }

        anchors.fill: parent
        onPressed: points => points.forEach(begin)
        onUpdated: points => points.forEach(move)
        onReleased: points => points.forEach(end)
        onCanceled: points => points.forEach(end)

        Component.onDestruction: Object.values(presses).forEach(finish)

        Timer {
            id: holdTimer

            property var press

            interval: 320
            onTriggered: popup.open(press)
        }
    }

    Waves {
        id: waves
    }

    Marks {
        anchors.fill: parent
        visible: waves.wave0.w + waves.wave1.w + waves.wave2.w > 0
        shader: "ripple"
        waves: waves
    }

    // Preview of the letter under the finger.
    Rectangle {
        readonly property var press: Object.values(touch.presses).find(p => !p.done && (p.spec.kind ?? "letter") === "letter") ?? null
        readonly property point origin: press ? press.key.mapToItem(root, 0, 0) : Qt.point(0, 0)

        // Do not show a password to everyone around.
        visible: press !== null && popup.press !== press && !root.local
        x: origin.x + ((press?.key.width ?? 0) - width) / 2
        y: origin.y - height - 6
        width: Math.max(64, press?.key.width ?? 0)
        height: 64
        radius: 20
        color: Theme.primary

        Label {
            anchors.centerIn: parent
            text: parent.press?.key.label ?? ""
            color: Theme.surface
            font.pixelSize: 32
        }
    }

    // Other characters of a held key.
    Rectangle {
        id: popup

        property var press: null
        property int index: 0
        readonly property string options: press?.spec.hold ?? ""
        readonly property string current: options[index] ?? ""
        readonly property real cell: 56

        function open(target: var): void {
            press = target;
            index = 0;
            const origin = target.key.mapToItem(root, 0, 0);
            x = Math.max(0, Math.min(root.width - width, origin.x + target.key.width / 2 - cell / 2 - 6));
            y = origin.y - height - 6;
        }

        function select(position: real): void {
            index = Math.max(0, Math.min(options.length - 1, Math.floor((position - x - 6) / cell)));
        }

        visible: press !== null
        width: options.length * cell + 12
        height: 68
        radius: 24
        color: Theme.surface
        border.width: 1
        border.color: Theme.ring

        Row {
            x: 6
            y: 6

            Repeater {
                model: Array.from(popup.options)

                Rectangle {
                    id: option

                    required property string modelData
                    required property int index

                    width: popup.cell
                    height: 56
                    radius: 18
                    color: index === popup.index ? Theme.primary : "transparent"

                    Label {
                        anchors.centerIn: parent
                        text: root.shift > 0 ? option.modelData.toUpperCase() : option.modelData
                        color: option.index === popup.index ? Theme.surface : Theme.text
                        font.pixelSize: 26
                    }
                }
            }
        }
    }
}
