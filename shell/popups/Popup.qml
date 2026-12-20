import QtQuick
import Quickshell
import qs.components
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
    property bool reached: false

    // It stands on a page that is turned: how far away it is now.
    property real aside: 0
    // The same in pages, or -1 if it is on none.
    property real away: -1
    // It comes or goes with its page, and not by itself.
    property var turned: () => false
    // Two fingers push it to the side.
    property real pushedBy: 0
    property bool pushing: false
    readonly property bool sliding: aside !== 0 || pushing || side.running

    readonly property point base: Panels.places[name] ?? home
    property point last: home
    property point held
    onCarriedChanged: pushed = false
    // Follows the held point. Set after the point is known.
    property bool carried: false
    property string exit: edge
    property bool started: false
    property bool pushed: false
    readonly property alias dragging: drag.active
    // It was taken out of its place, so no wire holds it.
    readonly property bool loose: dragging || carried || Panels.places[name] !== undefined
    readonly property alias hovered: hover.hovered
    readonly property bool seen: started || pulled >= 0 || tube.warm > 0
    // The height that the content asks for.
    readonly property real wanted: part.item?.wanted ?? 0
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
        // The cross is a little outside.
        readonly property real more: root.hovered || Daemon.tablet ? 10 : 0

        x: Math.round(root.x)
        y: Math.round(root.y - more)
        width: root.started ? root.width + more : 0
        height: root.height + more
    }

    x: across.value + aside + side.value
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
        tube.fault = 0.7;
        light(180);
        tube.waves.tear(0.9);
    }

    function settle(): void {
        if (!across.running && !down.running)
            pushed = false;
    }

    // On the way between two pages the picture falls apart into a line, or gathers itself out of
    // it, as under the hand that pulls the drawer.
    function tune(): void {
        lighting.stop();
        tube.fault = away > 0 ? 1.5 : 0.7;
        // The ones below are out a little earlier.
        const part = 1 - (away - 0.06) / (0.7 - delay * 0.0006);
        tube.warm = away === 0 ? 1 : Math.max(0.01, Math.min(1, 0.3 + 0.7 * part));
    }

    // Goes on from the light that it has.
    function light(duration: int): void {
        lighting.to = started ? 1 : 0;
        lighting.duration = duration;
        lighting.restart();
    }

    Component.onCompleted: {
        if (open)
            starting.start();
    }
    onEdgeChanged: {
        if (started)
            exit = edge;
    }
    onPulledChanged: {
        const first = pulled >= 0 && !reached;
        reached = pulled >= 0;
        if (first && !started && tube.warm < 0.1) {
            exit = edge;
            last = base;
        }
        if (pulled < 0) {
            if (!started || tube.warm < 1)
                light(started ? 60 + 200 * (1 - tube.warm) : 120);
            return;
        }
        // The picture gathers itself under the hand, and falls apart on the way back. The ones
        // below are a little late.
        lighting.stop();
        tube.fault = 1.5;
        const part = (pulled - 0.02 - delay * 0.001) / 0.7;
        // Up to 0.3 it is only a line.
        tube.warm = part <= 0 ? 0.01 : Math.min(1, 0.3 + 0.7 * part);
    }
    onAwayChanged: {
        if (started && away >= 0)
            tune();
    }
    onOpenChanged: {
        if (turned()) {
            starting.stop();
            lighting.stop();
            exit = edge;
            last = base;
            started = open;
            across.jump(across.target);
            down.jump(down.target);
            if (open)
                tune();
            else
                tube.warm = 0;
            return;
        }
        if (open) {
            // It is already in the hand, and only goes on from there.
            if (pulled >= 0) {
                started = true;
                light(60 + 200 * (1 - tube.warm));
            } else {
                starting.start();
            }
            return;
        }
        starting.stop();
        if (!started)
            return;
        last = Qt.point(across.target, down.target);
        started = false;
        pushed = false;
        light(120);
    }

    NumberAnimation {
        id: lighting

        target: tube
        property: "warm"
    }

    Timer {
        id: starting

        interval: root.delay + 1
        onTriggered: root.appear()
    }

    Spring {
        id: across

        target: root.goal.x
        held: root.carried || root.pulled >= 0
        stiffness: 420
        // It swings after a push, and otherwise goes straight to its place.
        damping: root.pushed ? 17 : 40
        precision: 0.05
        onRunningChanged: root.settle()
    }

    Spring {
        id: down

        target: root.goal.y
        held: across.held
        stiffness: across.stiffness
        damping: across.damping
        precision: 0.05
        onRunningChanged: root.settle()
    }

    Spring {
        id: side

        target: root.pushedBy
        held: root.pushing
        stiffness: 420
        damping: 40
        precision: 0.05
    }

    Connections {
        target: Panels
        enabled: root.started && !root.carried && Look.trails

        // Away from what has landed, and back.
        function onBumped(name: string, at: point, power: real): void {
            if (name === root.name)
                return;
            const x = root.x + root.width / 2 - at.x, y = root.y + root.height / 2 - at.y;
            const far = Math.max(1, Math.hypot(x, y));
            const push = 1700 * power * Math.exp(-far / 520);
            if (push < 60)
                return;
            root.pushed = true;
            across.kick(x / far * push);
            down.kick(y / far * push);
        }
    }

    HoverHandler {
        id: hover

        margin: 10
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
            Panels.bumped(root.name, Qt.point(root.x + root.width / 2, root.y + root.height / 2), Math.min(1, 0.45 + Math.hypot(speed.x, speed.y) / 2500));
        }

        enabled: active || !(part.item?.busy ?? false)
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

        anchors.fill: parent
        warm: 0
        place: Qt.point(root.x, root.y)
        held: across.held || root.sliding
        moving: across.running || down.running || root.dragging || root.sliding
        // What was put somewhere may stay for the whole day: it lives under the pointer.
        alive: hover.hovered || Panels.places[root.name] === undefined

        // Clicks do not go through.
        MouseArea {
            anchors.fill: parent
            cursorShape: root.dragging ? Qt.ClosedHandCursor : Qt.ArrowCursor
        }

        Surface {
            anchors.fill: parent
            bright: hover.hovered || root.dragging
        }

        // Where it is, while it is carried.
        Words {
            id: spot

            x: parent.width - width - 8
            y: parent.height + 6
            visible: root.dragging
            font.pixelSize: 12
            color: Theme.accent

            // Every other number would draw the whole popup anew.
            Timer {
                interval: 100
                repeat: true
                triggeredOnStart: true
                running: root.dragging
                onTriggered: spot.text = `x${`${Math.round(root.x)}`.padStart(4, "0")} y${`${Math.round(root.y)}`.padStart(4, "0")}`
            }
        }

        Loader {
            id: part

            width: parent.width
            height: parent.height
            active: root.seen
            source: Qt.resolvedUrl(`../parts/${root.name[0].toUpperCase()}${root.name.slice(1)}.qml`)
            onLoaded: item.waves = tube.waves
        }

        // Sits on the corner, so that nothing is under it.
        Rectangle {
            readonly property bool pinned: Panels.places[root.name] !== undefined

            x: parent.width - 17
            y: -9
            width: 26
            height: 26
            radius: 13
            visible: hover.hovered && !root.dragging || Daemon.tablet
            color: cross.containsMouse ? Theme.error : pinned ? Theme.accent : Theme.surface
            border.width: 2
            border.color: Theme.text

            Icon {
                anchors.centerIn: parent
                text: "close"
                font.pixelSize: 16
                color: cross.containsMouse || parent.pinned ? Theme.surface : Theme.text
            }

            MouseArea {
                id: cross

                anchors.fill: parent
                hoverEnabled: true
                onClicked: Panels.shut(root.name)
            }
        }
    }
}
