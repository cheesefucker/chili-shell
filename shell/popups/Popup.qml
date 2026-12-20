import QtQuick
import Quickshell
import qs.components
import qs.deck
import qs.effects
import qs.services

// One popup, as a node. It moves together with the pointer when it is dragged, stays where it is dropped and closes when it is thrown over an edge.
Item {
    id: root

    required property string name
    required property string edge
    required property point home
    required property size size
    // The screen without what belongs to the borders.
    required property rect bounds
    required property size area
    required property bool open
    property int delay: 0
    // Pulled by a finger, or -1.
    property real pulled: -1
    // Pushed to the left by the volume at the edge.
    property real push: 0

    readonly property point base: Panels.places[name] ?? home
    property point last: home
    property point held
    // Follows the held point. Set after the point is known.
    property bool carried: false
    property string exit: edge
    property bool started: false
    readonly property alias dragging: drag.active
    readonly property alias hovered: hover.hovered
    readonly property bool seen: started || pulled >= 0 || tube.warm > 0
    // The height that the content asks for.
    readonly property real wanted: part.item?.wanted ?? 0
    readonly property real head: instrument ? plate.head : head_.height
    // The dashboard is made of instruments on an old screen.
    readonly property bool instrument: Panels.groups.dashboard.includes(name)
    readonly property real lit: tube.warm
    readonly property point off: exit === "right" ? Qt.point(area.width, last.y) : exit === "left" ? Qt.point(Theme.barWidth - size.width, last.y) : exit === "top" ? Qt.point(last.x, -size.height) : Qt.point(last.x, area.height)
    readonly property point goal: {
        if (carried)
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

    function appear(): void {
        if (tube.warm < 0.1 && pulled < 0) {
            exit = edge;
            last = base;
            across.jump((off.x + base.x) / 2);
            down.jump((off.y + base.y) / 2);
        }
        started = true;
        tube.waves.tear(0.9);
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
    }

    Timer {
        id: starting

        interval: root.delay + 1
        onTriggered: root.appear()
    }

    Spring {
        id: across

        target: root.goal.x
        held: root.carried || root.pulled >= 0 && !root.started
        stiffness: 420
        damping: 40
        precision: 0.05
    }

    Spring {
        id: down

        target: root.goal.y
        held: across.held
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

    DragHandler {
        id: drag

        property point grab

        // Where it is dropped, or the edge it is thrown over.
        function drop(): void {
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
            // It lands where it was dropped, without swinging.
            across.velocity = 0;
            down.velocity = 0;
            tube.waves.tear(0.6);
        }

        target: null
        // A finger trembles more than a mouse.
        dragThreshold: Daemon.tablet ? 8 : 3
        onActiveChanged: {
            if (active) {
                Panels.hold();
                grab = Qt.point(across.value, down.value);
                root.held = grab;
                root.carried = true;
                return;
            }
            drop();
            root.carried = false;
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
        psy: root.instrument ? 0.4 : 1
        old: root.instrument
        margin: root.instrument ? 46 : 36
        warm: root.pulled >= 0 && !root.started ? root.pulled : lit
        place: Qt.point(root.x, root.y)
        held: across.held
        moving: across.running || down.running || root.dragging || shift.running

        Behavior on lit {
            NumberAnimation {
                duration: root.started ? 180 : 120
            }
        }

        Surface {
            anchors.fill: parent
            visible: !root.instrument
            head: head_.height
            tone: Theme.head(root.name)
            bright: hover.hovered || root.dragging
            spot: Theme.wire(root.name)
            note: `x${String(Math.round(root.x)).padStart(4, "0")} y${String(Math.round(root.y)).padStart(4, "0")} ${Math.round(root.width)}×${Math.round(root.height)}`
        }

        // Clicks do not go through.
        MouseArea {
            anchors.fill: parent
            cursorShape: root.dragging ? Qt.ClosedHandCursor : Qt.ArrowCursor
        }

        Plate {
            id: plate

            anchors.fill: parent
            visible: root.instrument
            title: part.item?.title ?? ""
            time: root.instrument ? tube.time : 0
            bright: hover.hovered || root.dragging
            near: hover.hovered
            pinned: Panels.places[root.name] !== undefined
            onClosed: Panels.shut(root.name)
        }

        Loader {
            id: part

            y: root.head
            width: parent.width
            height: parent.height - y
            active: root.seen
            source: Qt.resolvedUrl(`../${root.instrument ? "deck" : "parts"}/${root.name[0].toUpperCase()}${root.name.slice(1)}.qml`)
            onLoaded: {
                item.waves = tube.waves;
                item.time = Qt.binding(() => tube.time);
            }
        }

        Head {
            id: head_

            visible: !root.instrument
            width: parent.width
            title: part.item?.title ?? ""
            near: hover.hovered
            pinned: Panels.places[root.name] !== undefined
            onClosed: Panels.shut(root.name)
        }
    }
}
