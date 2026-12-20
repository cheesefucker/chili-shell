import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.services

// One popup. It jumps out of the nearest edge on springs, follows the pointer when it is
// dragged, leans to its movement, stays where it is dropped and closes when it is thrown
// over an edge.
Item {
    id: root

    required property string name
    required property string edge
    required property point home
    required property size size
    // The screen without what belongs to the borders.
    required property rect bounds
    required property size area
    // Hit when the popup goes through an edge.
    required property Item border
    required property bool open
    property int delay: 0
    // Pulled by a finger, or -1.
    property real pulled: -1
    // Pushed to the left by the volume at the edge.
    property real push: 0

    readonly property point base: Panels.places[name] ?? home
    property point last: home
    property point held
    property string exit: edge
    property bool started: false
    readonly property alias dragging: drag.active
    readonly property alias hovered: hover.hovered
    readonly property bool seen: started || pulled >= 0 || grow.value > 0.505
    readonly property point off: exit === "right" ? Qt.point(area.width, last.y) : exit === "left" ? Qt.point(Theme.barWidth - size.width, last.y) : exit === "top" ? Qt.point(last.x, -size.height) : Qt.point(last.x, area.height)
    readonly property point goal: {
        if (dragging)
            return held;
        if (pulled >= 0)
            return Qt.point(off.x + (base.x - off.x) * pulled, off.y + (base.y - off.y) * pulled);
        return started ? base : off;
    }
    readonly property Region region: Region {
        x: Math.round(root.x)
        y: Math.round(root.y)
        width: root.started ? root.width : 0
        height: root.height
    }

    x: across.value + shift.value
    y: down.value
    width: size.width
    height: size.height
    visible: seen
    opacity: Math.max(0, Math.min(1, (grow.value - 0.5) * 4))
    rotation: Math.max(-7, Math.min(7, across.velocity * 0.004))
    transform: Scale {
        origin.x: root.width / 2
        origin.y: root.height / 2
        xScale: grow.value * (1 + Math.min(0.06, Math.abs(across.velocity) * 0.00004))
        yScale: grow.value * (1 + Math.min(0.06, Math.abs(down.velocity) * 0.00004))
    }

    function pluck(power: real): void {
        const place = exit === "left" || exit === "right" ? last.y + height / 2 : last.x + width / 2;
        border.hit(exit, place, power);
    }

    function appear(): void {
        if (grow.value < 0.52 && pulled < 0) {
            exit = edge;
            last = base;
            across.jump(off.x);
            down.jump(off.y);
        }
        started = true;
        pluck(900);
        waves.spawn(width / 2, height / 2, 0.85, null);
    }

    Component.onCompleted: {
        if (open)
            starting.start();
    }
    onPulledChanged: {
        if (pulled >= 0 && !seen) {
            exit = edge;
            last = base;
        }
    }
    onOpenChanged: {
        if (open) {
            starting.start();
            return;
        }
        starting.stop();
        if (!started)
            return;
        last = Qt.point(across.target, down.target);
        started = false;
        pluck(-700);
    }

    Timer {
        id: starting

        interval: root.delay + 1
        onTriggered: root.appear()
    }

    Spring {
        id: across

        target: root.goal.x
        stiffness: root.dragging ? 520 : 150
        damping: root.dragging ? 34 : 17
        precision: 0.05
    }

    Spring {
        id: down

        target: root.goal.y
        stiffness: across.stiffness
        damping: across.damping
        precision: 0.05
    }

    Spring {
        id: grow

        target: root.dragging ? 1.04 : root.started ? 1 : root.pulled >= 0 ? 0.5 + root.pulled / 2 : 0.5
        stiffness: 190
        damping: 15
    }

    Spring {
        id: shift

        target: root.started ? root.push : 0
        stiffness: 260
        damping: 22
        precision: 0.05
    }

    Waves {
        id: waves

        hovered: hover.hovered
        point: hover.point.position
    }

    HoverHandler {
        id: hover
    }

    PointHandler {
        id: touch

        onActiveChanged: {
            if (active)
                waves.spawn(point.position.x, point.position.y, 1, null);
        }
    }

    DragHandler {
        id: drag

        property point grab

        target: null
        dragThreshold: 8
        onActiveChanged: {
            if (active) {
                Panels.hold();
                grab = Qt.point(across.target, down.target);
                root.held = grab;
                return;
            }
            const speed = centroid.velocity;
            const x = root.held.x + root.width / 2 + speed.x * 0.16;
            const y = root.held.y + root.height / 2 + speed.y * 0.16;
            const over = x > root.area.width - 12 ? "right" : x < 64 ? "left" : y < 12 ? "top" : y > root.area.height - 12 ? "bottom" : "";
            if (over !== "") {
                root.exit = over;
                Panels.shut(root.name);
                return;
            }
            if (Math.hypot(root.held.x - root.base.x, root.held.y - root.base.y) < 8)
                return;
            const snap = (at, from, to) => Math.max(from, Math.min(to, Math.round(at / 20) * 20));
            Panels.pin(root.name, Qt.point(snap(root.held.x, root.bounds.x, root.bounds.x + root.bounds.width - root.width), snap(root.held.y, root.bounds.y, root.bounds.y + root.bounds.height - root.height)));
            waves.spawn(root.width / 2, root.height / 2, 0.6, null);
        }
        onActiveTranslationChanged: {
            if (active)
                root.held = Qt.point(grab.x + centroid.scenePosition.x - centroid.scenePressPosition.x, grab.y + centroid.scenePosition.y - centroid.scenePressPosition.y);
        }
    }

    // News are cards of their own.
    Surface {
        anchors.fill: parent
        visible: root.name !== "news"
    }

    // Clicks do not go through.
    MouseArea {
        anchors.fill: parent
        cursorShape: root.dragging ? Qt.ClosedHandCursor : Qt.ArrowCursor
    }

    Loader {
        anchors.fill: parent
        active: root.seen
        source: Qt.resolvedUrl(`../parts/${root.name[0].toUpperCase()}${root.name.slice(1)}.qml`)
        onLoaded: item.waves = waves
    }
}
