import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import qs.effects
import qs.gestures
import qs.osd
import qs.services

// Holds the popups of a screen. The window exists only while there are any.
Scope {
    id: root

    required property ShellScreen screen
    required property real bottomInset
    required property real topInset
    required property var shell
    required property var levels

    readonly property bool here: Panels.partsScreen === screen.name && Panels.parts.length > 0
    readonly property bool pulling: Panels.pulledScreen === screen.name && Panels.groups[Panels.pulled] !== undefined
    // The window is there before the hand begins to pull.
    readonly property bool wanted: here || pulling || levels.hovered
    property bool loaded: false

    onWantedChanged: {
        if (wanted)
            loaded = true;
    }

    // Lets the last one leave the screen.
    Timer {
        interval: 1200
        running: root.loaded && !root.wanted
        onTriggered: root.loaded = false
    }

    LazyLoader {
        // Made once, in the background. While there is nothing to show the window is one
        // transparent point: to make it anew takes longer than to draw it.
        loading: true

        PanelWindow {
            id: window

            // The compositor has made it large.
            readonly property bool ready: root.loaded && width > 1 && height > 1

            readonly property real start: Daemon.tablet ? 24 : Theme.barWidth + 28
            readonly property real upper: root.topInset + (Daemon.tablet ? 16 : height < 820 ? 14 : 34)
            readonly property real lower: height - root.bottomInset - 14
            readonly property real end: width - Daemon.frameThickness - 24
            readonly property real gap: 24
            readonly property bool dragging: popups.count > 0 && popups.held
            // The dashboard is open: it takes the whole screen, with its grid, and sees the pointer
            // everywhere.
            readonly property bool board: root.here && Panels.partOpen("topics")
            // The drawer of the right edge is open: it takes the whole screen too, as the dashboard.
            readonly property bool drawer: root.here && Panels.drawerOpen
            readonly property var hand: (board || drawer) && sight.hovered ? sight.point.position : null
            // Where the island of the levels stands, on this screen, while the drawer is out.
            readonly property var island: drawer && root.levels.isle.width > 0 ? root.levels.isle : null
            // The middle of the news and the modes, where they jump out of.
            readonly property point dock: {
                const names = ["news", "modes"].filter(name => homes[name] && sizes[name]);
                let left = width, top = height, right = 0, bottom = 0;
                for (const name of names) {
                    left = Math.min(left, homes[name].x);
                    top = Math.min(top, homes[name].y);
                    right = Math.max(right, homes[name].x + sizes[name].width);
                    bottom = Math.max(bottom, homes[name].y + sizes[name].height);
                }
                return right > left ? Qt.point((left + right) / 2, (top + bottom) / 2) : Qt.point(width / 2, height / 2);
            }
            // The middle of the blocks of the theme that is shown, where they jump out of.
            readonly property point hub: {
                const theme = Panels.themes.find(other => other.name === Panels.theme) ?? Panels.themes[0];
                const names = ["topics", ...theme.left, ...theme.right, ...theme.wide].filter(name => Panels.exists(name) && homes[name]);
                let left = width, top = height, right = 0, bottom = 0;
                for (const name of names) {
                    left = Math.min(left, homes[name].x);
                    top = Math.min(top, homes[name].y);
                    right = Math.max(right, homes[name].x + sizes[name].width);
                    bottom = Math.max(bottom, homes[name].y + sizes[name].height);
                }
                return right > left ? Qt.point((left + right) / 2, (top + bottom) / 2) : Qt.point(width / 2, height / 2);
            }
            readonly property bool hovered: popups.touched || ground.hovered
            // What was opened by the pointer keeps it between the popups too, and on the way to
            // them from the edge.
            readonly property rect floor: {
                if (!root.here || !Panels.hovering)
                    return Qt.rect(0, 0, 0, 0);
                let left = width, right = 0, low = 0;
                for (const name of Panels.parts) {
                    const at = homes[name], size = sizes[name];
                    if (Panels.beside[name] !== undefined || !at || !size)
                        continue;
                    left = Math.min(left, at.x - 24);
                    right = Math.max(right, at.x + size.width + 24);
                    low = Math.max(low, Math.min(at.y + size.height, lower) + 24);
                }
                return right > left ? Qt.rect(left, 0, right - left, low) : Qt.rect(0, 0, 0, 0);
            }
            property int stack: 1
            // From the modes to the list that they have opened.
            readonly property var wires: {
                const open = name => Panels.parts.includes(name);
                return open("modes") ? Panels.lists.filter(name => open(name) && Panels.beside[name] === undefined).map(name => ["modes", name]) : [];
            }

            readonly property var sizes: {
                const right = Theme.drawerWidth(screen);
                const modes = 138 + Math.ceil(Panels.modes.filter(name => !["wifi", "bluetooth"].includes(name)).length / 5) * 68;
                return Object.assign({}, Panels.sizes, {
                    modes: Qt.size(right, modes),
                    // Takes the rest of the height.
                    news: Qt.size(right, Math.max(200, lower - upper - modes - gap)),
                    wifi: Qt.size(right, Math.min(620, lower - upper)),
                    bluetooth: Qt.size(right, Math.min(620, lower - upper)),
                    models: Qt.size(right, Math.min(880, lower - upper)),
                    wallpapers: Qt.size(right, Math.min(760, lower - upper)),
                    effects: Qt.size(right, Math.min(412, lower - upper))
                });
            }
            readonly property var homes: {
                const result = {};
                const near = Panels.beside.modes;
                const right = end - sizes.modes.width;
                result.news = Qt.point(right, upper);
                result.modes = Qt.point(right, Math.max(upper, lower - sizes.modes.height));
                if (near !== undefined)
                    result.modes = Qt.point(besideX, besideY(near, sizes.modes.height));
                // The island with the sound and the brightness stands between.
                const aside = 160;
                for (const name of Panels.lists)
                    result[name] = Qt.point(near !== undefined ? besideX + sizes.modes.width + gap : Math.max(24, right - aside - sizes[name].width - gap), Math.max(upper, Math.min(result.modes.y, lower - sizes[name].height)));
                const x = Panels.central || start + 929 > end ? Math.max(14, (width - 929) / 2) : start;
                result.topics = Qt.point(x, upper);
                for (const theme of Panels.themes) {
                    // Puts them one under another, and tells where the next one goes.
                    const stack = (names, x, y) => {
                        for (const name of names.filter(Panels.exists)) {
                            result[name] = Qt.point(x, y);
                            y += sizes[name].height + gap;
                        }
                        return y;
                    };
                    const top = upper + sizes.topics.height + gap;
                    stack(theme.wide, x, Math.max(stack(theme.left, x, top), stack(theme.right, x + 554, top)));
                }
                // Where they were dragged to come first, and the others make room for them.
                for (const theme of Panels.themes) {
                    const names = [...theme.left, ...theme.right, ...theme.wide].filter(name => Panels.exists(name) && sizes[name]);
                    const moved = names.filter(name => Panels.spot(screen.name, name) !== undefined);
                    const taken = [Qt.rect(result.topics.x, result.topics.y, sizes.topics.width, sizes.topics.height)];
                    for (const name of [...moved, ...names.filter(name => !moved.includes(name))]) {
                        const at = clear(Panels.spot(screen.name, name) ?? result[name], sizes[name], taken);
                        result[name] = at;
                        taken.push(Qt.rect(at.x, at.y, sizes[name].width, sizes[name].height));
                    }
                }
                return result;
            }
            // The blocks of the dashboard go anywhere inside of the frame, beside the bar. Its
            // edges are on the grid that they snap to.
            readonly property rect room: {
                const grid = 16;
                const left = Math.ceil(((Daemon.tablet ? Daemon.frameThickness : Theme.barWidth) + 12) / grid) * grid;
                const top = Math.ceil((root.topInset + 12) / grid) * grid;
                const right = Math.floor((width - Daemon.frameThickness - 12) / grid) * grid;
                const bottom = Math.floor(lower / grid) * grid;
                return Qt.rect(left, top, right - left, bottom - top);
            }
            // The blocks of the theme that is shown are tied by wires: each one to the nearest of
            // those that are tied already, so that no wire goes over another block.
            readonly property var tied: {
                const theme = Panels.themes.find(other => other.name === Panels.theme) ?? Panels.themes[0];
                const box = name => Qt.rect(homes[name]?.x ?? 0, homes[name]?.y ?? 0, sizes[name]?.width ?? 0, sizes[name]?.height ?? 0);
                const apart = (a, b) => Math.hypot(Math.max(0, a.x - b.right, b.x - a.right), Math.max(0, a.y - b.bottom, b.y - a.bottom)) + 0.01 * Math.hypot(a.x + a.width / 2 - b.x - b.width / 2, a.y + a.height / 2 - b.y - b.height / 2);
                const blocks = [...theme.left, ...theme.right, ...theme.wide].filter(Panels.exists);
                const hung = blocks.slice(0, 1), pairs = [];
                let rest = blocks.slice(1);
                while (rest.length > 0) {
                    let best = null;
                    for (const from of hung) {
                        for (const to of rest) {
                            const far = apart(box(from), box(to));
                            if (best === null || far < best[2])
                                best = [from, to, far];
                        }
                    }
                    pairs.push([best[0], best[1]]);
                    hung.push(best[1]);
                    rest = rest.filter(name => name !== best[1]);
                }
                return pairs;
            }
            // The point of the grid nearest to the wanted one where a block of this size stands
            // inside of the room and a cell away from the others. It is the wanted point itself,
            // or one beside an edge of another block.
            function clear(wanted: point, size: size, taken: var): point {
                const grid = 16;
                const most = Qt.point(Math.max(room.x, room.right - size.width), Math.max(room.y, room.bottom - size.height));
                const keep = (at, from, to) => Math.max(from, Math.min(to, at));
                const start = Qt.point(keep(Math.round(wanted.x / grid) * grid, room.x, most.x), keep(Math.round(wanted.y / grid) * grid, room.y, most.y));
                if (room.width < size.width || room.height < size.height)
                    return start;
                const free = (x, y) => taken.every(box => x + size.width + grid <= box.x || box.right + grid <= x || y + size.height + grid <= box.y || box.bottom + grid <= y);
                const xs = [start.x], ys = [start.y];
                for (const box of taken) {
                    xs.push(Math.floor((box.x - grid - size.width) / grid) * grid, Math.ceil((box.right + grid) / grid) * grid);
                    ys.push(Math.floor((box.y - grid - size.height) / grid) * grid, Math.ceil((box.bottom + grid) / grid) * grid);
                }
                let best = null, near = 0;
                for (const x of xs) {
                    for (const y of ys) {
                        const far = Math.hypot(x - wanted.x, y - wanted.y);
                        if (x >= room.x && x <= most.x && y >= room.y && y <= most.y && (best === null || far < near) && free(x, y)) {
                            best = Qt.point(x, y);
                            near = far;
                        }
                    }
                }
                return best ?? start;
            }

            // Where the block would stand if it was dropped here.
            function landing(name: string, at: point): point {
                const theme = Panels.themes.find(other => [...other.left, ...other.right, ...other.wide].includes(name));
                const others = theme ? [...theme.left, ...theme.right, ...theme.wide].filter(other => other !== name && Panels.exists(other) && homes[other]) : [];
                const taken = [...others, "topics"].map(other => Qt.rect(homes[other].x, homes[other].y, sizes[other].width, sizes[other].height));
                return clear(at, sizes[name], taken);
            }

            // From one theme to the next: far enough to be out of the screen.
            readonly property real page: width + 60
            readonly property real besideX: Theme.barWidth + 40

            // In the middle of the button, if there is room.
            function besideY(middle: real, tall: real): real {
                return Math.round(Math.max(upper, Math.min(middle - tall / 2, lower - tall)));
            }

            screen: root.screen
            anchors {
                left: root.loaded
                top: true
                right: true
                bottom: root.loaded
            }
            implicitWidth: 1
            implicitHeight: 1
            exclusionMode: ExclusionMode.Ignore
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-popups"
            WlrLayershell.keyboardFocus: root.here ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

            // Everything around the popups belongs to the windows.
            mask: Region {
                width: window.board || window.drawer || window.dragging || reel.going || leaf.going || shove.going ? window.width : 0
                height: window.height
                regions: [...popups.regions, between, hole]
            }

            // The island of the levels stays in its own window, over the drawer or not.
            Region {
                id: hole

                intersection: Intersection.Subtract
                x: window.drawer && window.island !== null ? window.island.x - 4 : 0
                y: window.drawer && window.island !== null ? window.island.y : 0
                width: window.drawer && window.island !== null ? window.island.width + 8 : 0
                height: window.drawer && window.island !== null ? window.island.height : 0
            }

            Region {
                id: between

                x: window.floor.x
                y: window.floor.y
                width: window.floor.width
                height: window.floor.height
            }

            // The dashboard may come under a pointer that stands still, when the fingers open it on
            // the touchpad. It takes the pointer once the compositor has its new shape.
            onBoardChanged: {
                if (board)
                    stir.restart();
            }
            onDrawerChanged: {
                if (drawer)
                    stir.restart();
            }

            Timer {
                id: stir

                interval: 80
                onTriggered: Compositor.stirPointer()
            }

            // A click outside closes what was not dragged to a place.
            HyprlandFocusGrab {
                active: root.here && !Panels.hovering && Panels.parts.length > 0 && !window.board && !window.drawer
                windows: root.here ? [window, root.shell, root.levels.window] : []
                onCleared: Panels.close()
            }

            Timer {
                interval: 500
                running: root.here && Panels.hovering && !Panels.edgeHovered && !window.hovered && !window.dragging && !leaf.busy && !shove.going
                onTriggered: Panels.close()
            }

            Item {
                anchors.fill: parent
                focus: true
                Keys.onEscapePressed: Panels.close()
                Keys.onLeftPressed: step(-1)
                Keys.onRightPressed: step(1)
                Keys.onTabPressed: step(1)
                Keys.onBacktabPressed: step(-1)

                HoverHandler {
                    id: sight
                }

                // A click beside the blocks of the dashboard closes it, and the hand that goes to
                // the side with the button held turns its themes. The content goes with the hand
                // one to one: a pixel of the cursor moves a pixel of the page.
                MouseArea {
                    property real from: 0
                    property real past: 0
                    property real speed: 0
                    property real stamp: 0
                    property bool swiping: false

                    // What the hand must move the leaf by, so that the blocks keep up with it.
                    readonly property real gain: leaf.pitch / window.page

                    anchors.fill: parent
                    enabled: window.board || window.drawer
                    onPressed: mouse => {
                        from = mouse.x;
                        past = mouse.x;
                        stamp = Date.now();
                        speed = 0;
                        swiping = false;
                    }
                    onPositionChanged: mouse => {
                        const now = Date.now();
                        if (now > stamp)
                            speed = (mouse.x - past) / (now - stamp) * 1000;
                        past = mouse.x;
                        stamp = now;
                        if (!swiping && window.board && Math.abs(mouse.x - from) > 12) {
                            swiping = true;
                            leaf.take();
                        }
                        if (swiping)
                            leaf.move((mouse.x - from) * gain);
                    }
                    onReleased: {
                        if (swiping)
                            leaf.release(speed * gain);
                        else
                            Panels.close();
                        swiping = false;
                    }
                    onCanceled: {
                        if (swiping)
                            leaf.release(0);
                        swiping = false;
                    }
                }

                // The popup under the pointer tells what two fingers do: they turn the themes, push
                // the drawer back, or send home what a button of the bar has called. The empty
                // ground of the board belongs to the themes as well.
                readonly property string under: popups.under
                readonly property bool free: under !== ""

                readonly property bool called: free && Panels.beside[under] !== undefined

                // The fingers tug the open dashboard down with them, harder and harder, and it springs
                // back to its place when they are gone.
                Spring {
                    id: tugged

                    readonly property bool here: Panels.tugging && Panels.swipeScreen === root.screen.name

                    target: here ? Panels.tug * 64 : 0
                    held: here
                    stiffness: 520
                    damping: 21
                    precision: 0.05
                }

                // The fingers that take the dashboard away shrink each of its blocks where it stands.
                // Where they may let go, the blocks give way a little deeper, and when the fingers are
                // gone there, they go all the way.
                Spring {
                    id: gathering

                    readonly property bool here: Panels.taking && Panels.swipeScreen === root.screen.name
                    readonly property real reach: Math.max(0, (1 - Panels.pull) / (1 - Panels.gone))
                    readonly property bool flung: Panels.flung === "dashboard"

                    target: flung ? 1 : !here ? 0 : reach <= 1 ? 0.4 * reach : 0.6 + 0.6 * (reach - 1)
                    stiffness: 900
                    damping: 45
                    precision: 0.002

                    // A dashboard that opens again comes out whole, not from where it was gathered.
                    onFlungChanged: {
                        if (!flung)
                            jump(0);
                    }
                }

                // The themes of the dashboard are pages, and go with the fingers, over the blocks
                // and over the empty ground alike.
                Leaf {
                    id: leaf

                    current: Panels.themeAt
                    // The themes are wide, and the fingers turn them calmly.
                    pitch: 460
                    first: 0
                    last: Panels.themes.length - 1
                    free: root.here && Panels.partOpen("topics") && (!parent.free || !parent.called && Panels.groupOf(parent.under) === "dashboard")
                    upright: parent.under === "topics"
                    onChosen: index => Panels.choose(Panels.themes[index].name)
                    onCurrentChanged: {
                        if (!Panels.partOpen("topics"))
                            jump();
                    }
                }

                Binding {
                    target: Panels
                    property: "leaf"
                    value: leaf.value
                    when: root.here
                    restoreMode: Binding.RestoreNone
                }

                // What a button of the bar has called goes home to the left.
                Fingers {
                    id: shove

                    property Item taken: null

                    enabled: going || parent.called
                    onBeginning: {
                        taken = popups.find(parent.under);
                        taken.pushedBy = 0;
                        taken.pushing = true;
                    }
                    onMoved: taken.pushedBy = far < 0 ? far * 1.6 : 24 * (1 - Math.exp(-far / 60))
                    onDropped: {
                        const enough = taken.pushedBy + speed * 0.25 < -taken.width * 0.3;
                        taken.pushing = false;
                        taken.pushedBy = 0;
                        if (enough)
                            Panels.shut(taken.name);
                    }
                }

                Item {
                    x: window.floor.x
                    y: window.floor.y
                    width: window.floor.width
                    height: window.floor.height

                    HoverHandler {
                        id: ground
                    }
                }

                Reel {
                    id: reel

                    screen: root.screen
                    enabled: going || parent.free && Panels.drawerOpen && Panels.groupOf(parent.under) === "control" && Panels.beside[parent.under] === undefined
                }

                function step(way: int): void {
                    if (Panels.partOpen("topics"))
                        Panels.turn(way);
                }

                // The canvas, while something is dragged over it.
                ShaderEffect {
                    readonly property size size: Qt.size(width, height)
                    readonly property color back: Theme.surface
                    readonly property color ink: Theme.textDim

                    anchors.fill: parent
                    visible: opacity > 0
                    opacity: window.dragging ? 1 : window.board || window.drawer ? 0.9 : 0
                    fragmentShader: Qt.resolvedUrl("../shaders/grid.frag.qsb")

                    Behavior on opacity {
                        NumberAnimation {
                            duration: 280
                            easing.type: Easing.OutCubic
                        }
                    }
                }

                // Where what is held would land, away from the others.
                Rectangle {
                    readonly property Item target: popups.carried
                    readonly property point at: target !== null && target.movable ? window.landing(target.name, target.held) : Qt.point(0, 0)

                    x: at.x
                    y: at.y
                    width: target?.width ?? 0
                    height: target?.height ?? 0
                    visible: window.dragging && target !== null && target.movable
                    radius: Theme.corner
                    color: Qt.alpha(Theme.accent, 0.08)
                    border.width: 2
                    border.color: Theme.accent
                    opacity: 0.7
                }

                // The edges of what is held go on over the whole screen.
                Repeater {
                    model: window.dragging ? 4 : 0

                    Rectangle {
                        required property int index
                        readonly property Item target: popups.carried
                        readonly property bool upright: index < 2

                        x: upright ? (target?.x ?? 0) + (index === 1 ? target?.width ?? 0 : 0) : 0
                        y: upright ? 0 : (target?.y ?? 0) + (index === 3 ? target?.height ?? 0 : 0)
                        width: upright ? 1 : parent.width
                        height: upright ? parent.height : 1
                        color: Theme.accent
                        opacity: 0.5
                    }
                }

                // From the topics through the blocks of the theme.
                Repeater {
                    model: window.tied

                    Wire {
                        required property var modelData

                        z: 100000
                        spread: true
                        from: popups.find(modelData[0])
                        to: popups.find(modelData[1])
                        bright: to !== null && (to.hovered || to.dragging)
                        light: window.hand
                        // Only while the dashboard stands whole: a hand that takes it away cuts them.
                        cut: Panels.taking || gathering.value > 0
                    }
                }

                // The traces of the blocks of the dashboard on the grid.
                Repeater {
                    model: [...Panels.themed, "news", "modes"]

                    Trace {
                        required property string modelData

                        target: popups.find(modelData)
                    }
                }

                Repeater {
                    model: window.wires

                    Wire {
                        required property var modelData

                        z: 100000
                        spread: true
                        neat: true
                        from: popups.find(modelData[0])
                        to: popups.find(modelData[1])
                        light: window.hand
                        cut: backing.value > 0
                    }
                }

                // The hand that pushes the drawer back shrinks its blocks where they stand.
                Spring {
                    id: backing

                    readonly property bool here: Panels.pulled === "control" && Panels.pulledScreen === root.screen.name && Panels.drawerOpen

                    target: here ? 0.6 * Math.max(0, Math.min(1, 1 - Panels.pull)) : 0
                    stiffness: 900
                    damping: 45
                    precision: 0.002
                }

                // The island of the levels, as an end of the wires that tie the drawer to it.
                Item {
                    id: stake

                    readonly property bool seen: window.drawer && window.island !== null
                    readonly property bool started: seen
                    readonly property bool settled: seen && root.levels.still
                    readonly property real lit: 1
                    readonly property var pose: window.island

function socket(side: string, now: var): point {
                        const at = window.island ?? Qt.rect(0, 0, 0, 0);
                        return socketAt(side, now, side === "left" || side === "right" ? at.height / 2 : at.width / 2);
                    }

                    function socketAt(side: string, now: var, along: real): point {
                        const at = window.island ?? Qt.rect(0, 0, 0, 0);
                        return side === "left" ? Qt.point(at.x, at.y + along) : side === "right" ? Qt.point(at.x + at.width, at.y + along) : side === "top" ? Qt.point(at.x + along, at.y) : Qt.point(at.x + along, at.y + at.height);
                    }

                    x: window.island?.x ?? 0
                    y: window.island?.y ?? 0
                    width: window.island?.width ?? 0
                    height: window.island?.height ?? 0
                }

                // From the island to the news, and on to the modes.
                Repeater {
                    model: [["", "news"], ["news", "modes"]]

                    Wire {
                        required property var modelData

                        z: 100000
                        spread: true
                        neat: true
                        // Made before the popups: it looks again whenever one of them is added.
                        from: modelData[0] === "" ? stake : popups.regions.length > 0 ? popups.find(modelData[0]) : null
                        to: popups.regions.length > 0 ? popups.find(modelData[1]) : null
                        bright: to !== null && to.hovered
                        light: window.hand
                        cut: backing.value > 0 || Panels.beside.news !== undefined || Panels.beside.modes !== undefined
                    }
                }

                // From the buttons of the bar to what they have called.
                Repeater {
                    model: ["wifi", "bluetooth", "modes", "clock"]

                    Wire {
                        id: leash

                        required property string modelData
                        readonly property var near: Panels.beside[modelData]
                        readonly property bool live: to?.seen ?? false
                        // Holds until the popup is gone.
                        property bool tied: false
                        property real middle: 0

                        function tie(): void {
                            if (near !== undefined) {
                                middle = near;
                                tied = true;
                            } else if (!live || Panels.partOpen(modelData)) {
                                tied = false;
                            }
                        }

                        z: 100000
                        leash: true
                        from: Item {
                            readonly property bool seen: leash.tied
                            readonly property real lit: 1

                            x: root.shell.leftInset
                            y: leash.middle
                        }
                        to: popups.find(modelData)
                        onNearChanged: tie()
                        onLiveChanged: tie()
                        Component.onCompleted: tie()
                    }
                }

                Repeater {
                    id: popups

                    property var regions: []
                    property bool held: false
                    property Item carried: null
                    property bool touched: false
                    property string under: ""

                    function find(name: string): Item {
                        return count > 0 ? itemAt(Panels.names.indexOf(name)) : null;
                    }

                    function survey(): void {
                        const all = [];
                        let drag = null, hover = "";
                        for (let i = 0; i < count; i++) {
                            const item = itemAt(i);
                            if (item === null)
                                continue;
                            all.push(item.region);
                            drag = item.taken ? item : drag;
                            hover = item.hovered && (hover === "" || item.z > find(hover).z) ? item.name : hover;
                        }
                        if (regions.length !== all.length)
                            regions = all;
                        carried = drag;
                        held = drag !== null;
                        touched = hover !== "";
                        under = hover;
                    }

                    model: Panels.names
                    onItemAdded: survey()

                    Popup {
                        id: popup

                        required property string modelData
                        readonly property int order: Panels.groups[Panels.groupOf(modelData)].indexOf(modelData)

                        // The middle of the button that called it.
                        readonly property var near: Panels.beside[modelData]
                        readonly property real tall: {
                            const usual = window.sizes[modelData].height;
                            const most = near === undefined ? window.lower - home.y : Panels.lists.includes(modelData) ? usual : window.lower - window.upper;
                            return wanted > 0 ? Math.round(Math.min(wanted + 2, most) / 2) * 2 : usual;
                        }

                        name: modelData
                        edge: {
                            if (near !== undefined)
                                return "left";
                            if (modelData === "topics")
                                return "top";
                            for (const theme of Panels.themes) {
                                if (theme.left.includes(modelData))
                                    return "left";
                                if (theme.wide.includes(modelData))
                                    return "bottom";
                            }
                            return "right";
                        }
                        home: near !== undefined ? Qt.point(window.besideX, window.besideY(near, height)) : window.homes[modelData] ?? Qt.point(0, 0)
                        size: Qt.size(window.sizes[modelData].width, tall)
                        bounds: window.room
                        movable: Panels.themed.includes(modelData) && near === undefined
                        closable: Panels.groupOf(modelData) !== "dashboard" && !["news", "modes"].includes(modelData) || near !== undefined
                        // The themes come from behind the top edge, and the blocks jump out of
                        // their common middle.
                        source: modelData === "topics" || near !== undefined ? undefined : Panels.groupOf(modelData) === "dashboard" ? window.hub : ["news", "modes"].includes(modelData) ? window.dock : undefined
                        hand: window.hand
                        area: Qt.size(window.width, window.height)
                        // What does not fit on a low screen is left out.
                        readonly property bool fits: near !== undefined || home.y + size.height <= window.lower + 2

                        // The page it is on, if it is at its place there.
                        readonly property int sheet: Panels.themes.findIndex(theme => [...theme.left, ...theme.right, ...theme.wide].includes(modelData))
                        readonly property bool bound: sheet >= 0 && near === undefined && root.here && Panels.partOpen("topics")

                        aside: bound ? (sheet - leaf.value) * window.page : 0
                        away: bound ? Math.abs(sheet - leaf.value) : -1
                        turned: () => sheet >= 0 && near === undefined && Panels.partOpen("topics") && Math.abs(sheet - leaf.value) > 0.02
                        open: window.ready && root.here && fits && (bound ? Math.abs(sheet - leaf.value) < 0.98 && Panels.exists(modelData) : Panels.parts.includes(modelData))
                        delay: near !== undefined ? 0 : Math.max(0, order) * (Panels.groupOf(modelData) === "dashboard" ? 18 : 45)
                        // While a hand pulls the dashboard out, only its themes stretch with the
                        // finger, and the blocks wait out of sight until the hand is gone.
                        readonly property bool inHand: window.ready && root.pulling && Panels.groups[Panels.pulled].includes(modelData) && Panels.exists(modelData)
                        readonly property bool slab: Panels.groupOf(modelData) === "dashboard" && near === undefined && modelData !== "topics"

                        // The drawer waits as well, while only the island follows the hand.
                        pulled: inHand && modelData === "topics" ? Panels.pull : -1
                        primed: (pulled >= 0 || slab && Panels.taking) && Panels.armed
                        knock: Panels.swipeTakes ? 1 : 1.025
                        retreats: modelData === "topics"
                        gather: slab ? gathering.value : ["news", "modes"].includes(modelData) && near === undefined ? backing.value : 0
                        sag: slab || modelData === "topics" ? tugged.value : 0
                        onPlaced: at => Panels.place(root.screen.name, modelData, window.landing(modelData, at))
                        onTakenChanged: {
                            popups.survey();
                            z = window.stack++;
                        }
                        onHoveredChanged: popups.survey()
                        onOpenChanged: z = window.stack++
                    }
                }
            }
        }
    }
}
