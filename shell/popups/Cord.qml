import QtQuick
import qs.effects
import qs.services

// A wire between two points, with sockets at its ends and something that runs through it.
Item {
    id: root

    property bool shown: true
    required property point start
    required property point end
    // Where it leaves to. It comes to the end in the same direction.
    property point way: Qt.point(0, 1)
    property real bend: Math.max(8, Math.min(160, Math.hypot(end.x - start.x, end.y - start.y) * 0.45))
    property color tone: Theme.textDim
    // The pointer as a light: the wire shines where it bends towards it. Without it a spark runs
    // through the wire by itself.
    property var light: null

    // Where the light is thrown back, and how strongly: the point of the wire nearest to it.
    readonly property var shine: {
        if (light === null || !visible)
            return null;
        // In plain numbers: this runs for every move of the pointer and every frame of the ends.
        const sx = start.x, sy = start.y, ex = end.x, ey = end.y, lx = light.x, ly = light.y;
        const ax = sx + way.x * bend, ay = sy + way.y * bend, bx = ex - way.x * bend, by = ey - way.y * bend;
        const far = t => {
            const u = 1 - t, a = u * u * u, b = 3 * u * u * t, c = 3 * u * t * t, d = t * t * t;
            const x = a * sx + b * ax + c * bx + d * ex - lx, y = a * sy + b * ay + c * by + d * ey - ly;
            return x * x + y * y;
        };
        let best = 0, near = Infinity;
        for (let i = 0; i <= 20; i++) {
            const here = far(i / 20);
            if (here < near) {
                near = here;
                best = i / 20;
            }
        }
        for (let step = 1 / 40; step > 0.002; step /= 2) {
            for (const t of [Math.max(0, best - step), Math.min(1, best + step)]) {
                const here = far(t);
                if (here < near) {
                    near = here;
                    best = t;
                }
            }
        }
        return {
            along: best,
            power: Math.exp(-Math.sqrt(near) / 320)
        };
    }

    // A point of the curve.
    function spot(t: real): point {
        const u = 1 - t, a = u * u * u, b = 3 * u * u * t, c = 3 * u * t * t, d = t * t * t;
        return Qt.point(a * start.x + b * (start.x + way.x * bend) + c * (end.x - way.x * bend) + d * end.x, a * start.y + b * (start.y + way.y * bend) + c * (end.y - way.y * bend) + d * end.y);
    }

    component Socket: Rectangle {
        required property point at

        x: Math.round(at.x - width / 2)
        y: Math.round(at.y - height / 2)
        width: 10
        height: 10
        color: Theme.surface
        border.width: 2
        border.color: root.tone

        Flare {
            anchors.centerIn: parent
            width: 110
            height: 44
            tone: root.tone
            power: 0.55
        }
    }

    // Most of the wires are never seen.
    Loader {
        active: root.shown
        sourceComponent: Item {
            ShaderEffect {
                readonly property real room: 20
                readonly property real astray: root.bend * 0.06
                readonly property vector4d ends: Qt.vector4d(root.start.x, root.start.y, root.end.x, root.end.y)
                readonly property vector4d pulls: Qt.vector4d(root.start.x + root.way.x * root.bend, root.start.y + root.way.y * root.bend, root.end.x - root.way.x * root.bend, root.end.y - root.way.y * root.bend)
                readonly property color tone: root.tone

                width: 1
                height: 1
                mesh: GridMesh {
                    resolution: Qt.size(40, 1)
                }
                vertexShader: Qt.resolvedUrl("../shaders/wire.vert.qsb")
                fragmentShader: Qt.resolvedUrl("../shaders/wire.frag.qsb")
            }

            Socket {
                at: root.start
            }

            Socket {
                at: root.end
            }

            // What runs through it.
            Rectangle {
                id: packet

                // Goes with the ticks of the screen, and does not ask for frames of its own.
                readonly property real along: root.shine !== null ? root.shine.along : visible ? Look.time * 1000 / (700 + root.bend * 8) % 1 : 0
                readonly property point at: root.spot(along)

                x: at.x - width / 2
                y: at.y - height / 2
                width: 6
                height: 6
                color: Theme.text
                visible: root.shine !== null ? root.shine.power > 0.03 : Look.motion && !SystemStatus.onBattery
                opacity: root.shine !== null ? root.shine.power : 1

                Flare {
                    anchors.centerIn: parent
                    tone: root.tone
                }
            }
        }
    }
}
