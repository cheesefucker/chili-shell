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
    // The ends are in the middles of the sides that look at each other, and turn with the popups.
    property bool spread: false
    property bool bright: false
    // The pointer, whose light the wire throws back, or null.
    property var light: null
    readonly property bool shown: from !== null && to !== null && from.seen && to.seen
    readonly property real share: shown ? Math.min(from.lit, to.lit) : 0
    // Cut by a hand that takes the popups away.
    property bool cut: false
    // Both ends have come to rest once, after they were opened. Until then the wire would only
    // run after them.
    readonly property bool settled: shown && (from.settled ?? true) && (to.settled ?? true)
    readonly property bool open: shown && (from.started ?? true) && (to.started ?? true)
    property bool tied: false
    property real come: 0
    // Seen now. Until then its ends are not looked for, which would be done for every frame of
    // the popups that open.
    readonly property bool drawn: shown && come > 0 && !cut

    onSettledChanged: {
        if (settled && !tied) {
            tied = true;
            coming.restart();
        }
    }
    onOpenChanged: {
        if (open)
            return;
        tied = false;
        coming.stop();
        come = 0;
    }

    NumberAnimation {
        id: coming

        target: root
        property: "come"
        from: 0
        to: 1
        duration: 140
        easing.type: Easing.OutCubic
    }
    readonly property color tone: !shown ? "transparent" : bright ? Theme.accent : Theme.textDim

    readonly property rect a: drawn ? Qt.rect(from.x, from.y, from.width, from.height) : Qt.rect(0, 0, 0, 0)
    readonly property rect b: drawn ? Qt.rect(to.x, to.y, to.width, to.height) : Qt.rect(0, 0, 0, 0)
    readonly property point way: leash ? Qt.point(1, 0) : b.x >= a.right ? Qt.point(1, 0) : a.x >= b.right ? Qt.point(-1, 0) : b.y >= a.y ? Qt.point(0, 1) : Qt.point(0, -1)
    readonly property string out: way.x > 0 ? "right" : way.x < 0 ? "left" : way.y > 0 ? "bottom" : "top"
    readonly property string back: way.x > 0 ? "left" : way.x < 0 ? "right" : way.y > 0 ? "top" : "bottom"
    // Neat: the ends stand on what the two sides share, a little apart towards the middles of their
    // popups, so that the wire swings softly across the gap, and it bends no further than the gap
    // is wide.
    property bool neat: false
    readonly property real gap: way.x > 0 ? b.x - a.right : way.x < 0 ? a.x - b.right : way.y > 0 ? b.y - a.bottom : a.y - b.bottom
    readonly property real shared: {
        if (!neat || !drawn)
            return NaN;
        const low = way.x !== 0 ? Math.max(a.y, b.y) : Math.max(a.x, b.x);
        const high = way.x !== 0 ? Math.min(a.bottom, b.bottom) : Math.min(a.right, b.right);
        return high - low >= 24 ? (low + high) / 2 : NaN;
    }
    readonly property real span: {
        const low = way.x !== 0 ? Math.max(a.y, b.y) : Math.max(a.x, b.x);
        const high = way.x !== 0 ? Math.min(a.bottom, b.bottom) : Math.min(a.right, b.right);
        return high - low;
    }
    // How far apart the ends are along the sides.
    readonly property real skew: {
        const away = way.x !== 0 ? b.y + b.height / 2 - a.y - a.height / 2 : b.x + b.width / 2 - a.x - a.width / 2;
        return (away < 0 ? -1 : 1) * Math.min(span / 3, Math.max(40, Math.abs(away) * 0.35));
    }
    readonly property bool facing: !isNaN(shared)
    readonly property point start: !drawn ? Qt.point(0, 0) : spread && facing ? from.socketAt(out, from.pose, shared - skew / 2 - (way.x !== 0 ? a.y : a.x)) : spread ? from.socket(out, from.pose) : leash ? Qt.point(a.x, a.y) : way.x !== 0 ? Qt.point(way.x > 0 ? a.right : a.x, a.y + 13) : Qt.point(a.x + 24, way.y > 0 ? a.bottom : a.y)
    readonly property point end: !drawn ? Qt.point(0, 0) : spread && facing ? to.socketAt(back, to.pose, shared + skew / 2 - (way.x !== 0 ? b.y : b.x)) : spread ? to.socket(back, to.pose) : leash ? Qt.point(b.x, Math.max(b.y + 24, Math.min(a.y - 24, b.bottom - 24))) : way.x !== 0 ? Qt.point(way.x > 0 ? b.x : b.right, b.y + 13) : Qt.point(b.x + 24, way.y > 0 ? b.y : b.bottom)
    readonly property real bend: Math.max(8, Math.min(neat ? Math.max(8, gap * 0.9) : 160, Math.hypot(end.x - start.x, end.y - start.y) * 0.45))

    visible: drawn && share > 0
    opacity: share * come

    Cord {
        shown: root.shown
        start: root.start
        end: root.end
        way: root.way
        bend: root.bend
        tone: root.tone
        light: root.light
    }
}
