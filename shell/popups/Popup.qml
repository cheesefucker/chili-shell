import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.services

// One popup, as a node. A block of the dashboard moves together with the pointer when it is dragged, and stays where it is dropped.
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
    // Shows a part of the shell by its name. Otherwise it shows what is put inside of it.
    property bool parted: true
    default property alias content: inside.data
    // Only the blocks of the dashboard go with the hand.
    property bool movable: false
    property bool closable: true
    // Where a block of the dashboard jumps out of, and back into: the middle of them all. Or
    // undefined, and it comes from its edge.
    property var source: undefined
    // The pointer, which it turns to, or null.
    property var hand: null
    property int delay: 0
    // Pulled by a finger, or -1.
    property real pulled: -1
    property bool reached: false
    // The finger has brought it to its place, and it opens when the finger is gone.
    property bool primed: false
    // Its size while it is primed: a little larger when it opens, smaller when it goes.
    property real knock: 1.025
    // It leaves over its edge as it came, and does not go dark where it stands.
    property bool retreats: false
    property bool retreating: false
    // The hand takes it away where it stands: it shrinks into itself and fades, from 0 to 1,
    // where it is gone.
    property real gather: 0
    // The fingers tug the open one a little away from its place, and it springs back.
    property real sag: 0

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

    readonly property point base: home
    property point last: home
    property point held
    onCarriedChanged: pushed = false
    // Follows the held point. Set after the point is known.
    property bool carried: false
    property string exit: edge
    property bool started: false
    // It goes away now: it stays where it stands, and does not fly back into the middle.
    property bool leaving: false
    property bool pushed: false
    readonly property bool dragging: carried
    // Held still for a moment, and so taken: only then it goes with the hand.
    property bool armed: false
    readonly property bool taken: armed || dragging
    readonly property alias hovered: hover.hovered
    readonly property bool seen: started || pulled >= 0 || tube.warm > 0
    // Open, nearly whole, and nearly at its place: the wires are tied to it only then. The long
    // tail of the springs is not waited for.
    readonly property bool settled: started && pulled < 0 && tube.warm > 0.9 && Math.abs(across.value - across.target) < 8 && Math.abs(down.value - down.target) < 8 && Math.abs(swell.value - swell.target) < 0.05
    // The height that the content asks for.
    readonly property real wanted: part.item?.wanted ?? 0
    readonly property real lit: tube.warm * (1 - gather)
    readonly property bool jumps: source !== undefined
    // Changes whenever it turns or moves, for what is tied to its sockets.
    readonly property var pose: [x, y, width, height, scale, bow.value, lean.value]
    readonly property point off: jumps ? Qt.point(source.x - size.width / 2, source.y - size.height / 2) : exit === "right" ? Qt.point(area.width, last.y) : exit === "left" ? Qt.point(Theme.barWidth - size.width, last.y) : exit === "top" ? Qt.point(last.x, -size.height) : Qt.point(last.x, area.height)
    readonly property point goal: {
        if (carried)
            return held;
        if (pulled >= 0)
            return Qt.point(off.x + (base.x - off.x) * pulled, off.y + (base.y - off.y) * pulled);
        return started || leaving ? base : off;
    }
    // Dropped somewhere new, at a point of the grid.
    signal placed(at: point)

    readonly property Region region: Region {
        // The cross is a little outside.
        readonly property real more: root.closable && (root.hovered || Daemon.tablet) ? 10 : 0

        x: Math.round(root.x)
        y: Math.round(root.y - more)
        width: root.started ? root.width + more : 0
        height: root.height + more
    }

    x: across.value + aside + side.value
    y: down.value + sag
    width: size.width
    height: size.height
    visible: seen
    scale: (jumps ? swell.value : 1) * click.value * (1 - 0.6 * gather)
    opacity: 1 - gather

    // Room around the picture for its light, which turns together with it.
    readonly property real halo: 60

    // The middle of a side, in the place of the popups, as it is seen turned.
    function socket(side: string, now: var): point {
        const at = side === "left" ? Qt.point(0, height / 2) : side === "right" ? Qt.point(width, height / 2) : side === "top" ? Qt.point(width / 2, 0) : Qt.point(width / 2, height);
        return parent ? stage.mapToItem(parent, halo + at.x, halo + at.y) : Qt.point(x + at.x, y + at.y);
    }
    // A point of a side, so far along it from its upper or left end, as it is seen.
    function socketAt(side: string, now: var, along: real): point {
        const at = side === "left" ? Qt.point(0, along) : side === "right" ? Qt.point(width, along) : side === "top" ? Qt.point(along, 0) : Qt.point(along, height);
        return parent ? stage.mapToItem(parent, halo + at.x, halo + at.y) : Qt.point(x + at.x, y + at.y);
    }
    // A corner, 0 to 3 from the upper left by rows, in the place of the popups, as it is seen.
    function corner(index: int, now: var): point {
        const at = Qt.point(index % 2 * width, index > 1 ? height : 0);
        return parent ? stage.mapToItem(parent, halo + at.x, halo + at.y) : Qt.point(x + at.x, y + at.y);
    }

    function appear(): void {
        if (tube.warm < 0.1 && pulled < 0) {
            exit = edge;
            last = base;
            if (jumps) {
                across.jump(off.x);
                down.jump(off.y);
                swell.jump(0.25);
                pushed = true;
            } else {
                across.jump((off.x + base.x) / 2);
                down.jump((off.y + base.y) / 2);
            }
        }
        started = true;
        tube.fault = 0.7;
        light(180);
        tube.waves.tear(0.9);
    }

    function settle(): void {
        if (across.running || down.running)
            return;
        pushed = false;
        if (retreating) {
            retreating = false;
            tube.warm = 0;
        }
    }

    // On its way out the picture falls apart into a line, as under the finger that pulls it.
    function fade(): void {
        const way = base.y - off.y;
        const done = way === 0 ? 0 : (down.value - off.y) / way;
        const part = (done - 0.02) / 0.7;
        tube.warm = part <= 0 ? 0.01 : Math.min(1, 0.3 + 0.7 * part);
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
        lighting.stop();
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
            if (retreating)
                return;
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
    // It answers with a knock when the finger brings it to its place, as a key that gives way
    // under it, and lets go of it softly when the finger takes it back.
    onPrimedChanged: {
        if (!primed)
            return;
        click.kick((knock - 1) * 36);
        tube.waves.spawn(width / 2, height / 2, 0.55, null);
        if (knock > 1)
            tube.waves.tear(0.35);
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
            leaving = false;
            retreating = false;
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
        if (retreats) {
            lighting.stop();
            retreating = true;
            return;
        }
        leaving = true;
        // A block of the dashboard goes dark where it stands, before it can reach the middle.
        if (jumps) {
            light(140);
            return;
        }
        light(120);
    }

    NumberAnimation {
        id: lighting

        target: tube
        property: "warm"
        easing.type: root.jumps && !root.started ? Easing.InCubic : Easing.Linear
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
        damping: root.pushed ? root.jumps ? 26 : 17 : 40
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
        onValueChanged: {
            if (root.retreating)
                root.fade();
        }
    }

    // Out of the middle it swells, with a little jump over its size.
    Spring {
        id: swell

        target: root.started || root.pulled >= 0 ? root.taken ? 1.04 : 1 : 0.25
        value: 1
        stiffness: 520
        damping: 22
        precision: 0.002
    }

    Spring {
        id: click

        target: root.primed ? root.knock : 1
        value: 1
        stiffness: 900
        damping: 16
        precision: 0.0005
    }

    // It turns to the pointer, as if it looked at it, and more so in the hand.
    readonly property point toward: {
        if (hand === null || !jumps)
            return Qt.point(0, 0);
        const most = carried ? 14 : 8;
        const reach = 700;
        const dx = hand.x - (x + width / 2), dy = hand.y - (y + height / 2);
        return Qt.point(-most * Math.max(-1, Math.min(1, dy / reach)), most * Math.max(-1, Math.min(1, dx / reach)));
    }

    Spring {
        id: bow

        target: root.toward.x
        stiffness: 120
        damping: 16
        precision: 0.01
    }

    Spring {
        id: lean

        target: root.toward.y
        stiffness: bow.stiffness
        damping: bow.damping
        precision: 0.01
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

    // Held still for a moment, it is taken, and then goes with the hand.
    Timer {
        interval: 380
        running: root.movable && grip.pressed && !grip.stirred && !root.armed && !(part.item?.busy ?? false)
        onTriggered: {
            root.held = Qt.point(across.value, down.value);
            grip.grab = root.held;
            grip.from = grip.hand;
            root.armed = true;
            root.carried = true;
            Panels.hold();
            tube.fault = 0.5;
            tube.waves.tear(0.7);
        }
    }

    // To the nearest point of the grid where it is dropped.
    function drop(): void {
        const speed = Qt.point(across.velocity, down.velocity);
        if (Math.hypot(held.x - base.x, held.y - base.y) < 8)
            return;
        const snap = (at, from, to) => Math.max(from, Math.min(to, Math.round(at / 16) * 16));
        placed(Qt.point(snap(held.x, bounds.x, bounds.x + bounds.width - width), snap(held.y, bounds.y, bounds.y + bounds.height - height)));
        // It lands where it was dropped, without swinging.
        across.velocity = 0;
        down.velocity = 0;
        tube.waves.tear(0.6);
        Panels.bumped(name, Qt.point(x + width / 2, y + height / 2), Math.min(1, 0.45 + Math.hypot(speed.x, speed.y) / 2500));
    }

    function letGo(): void {
        if (carried)
            drop();
        carried = false;
        armed = false;
    }

    Item {
        id: stage

        x: -root.halo
        y: -root.halo
        width: root.width + 2 * root.halo
        height: root.height + 2 * root.halo
        // Drawn first and then turned, so that the picture stays smooth.
        layer.enabled: root.jumps
        layer.smooth: true
        transform: [
            Rotation {
                origin.x: stage.width / 2
                origin.y: stage.height / 2
                axis {
                    x: 1
                    y: 0
                    z: 0
                }
                angle: bow.value
            },
            Rotation {
                origin.x: stage.width / 2
                origin.y: stage.height / 2
                axis {
                    x: 0
                    y: 1
                    z: 0
                }
                angle: lean.value
            }
        ]

        Tube {
            id: tube

            x: root.halo
            y: root.halo
            width: root.width
            height: root.height
            warm: 0
            place: Qt.point(root.x, root.y)
            held: across.held || root.sliding
            moving: across.running || down.running || root.dragging || root.sliding

            // Clicks do not go through. Held still, it takes the block.
            MouseArea {
                id: grip

                // In the place of the whole screen, which does not turn.
                property point hand
                property point from
                property point grab
                property bool stirred: false

                anchors.fill: parent
                preventStealing: root.taken
                cursorShape: root.taken ? Qt.ClosedHandCursor : Qt.ArrowCursor
                onPressed: mouse => {
                    hand = mapToItem(null, mouse.x, mouse.y);
                    from = hand;
                    stirred = false;
                }
                onPositionChanged: mouse => {
                    hand = mapToItem(null, mouse.x, mouse.y);
                    if (root.carried)
                        root.held = Qt.point(grab.x + hand.x - from.x, grab.y + hand.y - from.y);
                    else if (Math.hypot(hand.x - from.x, hand.y - from.y) > (Daemon.tablet ? 10 : 5))
                        stirred = true;
                }
                onReleased: root.letGo()
                onCanceled: root.letGo()
            }

            Surface {
                anchors.fill: parent
                bright: hover.hovered || root.taken || root.primed && root.knock > 1
            }

            // Where it is, while it is carried.
            Words {
                id: spot

                x: parent.width - width - 8
                y: parent.height + 6
                visible: root.taken
                font.pixelSize: 12
                color: Theme.accent

                // Every other number would draw the whole popup anew.
                Timer {
                    interval: 100
                    repeat: true
                    triggeredOnStart: true
                    running: root.taken
                    onTriggered: spot.text = `x${`${Math.round(root.x)}`.padStart(4, "0")} y${`${Math.round(root.y)}`.padStart(4, "0")}`
                }
            }

            Loader {
                id: part

                width: parent.width
                height: parent.height
                active: root.seen && root.parted
                source: Qt.resolvedUrl(`../parts/${root.name[0].toUpperCase()}${root.name.slice(1)}.qml`)
                onLoaded: item.waves = tube.waves
            }

            Item {
                id: inside

                anchors.fill: parent
            }

            // Sits on the corner, so that nothing is under it.
            Rectangle {
                x: parent.width - 17
                y: -9
                width: 26
                height: 26
                radius: 13
                visible: root.closable && (hover.hovered && !root.dragging || Daemon.tablet)
                color: cross.containsMouse ? Theme.error : Theme.surface
                border.width: 2
                border.color: Theme.text

                Icon {
                    anchors.centerIn: parent
                    text: "close"
                    font.pixelSize: 16
                    color: cross.containsMouse ? Theme.surface : Theme.text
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
}
