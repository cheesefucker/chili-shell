import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.services

// One popup. It lights up like an old screen, hangs from the pointer like jelly when it is
// dragged, stays where it is dropped and closes when it is thrown over an edge.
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
    readonly property bool seen: started || pulled >= 0 || tube.warm > 0
    // The height that the content asks for.
    readonly property real wanted: part.item?.wanted ?? 0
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
    function pluck(power: real): void {
        const place = exit === "left" || exit === "right" ? last.y + height / 2 : last.x + width / 2;
        border.hit(exit, place, power);
    }

    function appear(): void {
        if (tube.warm < 0.1 && pulled < 0) {
            exit = edge;
            last = base;
            across.jump((off.x + base.x) / 2);
            down.jump((off.y + base.y) / 2);
        }
        started = true;
        pluck(900);
        tube.waves.spawn(width / 2, height / 2, 0.5, Theme.textDim);
        tube.waves.tear(0.6);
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
        stiffness: root.dragging ? 620 : 150
        damping: root.dragging ? 40 : 14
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
        id: shift

        target: root.started ? root.push : 0
        stiffness: 260
        damping: 22
        precision: 0.05
    }

    HoverHandler {
        id: hover
    }

    PointHandler {
        id: touch

        onActiveChanged: {
            if (active)
                tube.waves.spawn(point.position.x, point.position.y, 0.7, null);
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
                tube.grip = centroid.pressPosition.y;
                grab = Qt.point(across.target, down.target);
                root.held = grab;
                return;
            }
            const speed = centroid.velocity;
            const x = root.held.x + root.width / 2 + speed.x * 0.16;
            const y = root.held.y + root.height / 2 + speed.y * 0.16;
            const over = x > root.area.width - 12 ? "right" : x < 40 ? "left" : y < 12 ? "top" : y > root.area.height - 12 ? "bottom" : "";
            if (over !== "") {
                root.exit = over;
                Panels.shut(root.name);
                return;
            }
            if (Math.hypot(root.held.x - root.base.x, root.held.y - root.base.y) < 8)
                return;
            const snap = (at, from, to) => Math.max(from, Math.min(to, Math.round(at / 16) * 16));
            Panels.pin(root.name, Qt.point(snap(root.held.x, root.bounds.x, root.bounds.x + root.bounds.width - root.width), snap(root.held.y, root.bounds.y, root.bounds.y + root.bounds.height - root.height)));
            tube.waves.spawn(root.width / 2, root.height / 2, 0.8, Theme.text);
            tube.waves.tear(0.4);
        }
        onActiveTranslationChanged: {
            if (active)
                root.held = Qt.point(grab.x + centroid.scenePosition.x - centroid.scenePressPosition.x, grab.y + centroid.scenePosition.y - centroid.scenePressPosition.y);
        }
    }

    Tube {
        id: tube

        property real lit: root.started ? 1 : 0

        anchors.fill: parent
        warm: root.pulled >= 0 && !root.started ? root.pulled : lit
        place: Qt.point(root.x, root.y)
        moving: across.running || down.running || root.dragging || shift.running

        Behavior on lit {
            NumberAnimation {
                duration: root.started ? 420 : 240
            }
        }

        Surface {
            anchors.fill: parent
            head: 28
            tab: head_.tab
            gap: head_.gap + (part.item?.room ?? 0)
            lit: hover.hovered || root.dragging
        }

        // Clicks do not go through.
        MouseArea {
            anchors.fill: parent
            cursorShape: root.dragging ? Qt.ClosedHandCursor : Qt.ArrowCursor
        }

        Loader {
            id: part

            y: 28
            width: parent.width
            height: parent.height - y
            active: root.seen
            source: Qt.resolvedUrl(`../parts/${root.name[0].toUpperCase()}${root.name.slice(1)}.qml`)
            onLoaded: item.waves = tube.waves
        }

        Head {
            id: head_

            width: parent.width
            icon: part.item?.icon ?? ""
            title: part.item?.title ?? ""
            pinned: Panels.places[root.name] !== undefined
            onClosed: Panels.shut(root.name)
        }
    }
}
