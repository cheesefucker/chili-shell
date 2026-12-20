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
    readonly property bool shown: from !== null && to !== null && from.seen && to.seen && !from.loose && !to.loose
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

    Cord {
        shown: root.shown
        start: root.start
        end: root.end
        way: root.way
        bend: root.bend
        tone: root.tone
    }
}
