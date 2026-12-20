import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import qs.effects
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
            readonly property bool hovered: popups.touched
            property int stack: 1
            // What belongs together.
            readonly property var wires: {
                const open = name => Panels.parts.includes(name);
                // A group is one piece until it is taken apart.
                const atHome = name => !Panels.lists.includes(name) && !Panels.places[name];
                const column = Panels.groups.control.filter(open);
                const links = [["clock", "calendar"], ["clock", "passed"], ["calendar", "host"], ["passed", "battery"], ["player", "sound"], ["sound", "mixer"], ["player", "devices"], ["processor", "memory"], ["processor", "network"], ["memory", "storage"], ["network", "processes"], ["model", "engine"], ["model", "shelf"], ["engine", "events"], ["model", "models"], ...Panels.lists.filter(name => name !== "models").map(name => ["modes", name])];
                return [...column.slice(1).map((name, i) => [column[i], name]), ...links.filter(link => link.every(open) && !link.some(name => Panels.lists.includes(name) && Panels.beside[name] !== undefined))].filter(link => !link.every(atHome));
            }

            readonly property var sizes: {
                const right = Theme.drawerWidth(screen);
                const modes = 138 + Math.ceil(Panels.modes.filter(name => !["wifi", "bluetooth"].includes(name)).length / 5) * 68;
                const computing = 236 + Math.max(1, Monitor.coreRows) * 26;
                const shelf = 54 + Math.max(2, Math.min(5, Llama.models.length)) * 58;
                return {
                    modes: Qt.size(right, modes),
                    // Takes the rest of the height.
                    news: Qt.size(right, Math.max(200, lower - upper - modes - gap)),
                    sound: Qt.size(375, 148),
                    clock: Qt.size(530, 222),
                    calendar: Qt.size(375, 322),
                    player: Qt.size(530, 342),
                    topics: Qt.size(929, 52),
                    passed: Qt.size(530, 196),
                    host: Qt.size(375, 96),
                    battery: Qt.size(929, 130),
                    mixer: Qt.size(375, 170),
                    devices: Qt.size(929, 92 + Math.max(1, SystemStatus.sinks.length, SystemStatus.sources.length) * 38),
                    processor: Qt.size(530, computing),
                    memory: Qt.size(375, computing),
                    network: Qt.size(530, 190),
                    graphics: Qt.size(375, 128),
                    storage: Qt.size(375, Math.max(Monitor.gpu !== null ? 0 : 190, 20 + Math.min(3, Monitor.disks.length) * 96)),
                    processes: Qt.size(929, 238),
                    model: Qt.size(530, 310),
                    engine: Qt.size(375, 310),
                    shelf: Qt.size(530, shelf),
                    events: Qt.size(375, shelf),
                    wifi: Qt.size(right, Math.min(620, lower - upper)),
                    bluetooth: Qt.size(right, Math.min(620, lower - upper)),
                    models: Qt.size(right, Math.min(880, lower - upper)),
                    wallpapers: Qt.size(right, Math.min(760, lower - upper)),
                    effects: Qt.size(right, Math.min(412, lower - upper))
                };
            }
            readonly property var homes: {
                const result = {};
                const near = Panels.places.modes ? undefined : Panels.beside.modes;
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
                return result;
            }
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
                width: window.dragging ? window.width : 0
                height: window.height
                regions: popups.regions
            }

            // A click outside closes what was not dragged to a place.
            HyprlandFocusGrab {
                active: root.here && !Panels.hovering && Panels.loose.length > 0
                windows: root.here ? [window, root.shell, root.levels.window] : []
                onCleared: Panels.close()
            }

            Timer {
                interval: 500
                running: root.here && Panels.hovering && !Panels.edgeHovered && !window.hovered && !window.dragging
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
                    opacity: window.dragging ? 1 : 0
                    fragmentShader: Qt.resolvedUrl("../shaders/grid.frag.qsb")

                    Behavior on opacity {
                        NumberAnimation {
                            duration: 120
                        }
                    }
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

                Repeater {
                    model: window.wires

                    Wire {
                        required property var modelData

                        z: 100000
                        from: popups.find(modelData[0])
                        to: popups.find(modelData[1])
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

                    function find(name: string): Item {
                        return count > 0 ? itemAt(Panels.names.indexOf(name)) : null;
                    }

                    function survey(): void {
                        const all = [];
                        let drag = null, hover = false;
                        for (let i = 0; i < count; i++) {
                            const item = itemAt(i);
                            if (item === null)
                                continue;
                            all.push(item.region);
                            drag = item.dragging ? item : drag;
                            hover = hover || item.hovered;
                        }
                        if (regions.length !== all.length)
                            regions = all;
                        carried = drag;
                        held = drag !== null;
                        touched = hover;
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
                        bounds: Qt.rect(window.start - 16, root.topInset + 10, window.end - window.start + 30, window.lower - root.topInset)
                        area: Qt.size(window.width, window.height)
                        // What does not fit on a low screen is left out.
                        readonly property bool fits: Panels.places[modelData] !== undefined || near !== undefined || home.y + size.height <= window.lower + 2

                        open: window.ready && root.here && Panels.parts.includes(modelData) && fits
                        delay: near !== undefined ? 0 : Math.max(0, order) * 45
                        pulled: window.ready && root.pulling && Panels.groups[Panels.pulled].includes(modelData) && Panels.exists(modelData) ? Panels.pull : -1
                        onDraggingChanged: {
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
