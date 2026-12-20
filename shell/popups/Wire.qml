import QtQuick
import qs.effects
import qs.services

// A wire between two popups. It leaves from the sides that look at each other.
Item {
    id: root

    required property Item from
    required property Item to
    // From a button of the bar: it leaves to the right, and ends at about the same height.
    property bool leash: false
    // The ends face each other, so that many wires can leave one popup side by side.
    property bool spread: false
    property bool bright: false
    readonly property bool shown: from !== null && to !== null && from.seen && to.seen
    readonly property real share: shown ? Math.min(from.lit, to.lit) : 0
    readonly property color tone: !shown ? "transparent" : bright ? Theme.accent : Theme.textDim

    readonly property rect a: shown ? Qt.rect(from.x, from.y, from.width, from.height) : Qt.rect(0, 0, 0, 0)
    readonly property rect b: shown ? Qt.rect(to.x, to.y, to.width, to.height) : Qt.rect(0, 0, 0, 0)
    readonly property point way: leash ? Qt.point(1, 0) : b.x >= a.right ? Qt.point(1, 0) : a.x >= b.right ? Qt.point(-1, 0) : b.y >= a.y ? Qt.point(0, 1) : Qt.point(0, -1)
    readonly property point start: spread ? facing(a, b, way.x !== 0, 1) : leash ? Qt.point(a.x, a.y) : way.x !== 0 ? Qt.point(way.x > 0 ? a.right : a.x, a.y + 13) : Qt.point(a.x + 24, way.y > 0 ? a.bottom : a.y)
    readonly property point end: spread ? facing(b, Qt.rect(start.x, start.y, 0, 0), way.x !== 0, -1) : leash ? Qt.point(b.x, Math.max(b.y + 24, Math.min(a.y - 24, b.bottom - 24))) : way.x !== 0 ? Qt.point(way.x > 0 ? b.x : b.right, b.y + 13) : Qt.point(b.x + 24, way.y > 0 ? b.y : b.bottom)
    readonly property real bend: Math.max(8, Math.min(160, Math.hypot(end.x - start.x, end.y - start.y) * 0.45))

    // On the side of the box that looks the other way, as near to the other as it can be.
    function facing(box: rect, other: rect, level: bool, back: int): point {
        const keep = (at, from, length) => Math.max(from + Math.min(24, length / 2), Math.min(from + length - Math.min(24, length / 2), at));
        if (level)
            return Qt.point(way.x * back > 0 ? box.right : box.x, Math.round(keep(other.y + other.height / 2, box.y, box.height)));
        return Qt.point(Math.round(keep(other.x + other.width / 2, box.x, box.width)), way.y * back > 0 ? box.bottom : box.y);
    }

    visible: share > 0
    opacity: share

    Cord {
        shown: root.shown
        start: root.start
        end: root.end
        way: root.way
        bend: root.bend
        tone: root.tone
    }
}
