import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import qs.components
import qs.effects
import qs.gestures
import qs.services

// The desktop is taken apart: the camera goes back, and the windows rise over their workspace.
// The other workspaces stand at the sides. Windows can be dragged between them.
Item {
    id: root

    required property ShellScreen screen
    // Where it is on the screen.
    property point corner: Qt.point(0, 0)
    // From 0, when it looks exactly like the desktop, to 1. It goes a little over on its way.
    property real away: 1
    property bool open: true
    property Waves waves: null
    // The pointer anywhere on the screen, in its own place, or null.
    property var beyond: null
    // The pictures of the windows have come, so it can take the place of the desktop.
    readonly property bool ready: waited || (stationAt(active)?.ready ?? false)
    property bool waited: false

    readonly property var monitor: Hyprland.monitorFor(screen)
    // Special workspaces stand to the left of the first one, at 0, -1 and so on.
    readonly property var specials: {
        const found = Hyprland.workspaces.values.filter(w => w.name.startsWith("special:")).map(w => w.name.slice(8)).sort();
        return [...new Set([...(Daemon.config.overview?.special ?? []), ...found])];
    }
    readonly property int first: 1 - specials.length
    readonly property string special: Compositor.special(monitor)
    readonly property int active: specials.includes(special) ? -specials.indexOf(special) : monitor?.activeWorkspace?.id ?? 1
    // The last one is always empty, as a place for something new.
    readonly property int count: {
        const used = Hyprland.workspaces.values.filter(w => w.id > 0 && (w.toplevels.values.length > 0 || w.active)).map(w => w.id);
        return Math.max(Daemon.workspaces, ...used.map(id => id + 1));
    }
    property int current: 1
    // The usual workspace that the camera stands over, also while it looks at a special one.
    property int column: 1
    // The row it looks at: the usual ones are 0, the special ones are above and below them.
    readonly property int level: rowOf(current)
    readonly property int highest: -Math.ceil(specials.length / 2)
    readonly property int lowest: Math.floor(specials.length / 2)

    // The workspace under a dragged window.
    readonly property int nowhere: -1000
    property int hovered: nowhere
    property bool carrying: false
    property point hand
    // A dragged window is over the bin.
    property bool binned: false
    // A window that was taken under the bin has to leave it first.
    property bool binArmed: false
    // The window that was put down, until it appears in its new place.
    property var dropped: null
    readonly property alias swipe: swipe
    readonly property alias air: air

    // The camera. Everything is measured from the middle of the screen, in its own pixels.
    readonly property real wide: screen.width
    readonly property real high: screen.height
    readonly property real focal: Math.max(wide, high) * 0.9
    readonly property real part: Math.max(0, away)
    readonly property real share: high > wide ? 0.7 : 0.62
    readonly property real depth: focal * (1 / share - 1) * part
    readonly property point middle: Qt.point(wide / 2 - corner.x, high / 2 - corner.y - high * 0.025 * part)
    readonly property point turn: Qt.point(head.turn.x * part, head.turn.y * part)
    readonly property matrix4x4 view: lens.times(shift(0, 0, depth)).times(about(turn.x, turn.y))
    readonly property matrix4x4 lens: Qt.matrix4x4(1, 0, middle.x / focal, middle.x, 0, 1, middle.y / focal, middle.y, 0, 0, 0, 0, 0, 0, 1 / focal, 1)
    // Nothing moves.
    readonly property bool calm: open && Math.abs(away - 1) < 0.001 && !head.running && !slide.running
    // The wallpaper, one for all workspaces, and the part of it that is on the screen.
    readonly property alias picture: picture
    readonly property vector4d crop: cropOf(picture.implicitWidth, picture.implicitHeight)
    // The wallpaper as clear windows show it on the desktop, blurred.
    readonly property alias mist: mist
    readonly property vector4d mistCrop: cropOf(mist.implicitWidth, mist.implicitHeight)

    function cropOf(w: real, h: real): vector4d {
        if (w < 1 || h < 1)
            return Qt.vector4d(0, 0, 1, 1);
        const scale = Math.max(wide / w, high / h);
        const x = wide / (w * scale), y = high / (h * scale);
        return Qt.vector4d((1 - x) / 2, (1 - y) / 2, x, y);
    }
    // Where the camera looks, along the row and across the rows. At the desktop it is exactly the
    // chosen workspace.
    readonly property real placeX: column + (slide.value - column) * Math.min(1, part)
    readonly property real placeY: level + (rise.value - level) * Math.min(1, part)

    function shift(x: real, y: real, z: real): matrix4x4 {
        return Qt.matrix4x4(1, 0, 0, x, 0, 1, 0, y, 0, 0, 1, z, 0, 0, 0, 1);
    }

    // Degrees to the side, and up.
    function about(side: real, up: real): matrix4x4 {
        const a = side * Math.PI / 180, b = up * Math.PI / 180;
        const ca = Math.cos(a), sa = Math.sin(a), cb = Math.cos(b), sb = Math.sin(b);
        return Qt.matrix4x4(ca, 0, sa, 0, sb * sa, cb, -sb * ca, 0, -cb * sa, sb, cb * ca, 0, 0, 0, 0, 1);
    }

    // A workspace that is so many places away from the middle one, to the side and up or down.
    function stand(far: real, up: real): matrix4x4 {
        const a = Math.abs(far), near = Math.min(1, a), rest = a - near, side = far < 0 ? -1 : 1;
        const b = Math.abs(up), close = Math.min(1, b), beyond = b - close, way = up < 0 ? -1 : 1;
        const x = side * wide * (0.92 * near + 0.5 * rest), y = way * high * (1.12 * close + 0.6 * beyond);
        const z = focal * (0.3 * near + 0.36 * rest + 0.3 * close + 0.36 * beyond);
        return view.times(shift(x, y, z)).times(about(side * 52 * near, -way * 40 * close));
    }

    // The rows of the special workspaces: the first is above the usual ones, the second below,
    // and so on further out.
    function rowOf(id: int): int {
        if (id >= 1)
            return 0;
        const index = -id;
        return index % 2 === 0 ? -(index / 2 + 1) : (index + 1) / 2;
    }

    // What is in a row, over the usual workspace of the camera.
    function inRow(row: int): int {
        if (row === 0)
            return column;
        const index = row < 0 ? (-row - 1) * 2 : row * 2 - 1;
        return index < specials.length ? -index : column;
    }

    // Where a workspace is from the camera: the special ones stand over the usual one it is at.
    function offsetOf(id: int): point {
        return id >= 1 ? Qt.point(id - placeX, -placeY) : Qt.point(0, rowOf(id) - placeY);
    }

    // As it was before the overview opened.
    function settle(): void {
        column = monitor?.activeWorkspace?.id ?? column;
        current = active;
        slide.jump(column);
        rise.jump(level);
    }

    // Where a point of a workspace is seen.
    function seen(from: matrix4x4, x: real, y: real, z: real): point {
        const w = from.m41 * x + from.m42 * y + from.m43 * z + from.m44;
        return Qt.point((from.m11 * x + from.m12 * y + from.m13 * z + from.m14) / w, (from.m21 * x + from.m22 * y + from.m23 * z + from.m24) / w);
    }

    // The other way round: what is at this point of the screen, at the given height.
    function under(from: matrix4x4, at: point, z: real): point {
        const a = from.m11 - at.x * from.m41, b = from.m12 - at.x * from.m42, c = (from.m13 - at.x * from.m43) * z + from.m14 - at.x * from.m44;
        const d = from.m21 - at.y * from.m41, e = from.m22 - at.y * from.m42, f = (from.m23 - at.y * from.m43) * z + from.m24 - at.y * from.m44;
        const all = a * e - b * d;
        return Qt.point((b * f - c * e) / all, (c * d - a * f) / all);
    }

    // The name of a special workspace, or nothing.
    function specialAt(id: int): string {
        return id < 1 ? specials[-id] ?? "" : "";
    }

    function titleOf(id: int): string {
        return id < 1 ? specialAt(id) : String(id).padStart(2, "0");
    }

    // As Hyprland knows it.
    function nameOf(id: int): string {
        return id < 1 ? `special:${specialAt(id)}` : String(id);
    }

    function stationAt(id: int): Station {
        const all = id < 1 ? extras : stations;
        const index = id < 1 ? -id : id - 1;
        return index < all.count ? all.itemAt(index) : null;
    }

    // What is asked for after that is done at the end.
    function enter(id: int, then: var): void {
        current = id;
        Panels.close();
        go(id, then);
    }

    // Goes to a workspace once the overview has left the screen.
    function go(id: int, then: var): void {
        const shown = special;
        const wanted = specialAt(id);
        Compositor.afterPanel(() => {
            // An open special workspace would stay over the other one.
            if (shown !== wanted)
                Compositor.toggleSpecial(wanted || shown);
            if (!wanted)
                Compositor.focusWorkspace(id);
            then?.();
        });
    }

    // Along the row of the usual workspaces. From a special one it goes back down into the row.
    function step(way: int): void {
        current = Math.max(1, Math.min(count, column + way));
    }

    // Across the rows.
    function climb(way: int): void {
        current = inRow(Math.max(highest, Math.min(lowest, level + way)));
    }

    // The workspace under a point, or nowhere.
    function workspaceAt(at: point): int {
        for (let i = 0; i < marks.count; i++) {
            const mark = marks.itemAt(i);
            if (mark.contains(mark.mapFromItem(root, at.x, at.y)))
                return mark.workspace;
        }
        const order = [];
        for (let i = 0; i < stations.count; i++)
            order.push(stations.itemAt(i));
        for (let i = 0; i < extras.count; i++)
            order.push(extras.itemAt(i));
        order.sort((a, b) => a.far - b.far);
        return order.find(station => station.covers(at))?.workspace ?? nowhere;
    }

    // What a dragged window would be dropped on.
    function aim(at: point): void {
        const inside = Daemon.tablet && bin.contains(bin.mapFromItem(root, at.x, at.y));
        if (!inside)
            binArmed = true;
        binned = inside && binArmed;
        hovered = binned ? nowhere : workspaceAt(at);
    }

    Image {
        id: picture

        visible: false
        source: Daemon.config.wallpaper.enabled && Daemon.state.wallpaper ? `file://${Daemon.state.wallpaper.split("/").map(encodeURIComponent).join("/")}` : ""
        // The same as on the desktop, so that it is already in memory.
        sourceSize: Qt.size(root.wide * Screen.devicePixelRatio, root.high * Screen.devicePixelRatio)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        mipmap: true
    }

    // So small that drawn large it is soft.
    Image {
        id: mist

        visible: false
        source: picture.source
        sourceSize: Qt.size(root.wide / 14, root.high / 14)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        smooth: true
    }

    // Time to take new pictures of the windows.
    signal looked

    // Live pictures would draw the whole room anew for every frame of every window, even of
    // those that do not change. So they are taken now and then, while the camera stands.
    Timer {
        interval: SystemStatus.onBattery || Look.resting ? 1000 : 125
        repeat: true
        running: root.calm && !root.carrying
        onTriggered: root.looked()
    }

    focus: true
    Component.onCompleted: {
        cursor.running = true;
        settle();
        Hyprland.refreshToplevels();
        Hyprland.refreshMonitors();
    }
    onCurrentChanged: {
        if (current >= 1)
            column = current;
    }
    onOpenChanged: {
        if (open) {
            cursor.running = true;
            settle();
            Hyprland.refreshToplevels();
            return;
        }
        // Taken away by the fingers, it goes into the workspace that it looks at, as the camera
        // has gone there on its way back.
        if (Panels.flung === "overview" && current !== active)
            go(current, null);
    }
    // Hyprland answers a little later which special workspace is open.
    onActiveChanged: {
        if (open && part < 0.2)
            settle();
    }
    onFirstChanged: current = Math.max(first, current)
    // Back to where it was, if nothing was chosen.
    Keys.onEscapePressed: {
        current = active;
        Panels.close();
    }
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Left)
            step(-1);
        else if (event.key === Qt.Key_Right)
            step(1);
        else if (event.key === Qt.Key_Up)
            climb(-1);
        else if (event.key === Qt.Key_Down)
            climb(1);
        else if (event.key === Qt.Key_Tab)
            current = current < count ? current + 1 : first;
        else if (event.key === Qt.Key_Backtab)
            current = current > first ? current - 1 : count;
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
            enter(current);
        else if (event.key >= Qt.Key_1 && event.key <= Qt.Key_9)
            enter(event.key - Qt.Key_0);
        else
            return;
        event.accepted = true;
    }

    Spring {
        id: slide

        target: swipe.going && !swipe.upright ? swipe.at : root.column
        held: swipe.going && !swipe.upright
        stiffness: 130
        damping: 23
        precision: 0.0005
    }

    Spring {
        id: rise

        target: swipe.going && swipe.upright ? swipe.at : root.level
        held: swipe.going && swipe.upright
        stiffness: slide.stiffness
        damping: slide.damping
        precision: slide.precision
    }

    // The hand on the empty room or on a workspace at the side turns everything, along the row
    // or, up and down, across the rows.
    QtObject {
        id: swipe

        property bool going: false
        property bool upright: false
        property real from: 0
        property real at: 0

        function begin(): void {
            from = slide.value;
            at = from;
            upright = false;
            going = true;
        }

        function beginUp(): void {
            from = rise.value;
            at = from;
            upright = true;
            going = true;
        }

        function move(x: real): void {
            if (upright)
                at = Math.max(root.highest - 0.4, Math.min(root.lowest + 0.4, from - x / (root.high * 0.45)));
            else
                at = Math.max(0.6, Math.min(root.count + 0.4, from - x / (root.wide * 0.45)));
        }

        function end(): void {
            if (upright)
                root.current = root.inRow(Math.max(root.highest, Math.min(root.lowest, Math.round(at + rise.velocity * 0.12))));
            else
                root.current = Math.max(1, Math.min(root.count, Math.round(at + slide.velocity * 0.12)));
            going = false;
        }
    }

    // The scene turns a little to the pointer. Where the pointer leaves it, at the frame of the
    // screen or over another surface, the room stays turned as it was.
    HoverHandler {
        id: pointer

        property point at: Qt.point(root.width / 2, root.height / 2)

        onPointChanged: {
            if (hovered || root.carrying)
                at = point.position;
        }
    }

    // At the very edge of the screen the pointer is over the frame, outside of the room. The
    // room still looks there, as far as its own edge.
    onBeyondChanged: {
        if (beyond && !pointer.hovered && !carrying)
            pointer.at = Qt.point(Math.max(0, Math.min(width, beyond.x)), Math.max(0, Math.min(height, beyond.y)));
    }

    // Where the pointer is when it opens, before it has moved.
    Process {
        id: cursor

        command: ["hyprctl", "cursorpos", "-j"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const found = JSON.parse(text);
                    if (!pointer.hovered)
                        pointer.at = Qt.point(found.x - (root.monitor?.x ?? 0) - root.corner.x, found.y - (root.monitor?.y ?? 0) - root.corner.y);
                } catch (error) {
                    console.warn(`cursorpos: ${error.message}`);
                }
            }
        }
    }

    // The room follows the pointer at once. It runs while the pointer moves, and the pictures
    // of the windows wait for it.
    Timer {
        id: head

        readonly property point turn: Qt.point((pointer.at.x / Math.max(1, root.width) - 0.5) * -30, (pointer.at.y / Math.max(1, root.height) - 0.5) * 20)

        interval: 150
        onTurnChanged: restart()
    }

    WheelHandler {
        property real turned: 0

        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        blocking: false
        onWheel: event => {
            if (event.phase !== Qt.NoScrollPhase)
                return;
            turned += event.angleDelta.y + event.angleDelta.x;
            if (Math.abs(turned) < 120)
                return;
            root.step(turned > 0 ? -1 : 1);
            turned = 0;
        }
    }

    // Two fingers on a touchpad turn the room with them, also up and down.
    Turn {
        id: turnAside

        enabled: !turnUp.going && !root.carrying
    }

    Turn {
        id: turnUp

        orientation: Qt.Vertical
        enabled: !turnAside.going && !root.carrying
    }

    component Turn: Fingers {
        onBegan: upright ? swipe.beginUp() : swipe.begin()
        // The way of the fingers is short.
        onMoved: swipe.move(far * 2.6)
        onDropped: swipe.end()
    }

    // A window at the edge calls the next workspace.
    Timer {
        readonly property int way: !root.carrying ? 0 : root.hand.x < root.width * 0.1 ? -1 : root.hand.x > root.width * 0.9 ? 1 : 0

        interval: 480
        repeat: true
        running: way !== 0
        onTriggered: root.step(way)
    }

    Timer {
        interval: 220
        running: true
        onTriggered: root.waited = true
    }

    // The layout may still be changing when the overview opens.
    Timer {
        interval: 400
        running: root.open
        onTriggered: Hyprland.refreshToplevels()
    }

    // New windows have no geometry until they are asked for.
    Connections {
        target: Hyprland

        function onRawEvent(event: HyprlandEvent): void {
            if (["openwindow", "closewindow", "movewindowv2", "fullscreen", "changefloatingmode"].includes(event.name))
                Hyprland.refreshToplevels();
        }
    }

    ShaderEffect {
        readonly property size size: Qt.size(width, height)
        readonly property point middle: root.middle
        readonly property point turn: Qt.point(root.turn.x * Math.PI / 180, root.turn.y * Math.PI / 180)
        readonly property real focal: root.focal
        // The real windows behind must not be seen next to their pictures.
        readonly property real power: Math.min(1, root.part * 10)
        readonly property color back: Theme.surface
        readonly property color low: Theme.low
        readonly property color dim: Theme.textDim

        anchors.fill: parent
        fragmentShader: Qt.resolvedUrl("../shaders/space.frag.qsb")

        TapHandler {
            onTapped: {
                root.current = root.active;
                Panels.close();
            }
        }

        Swipe {
            scene: swipe
        }
    }

    Repeater {
        id: stations

        model: root.count

        Station {
            required property int index

            workspace: index + 1
            overview: root
        }
    }

    Repeater {
        id: extras

        model: root.specials.length

        Station {
            required property int index

            workspace: -index
            overview: root
        }
    }

    Item {
        id: air

        z: 200
    }

    // Fingers close windows here. It comes down when a window is taken.
    Item {
        id: bin

        // Over the window in the hand.
        z: 250
        x: Math.round((parent.width - width) / 2)
        y: 26
        width: 260
        height: 110
        visible: fall.value > 0.01

        Spring {
            id: fall

            target: Daemon.tablet && root.carrying ? 1 : 0
            stiffness: 260
            damping: 22
        }

        Rectangle {
            y: (fall.value - 1) * (bin.height + bin.y)
            width: parent.width
            height: parent.height
            radius: Theme.radius
            color: root.binned ? Theme.error : Theme.surface
            border.width: 2
            border.color: Theme.error
            opacity: Math.max(0, Math.min(1, fall.value))

            Icon {
                anchors.centerIn: parent
                text: "delete"
                zoom: root.binned ? 3 : 2
                color: root.binned ? Theme.surface : Theme.error
            }
        }
    }

    // All of them in a row. They take windows too.
    Row {
        id: row

        z: 150
        x: Math.round((parent.width - width) / 2)
        y: parent.height - (height + 26) * Math.min(1, root.part)
        opacity: Math.min(1, root.part * 1.5)
        spacing: 6

        Repeater {
            id: marks

            model: root.count + root.specials.length

            Item {
                id: mark

                required property int index
                readonly property int workspace: root.first + index
                readonly property int filled: root.stationAt(workspace)?.filled ?? 0
                // How near the camera is to it.
                readonly property real lit: root.stationAt(workspace)?.near ?? 0

                width: Math.max(58, number.implicitWidth + 24)
                height: 44

                Rectangle {
                    anchors.fill: parent
                    radius: Theme.radius
                    color: Theme.surface
                    border.width: root.hovered === mark.workspace ? 2 : 1
                    border.color: root.hovered === mark.workspace ? Theme.accent : area.containsMouse ? Theme.text : Theme.edge
                }

                Charge {
                    anchors.fill: parent
                    opacity: mark.lit
                    visible: mark.lit > 0.01
                }

                Words {
                    id: number

                    y: 4
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: root.titleOf(mark.workspace)
                    color: mark.workspace === root.active ? Theme.accent : mark.lit > 0.5 || area.containsMouse ? Theme.text : Theme.dull
                }

                // As many dots as there are windows.
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: 32
                    spacing: 3

                    Repeater {
                        model: Math.min(6, mark.filled)

                        Rectangle {
                            width: 4
                            height: 4
                            color: Theme.text
                        }
                    }
                }

                Press {
                    target: number
                    down: area.pressed
                }

                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        if (root.current === mark.workspace)
                            root.enter(mark.workspace);
                        else
                            root.current = mark.workspace;
                    }
                }
            }
        }
    }
}
