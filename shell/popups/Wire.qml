import QtQuick
import QtQuick.Shapes
import qs.effects
import qs.services

// A wire between two popups. It leaves from the sides that look at each other.
Item {
    id: root

    required property Item from
    required property Item to
    // From a button of the bar: it leaves to the right, and ends at about the same height.
    property bool leash: false
    readonly property bool shown: from !== null && to !== null && from.seen && to.seen
    readonly property real share: shown ? Math.min(from.lit, to.lit) : 0
    readonly property color tone: shown ? Theme.textDim : "transparent"

    readonly property rect a: shown ? Qt.rect(from.x, from.y, from.width, from.height) : Qt.rect(0, 0, 0, 0)
    readonly property rect b: shown ? Qt.rect(to.x, to.y, to.width, to.height) : Qt.rect(0, 0, 0, 0)
    readonly property point way: leash ? Qt.point(1, 0) : b.x >= a.right ? Qt.point(1, 0) : a.x >= b.right ? Qt.point(-1, 0) : b.y >= a.y ? Qt.point(0, 1) : Qt.point(0, -1)
    readonly property point start: leash ? Qt.point(a.x, a.y) : way.x !== 0 ? Qt.point(way.x > 0 ? a.right : a.x, a.y + 13) : Qt.point(a.x + 24, way.y > 0 ? a.bottom : a.y)
    readonly property point end: leash ? Qt.point(b.x, Math.max(b.y + 24, Math.min(a.y - 24, b.bottom - 24))) : way.x !== 0 ? Qt.point(way.x > 0 ? b.x : b.right, b.y + 13) : Qt.point(b.x + 24, way.y > 0 ? b.y : b.bottom)
    readonly property real bend: Math.max(8, Math.min(160, Math.hypot(end.x - start.x, end.y - start.y) * 0.45))

    visible: share > 0
    opacity: share

    // A point of the curve.
    function spot(t: real): point {
        const u = 1 - t, a = u * u * u, b = 3 * u * u * t, c = 3 * u * t * t, d = t * t * t;
        return Qt.point(a * start.x + b * (start.x + way.x * bend) + c * (end.x - way.x * bend) + d * end.x, a * start.y + b * (start.y + way.y * bend) + c * (end.y - way.y * bend) + d * end.y);
    }

    component Strand: Shape {
        id: strand

        property color tone: root.tone
        property real thick: 2
        // Goes its own way in the middle.
        property real astray: 0

        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeColor: strand.tone
            strokeWidth: strand.thick
            fillColor: "transparent"
            startX: root.start.x
            startY: root.start.y

            PathCubic {
                x: root.end.x
                y: root.end.y
                control1X: root.start.x + root.way.x * root.bend + strand.astray
                control1Y: root.start.y + root.way.y * root.bend + strand.astray
                control2X: root.end.x - root.way.x * root.bend - strand.astray
                control2Y: root.end.y - root.way.y * root.bend + strand.astray
            }
        }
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
            Strand {
                tone: Qt.alpha(root.tone, 0.1)
                thick: 14
            }

            Strand {
                tone: Qt.alpha(root.tone, 0.2)
                thick: 6
            }

            Strand {
                tone: Qt.rgba(1, 0.1, 0.5, 0.7)
                thick: 1.5
                astray: root.bend * 0.06
            }

            Strand {
                tone: Qt.rgba(0.1, 0.9, 1, 0.7)
                thick: 1.5
                astray: -root.bend * 0.06
            }

            Strand {}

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
                readonly property real along: visible ? Look.time * 1000 / (700 + root.bend * 8) % 1 : 0
                readonly property point at: root.spot(along)

                x: at.x - width / 2
                y: at.y - height / 2
                width: 6
                height: 6
                color: Theme.text
                visible: Look.motion && !SystemStatus.onBattery

                Flare {
                    anchors.centerIn: parent
                    tone: root.tone
                }
            }
        }
    }
}
