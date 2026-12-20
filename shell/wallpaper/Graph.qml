import QtQuick
import qs.effects
import qs.services

// A graph over the wallpaper. It builds itself, sends sparks along its edges, and after a
// while turns into another one.
Item {
    id: root

    property bool alive: false
    // Where the pointer is, if it is there.
    property point hand: Qt.point(-9999, -9999)

    readonly property int count: 28
    readonly property int most: 60
    readonly property var kinds: ["cloud", "tree", "ring", "lattice", "layers", "hubs"]
    property int kind: Math.floor(Math.random() * 6)
    property int turns: 0
    // Proportions of the screen that the graph was laid out for.
    property real shape: 0
    property real time: 0
    // Seconds since this graph began.
    property real age: 0

    // Where every node is, was and will be, in parts of the screen.
    property var points: []
    property var lines: []
    property var sparks: []

    function around(x: real, y: real): var {
        return [0.08 + 0.84 * x, 0.1 + 0.8 * y];
    }

    // Places of the nodes, and pairs of them.
    function layout(kind: string): var {
        const places = [], pairs = [];
        const ratio = width / Math.max(1, height);
        const link = (a, b) => pairs.push([a, b]);
        if (kind === "cloud") {
            const far = (a, b) => Math.hypot((a[0] - b[0]) * ratio, a[1] - b[1]);
            while (places.length < count) {
                // The loneliest of several random places.
                let best = null, most = -1;
                for (let i = 0; i < 12; i++) {
                    const place = around(Math.random(), Math.random());
                    const room = Math.min(9, ...places.map(other => far(place, other)));
                    if (room > most) {
                        most = room;
                        best = place;
                    }
                }
                places.push(best);
            }
            for (let i = 1; i < count; i++) {
                const near = places.slice(0, i).map((place, n) => [far(place, places[i]), n]).sort((a, b) => a[0] - b[0]);
                link(near[0][1], i);
                if (near.length > 1 && near[1][0] < 0.36)
                    link(near[1][1], i);
            }
        } else if (kind === "tree") {
            const levels = [1, 3, 8, 16];
            let first = 0, above = 0;
            levels.forEach((size, level) => {
                for (let i = 0; i < size; i++) {
                    places.push(ratio > 1 ? around(level / 3, (i + 0.5) / size) : around((i + 0.5) / size, level / 3));
                    if (level > 0)
                        link(above + Math.floor(i / size * levels[level - 1]), first + i);
                }
                above = first;
                first += size;
            });
        } else if (kind === "ring") {
            const wide = Math.min(1, 1 / ratio), high = Math.min(1, ratio);
            places.push([0.5, 0.5]);
            for (const [size, reach, from] of [[9, 0.2, 1], [18, 0.4, 10]]) {
                for (let i = 0; i < size; i++) {
                    const angle = i / size * 2 * Math.PI - 1.57;
                    places.push([0.5 + Math.cos(angle) * reach * wide, 0.5 + Math.sin(angle) * reach * high]);
                    link(from + i, from + (i + 1) % size);
                    if (from === 1)
                        link(0, 1 + i);
                    else if (i % 2 === 0)
                        link(1 + i / 2, 10 + i);
                }
            }
        } else if (kind === "lattice") {
            for (let i = 0; i < count; i++) {
                const x = i % 7, y = Math.floor(i / 7);
                places.push(around((x + y * 0.5) / 7.5, y / 3));
                if (x > 0)
                    link(i - 1, i);
                if (y > 0)
                    link(i - 7, i);
            }
        } else if (kind === "layers") {
            const levels = [4, 7, 8, 6, 3];
            let first = 0, above = 0;
            levels.forEach((size, level) => {
                for (let i = 0; i < size; i++) {
                    const step = 0.9 / 8, across = 0.5 + (i - (size - 1) / 2) * step;
                    places.push(ratio > 1 ? around(level / 4, across) : around(across, level / 4));
                    if (level > 0) {
                        const behind = levels[level - 1], at = Math.round(i / Math.max(1, size - 1) * (behind - 1));
                        link(above + at, first + i);
                        link(above + (at + 1 + i % 2) % behind, first + i);
                    }
                }
                above = first;
                first += size;
            });
        } else {
            for (let hub = 0; hub < 4; hub++) {
                const middle = around([0.18, 0.42, 0.62, 0.86][hub], [0.3, 0.74, 0.22, 0.66][hub]);
                places.push(middle);
                if (hub > 0)
                    link((hub - 1) * 7, hub * 7);
                for (let i = 0; i < 6; i++) {
                    const angle = i / 6 * 2 * Math.PI + hub, reach = 0.13 + 0.05 * (i % 2);
                    places.push([middle[0] + Math.cos(angle) * reach / Math.max(1, ratio), middle[1] + Math.sin(angle) * reach * Math.min(1, ratio)]);
                    link(hub * 7, hub * 7 + 1 + i);
                }
            }
        }
        return {
            places: places,
            pairs: pairs.slice(0, most)
        };
    }

    function change(): void {
        if (width < 100 || height < 100)
            return;
        shape = width / height;
        // Every other time it falls apart and is built anew.
        const fresh = points.length === 0 || turns % 2 === 0;
        turns++;
        kind = (kind + 1 + Math.floor(Math.random() * (kinds.length - 1))) % kinds.length;
        const next = layout(kinds[kind]);

        // From the first node outwards.
        const depth = new Array(count).fill(-1);
        const order = [];
        depth[0] = 0;
        let queue = [0];
        const left = new Set(next.pairs);
        while (queue.length > 0) {
            const node = queue.shift();
            // A copy: the engine skips items of a set that shrinks under the loop.
            for (const pair of [...left]) {
                const at = pair.indexOf(node);
                if (at < 0)
                    continue;
                left.delete(pair);
                const other = pair[1 - at];
                if (depth[other] < 0) {
                    depth[other] = depth[node] + 1;
                    queue.push(other);
                }
                order.push([node, other, depth[node]]);
            }
        }

        const start = points.length === 0 ? 0.2 : fresh ? 0.9 : 0.5;
        const old = points;
        points = next.places.map((place, i) => ({
                    from: old[i] ? spot(old[i]) : place,
                    to: place,
                    // Shrinks, jumps and grows, or glides.
                    fresh: fresh,
                    had: old.length > 0,
                    start: fresh ? start + Math.max(0, depth[i]) * 0.34 : i * 0.015,
                    lit: 0,
                    big: order.filter(line => line[0] === i || line[1] === i).length > 3
                }));
        const kept = fresh ? [] : lines.filter(line => line.to > 0 && order.some(([a, b]) => a === line.a && b === line.b));
        const gone = lines.filter(line => line.part > 0 && !kept.includes(line)).slice(0, most);
        for (const line of gone)
            line.to = 0;
        const added = order.filter(([a, b]) => !kept.some(line => line.a === a && line.b === b)).map(([a, b, level], i) => ({
                    a: a,
                    b: b,
                    part: 0,
                    to: 1,
                    start: start + level * 0.34 + (i % 5) * 0.03
                }));
        lines = [...kept, ...gone, ...added].slice(0, 2 * most);
        sparks = [];
        age = 0;
        burst.restart();
    }

    function smooth(part: real): real {
        const t = Math.max(0, Math.min(1, part));
        return t * t * (3 - 2 * t);
    }

    function spot(point: var): var {
        if (point.fresh)
            return age < 0.45 && point.had ? point.from : point.to;
        const part = smooth((age - point.start) / 1.2);
        return [point.from[0] + (point.to[0] - point.from[0]) * part, point.from[1] + (point.to[1] - point.from[1]) * part];
    }

    function step(passed: real): void {
        time += passed;
        age += passed;
        if (points.length === 0 || age > 13) {
            change();
            return;
        }
        const places = points.map((point, i) => {
            const at = spot(point);
            let x = at[0] * width + Math.sin(time * 0.6 + i * 1.7) * 5, y = at[1] * height + Math.cos(time * 0.5 + i * 2.3) * 5;
            // Leans to the pointer.
            const dx = hand.x - x, dy = hand.y - y, far = Math.hypot(dx, dy);
            const near = Math.max(0, 1 - far / 240);
            x += dx * near * 0.3;
            y += dy * near * 0.3;
            point.lit = Math.max(near > 0.35 ? 1 : 0, point.lit - passed * 2.5);
            return [x, y];
        });
        points.forEach((point, i) => {
            const item = nodes.itemAt(i);
            if (item === null)
                return;
            let size = 1;
            if (point.fresh)
                size = age < 0.45 && point.had ? 1 - age / 0.45 : smooth((age - point.start) / 0.3);
            const full = (point.big ? 14 : 10) + (point.lit > 0.2 ? 4 : 0);
            item.width = Math.round(full * size / 2) * 2;
            item.x = Math.round((places[i][0] - item.width / 2) / 2) * 2;
            item.y = Math.round((places[i][1] - item.width / 2) / 2) * 2;
            item.lit = point.lit > 0.2;
        });
        for (const line of lines) {
            if (line.to === 0)
                line.part = Math.max(0, line.part - passed * 2.6);
            else if (age > line.start)
                line.part = Math.min(1, line.part + passed * 2.8);
        }
        for (let i = 0; i < edges.count; i++) {
            const item = edges.itemAt(i), line = lines[i];
            item.visible = line !== undefined && line.part > 0;
            if (!item.visible)
                continue;
            const a = places[line.a], b = places[line.b];
            item.x = a[0];
            item.y = a[1] - 1;
            item.width = Math.hypot(b[0] - a[0], b[1] - a[1]) * line.part;
            item.rotation = Math.atan2(b[1] - a[1], b[0] - a[0]) * 180 / Math.PI;
            item.lit = points[line.a].lit > 0.2 && points[line.b].lit > 0.2;
        }
        const ready = lines.filter(line => line.part === 1 && line.to === 1);
        if (sparks.length < 7 && ready.length > 8 && Math.random() < 0.12)
            sparks.push({
                at: ready[Math.floor(Math.random() * ready.length)].a,
                line: null,
                part: 1,
                left: 9
            });
        for (const spark of sparks) {
            spark.part += passed * 1.5;
            if (spark.part < 1)
                continue;
            if (spark.line !== null) {
                spark.at = spark.back ? spark.line.a : spark.line.b;
                points[spark.at].lit = 0.7;
            }
            const ways = ready.filter(line => line !== spark.line && (line.a === spark.at || line.b === spark.at));
            spark.left--;
            if (ways.length === 0 || spark.left < 0) {
                spark.left = -1;
                continue;
            }
            spark.line = ways[Math.floor(Math.random() * ways.length)];
            spark.back = spark.line.b === spark.at;
            spark.part = 0;
        }
        sparks = sparks.filter(spark => spark.left >= 0);
        for (let i = 0; i < lights.count; i++) {
            const item = lights.itemAt(i), spark = sparks[i];
            item.visible = spark !== undefined;
            if (!item.visible)
                continue;
            const a = places[spark.line.a], b = places[spark.line.b], part = spark.back ? 1 - spark.part : spark.part;
            item.x = Math.round((a[0] + (b[0] - a[0]) * part) / 2) * 2 - 4;
            item.y = Math.round((a[1] + (b[1] - a[1]) * part) / 2) * 2 - 4;
        }
    }

    function fit(): void {
        if (Math.abs(width / Math.max(1, height) - shape) > 0.05)
            change();
    }

    onWidthChanged: Qt.callLater(fit)
    onHeightChanged: Qt.callLater(fit)

    // Long enough to finish a change when it does not move otherwise.
    Timer {
        id: burst

        interval: 4000
    }

    Timer {
        interval: 50
        repeat: true
        running: root.visible && (root.alive || burst.running)
        onTriggered: root.step(0.05)
    }

    Item {
        id: field

        anchors.fill: parent

        Repeater {
            id: edges

            model: 2 * root.most

            Rectangle {
                property bool lit: false

                visible: false
                height: 2
                transformOrigin: Item.Left
                antialiasing: false
                color: lit ? Theme.accent : Theme.text
            }
        }

        Repeater {
            id: lights

            model: 7

            Rectangle {
                visible: false
                width: 8
                height: 8
                color: Theme.accent
            }
        }

        Repeater {
            id: nodes

            model: root.count

            Rectangle {
                property bool lit: false

                height: width
                color: lit ? Theme.accent : Theme.surface
                border.width: 2
                border.color: lit ? Theme.accent : Theme.text
            }
        }
    }

    Marks {
        readonly property ShaderEffectSource source: ShaderEffectSource {
            sourceItem: field
            hideSource: true
            smooth: false
            textureSize: Qt.size(Math.max(1, Math.round(root.width / Theme.dot)), Math.max(1, Math.round(root.height / Theme.dot)))
        }

        anchors.fill: parent
        shader: "wire"
    }
}
