pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Networking

// What is open. A panel takes the screen for itself: the launcher, the overview, the power
// and pen menus. Popups are small, and there may be many of them at once.
Singleton {
    id: root

    property string open: ""
    property string screen: ""
    // Tab of the launcher.
    property string tab: "all"
    // Page of the settings.
    property string page: "appearance"

    // Names of the open popups, and where the ones that were dragged away hang.
    property list<string> parts: []
    property var places: ({})
    // Popups that were called from the bar hang beside it, at the height of their buttons.
    property var beside: ({})
    readonly property bool besideOpen: loose.some(part => beside[part] !== undefined)
    property string partsScreen: ""
    // The group for the top edge is in the middle, the popups of the bar are beside it.
    property bool central: false
    readonly property var loose: parts.filter(part => !places[part])
    // Something of the group for the right edge is at its place.
    readonly property bool drawerOpen: loose.some(part => ["news", "modes"].includes(part) && beside[part] === undefined)

    // Something was opened by the pointer, and goes away after it.
    property bool hovering: false
    // The pointer is on an edge that opens something.
    property bool edgeHovered: false
    readonly property alias justClosed: closing.running

    // What is being pulled out by a finger, from 0 to 1.
    property string pulled: ""
    property string pulledScreen: ""
    property real pull: 0
    // How much further than its place the right edge stretches.
    readonly property real stretch: 0.14

    // Something was dropped there, and the others feel it.
    signal bumped(name: string, at: point, power: real)

    // The dashboard shows one theme at a time: two columns of popups, and wide ones under them.
    readonly property var themes: [
        {
            name: "today",
            icon: "calendar_month",
            left: ["clock", "passed"],
            right: ["calendar", "host"],
            wide: ["battery"]
        },
        {
            name: "media",
            icon: "music_note",
            left: ["player"],
            right: ["sound", "mixer"],
            wide: ["devices"]
        },
        {
            name: "system",
            icon: "memory",
            left: ["processor", "network"],
            right: ["memory", "graphics", "storage"],
            wide: ["processes"]
        },
        {
            name: "models",
            icon: "neurology",
            left: ["model", "shelf"],
            right: ["engine", "events"],
            wide: []
        }
    ].filter(theme => theme.name !== "models" || Tools.llama)
    property string theme: "today"
    readonly property int themeAt: Math.max(0, themes.findIndex(other => other.name === theme))
    // The same on its way from one to another.
    property real leaf: themeAt
    readonly property var themed: themes.reduce((all, theme) => [...all, ...theme.left, ...theme.right, ...theme.wide], [])

    readonly property var groups: {
        const shown = themes.find(other => other.name === theme) ?? themes[0];
        return {
            control: ["news", "modes"],
            dashboard: ["topics", ...shown.left, ...shown.right, ...shown.wide]
        };
    }
    // Of the blocks of the dashboard.
    readonly property var sizes: {
        const computing = 196 + Math.max(1, Monitor.coreRows) * 42;
        const shelf = 54 + Math.max(2, Math.min(5, Llama.models.length)) * 58;
        return {
            sound: Qt.size(375, 148),
            clock: Qt.size(530, 222),
            calendar: Qt.size(375, 322),
            player: Qt.size(530, 342),
            topics: Qt.size(929, 52),
            passed: Qt.size(530, 210),
            host: Qt.size(375, 110),
            battery: Qt.size(929, 130),
            mixer: Qt.size(375, 170),
            devices: Qt.size(929, 92 + Math.max(1, SystemStatus.sinks.length, SystemStatus.sources.length) * 38),
            processor: Qt.size(530, computing),
            memory: Qt.size(375, computing),
            network: Qt.size(530, 200),
            graphics: Qt.size(375, 128),
            storage: Qt.size(375, Math.max(Monitor.gpu !== null ? 0 : 200, 20 + Math.min(3, Monitor.disks.length) * 96)),
            processes: Qt.size(929, 238),
            model: Qt.size(530, 310),
            engine: Qt.size(375, 310),
            shelf: Qt.size(530, shelf),
            events: Qt.size(375, shelf)
        };
    }
    // These share a place.
    readonly property var lists: ["wifi", "bluetooth", "models", "wallpapers", "effects"]
    readonly property var names: ["news", "modes", "topics", ...themed, ...lists]

    // The modes that this computer has.
    readonly property var modes: {
        const has = {
            wifi: Networking.devices.values.some(device => device.type === DeviceType.Wifi),
            bluetooth: SystemStatus.hasBluetooth,
            night: Tools.nightLight,
            power: Tools.powerProfiles,
            models: Tools.llama,
            recording: Tools.recorder
        };
        return ["wifi", "bluetooth", "silent", "night", "awake", "rotation", "tablet", "keyboard", "power", "models", "screenshot", "recording", "phosphor", "effects"].filter(name => has[name] ?? true);
    }

    onOpenChanged: {
        if (open === "")
            closing.restart();
        Daemon.send({
            cmd: "shown",
            shown: open !== ""
        });
    }

    Timer {
        id: closing

        interval: 500
    }

    function focusedScreen(): string {
        return Hyprland.focusedMonitor?.name ?? Quickshell.screens[0].name;
    }

    function exists(part: string): bool {
        if (part === "sound")
            return SystemStatus.sink !== null;
        if (part === "wallpapers")
            return Daemon.config.wallpaper.enabled;
        if (part === "battery")
            return SystemStatus.hasBattery;
        if (part === "graphics")
            return Monitor.gpu !== null;
        return Tools.llama || !["model", "engine", "shelf", "events", "models"].includes(part);
    }

    function groupOf(part: string): string {
        return part === "topics" || themed.includes(part) ? "dashboard" : "control";
    }

    // Changes the theme. What was dragged to a place stays.
    function choose(name: string): void {
        if (name === theme)
            return;
        const old = groups.dashboard;
        theme = name;
        parts = parts.filter(part => part === "topics" || places[part] || !old.includes(part));
        add(groups.dashboard, partsScreen);
    }

    function turn(step: int): void {
        const next = themes[themes.findIndex(other => other.name === theme) + step];
        if (next)
            choose(next.name);
    }

    function partOpen(part: string): bool {
        return parts.includes(part);
    }

    // Opens popups beside the ones that are there.
    function add(wanted: var, name: string): void {
        open = "";
        if (partsScreen !== name) {
            parts = [];
            places = {};
            partsScreen = name;
        }
        const list = wanted.some(part => lists.includes(part));
        const rest = parts.filter(part => !list || !lists.includes(part));
        parts = [...rest, ...wanted.filter(part => exists(part) && !rest.includes(part))];
        forget();
    }

    // Only what is open belongs to a button.
    function forget(): void {
        const called = {};
        for (const part in beside) {
            if (parts.includes(part))
                called[part] = beside[part];
        }
        beside = called;
    }

    // Opens or closes one popup.
    function part(name: string): void {
        if (parts.includes(name) && !hovering) {
            shut(name);
            return;
        }
        if (!loose.some(other => groupOf(other) === "dashboard"))
            central = false;
        hovering = false;
        add([name], focusedScreen());
    }

    // Opens or closes a popup beside the button of the bar. There is one at a time.
    function call(name: string, middle: real): void {
        if (parts.includes(name) && !hovering && (places[name] || beside[name] !== undefined)) {
            shut(name);
            return;
        }
        const beyond = beside.modes !== undefined ? lists : [];
        parts = parts.filter(part => part === name || places[part] || beside[part] === undefined && !beyond.includes(part));
        beside = Object.assign({}, beside, {
            [name]: middle
        });
        hovering = false;
        add([name], focusedScreen());
    }

    function shut(name: string): void {
        // The list that was opened from the modes goes with them.
        const led = name === "modes" && beside.modes !== undefined ? lists : [];
        parts = parts.filter(part => part !== name && (places[part] || !led.includes(part)));
        const called = Object.assign({}, beside);
        delete called[name];
        beside = called;
        const left = Object.assign({}, places);
        delete left[name];
        places = left;
    }

    // A popup that was dragged to a place stays there until it is closed.
    function pin(name: string, place: point): void {
        places = Object.assign({}, places, {
            [name]: place
        });
    }

    // Everything returns to its place.
    function tidy(): void {
        // Only one fits beside the bar.
        const last = Object.keys(beside).pop();
        if (last !== undefined)
            beside = {
                [last]: beside[last]
            };
        places = {};
        hovering = false;
    }

    function showGroup(group: string, name: string): void {
        central = true;
        // Groups need the same room.
        parts = parts.filter(part => places[part]);
        forget();
        add(groups[group], name);
    }

    function drag(panel: string, name: string, amount: real): void {
        pulledScreen = name;
        // The right edge stretches a little further.
        pull = amount > 1 && panel === "control" ? 1 + stretch * (1 - Math.exp((1 - amount) * 4)) : Math.max(0, Math.min(1, amount));
        pulled = panel;
    }

    // The swipe of two fingers that goes on now.
    property var hand: null

    // Lets the drawer go. The speed is to the left, and back if it was open before.
    function letGo(back: bool, speed: real): void {
        if (pulled !== "control")
            return;
        const enough = back ? pull > 0.75 && speed > -500 || speed > 500 : pull > 0.3 && speed > -300 || pull > 0.05 && speed > 500;
        if (back && !enough)
            close();
        drop(enough && !back);
    }

    // Lets the panel go: it opens, or slides back.
    function drop(enough: bool): void {
        const panel = pulled;
        if (panel === "")
            return;
        if (enough) {
            hovering = false;
            if (groups[panel]) {
                showGroup(panel, pulledScreen);
            } else {
                tab = "all";
                screen = pulledScreen;
                open = panel;
            }
        }
        pulled = "";
    }

    // Lets the panel go where it was before.
    function release(): void {
        pulled = "";
    }

    // The finger that pulled the apps has stopped: the workspaces come instead.
    function recents(name: string): void {
        hovering = false;
        screen = name;
        parts = parts.filter(part => places[part]);
        open = "overview";
        pulled = "";
        pull = 0;
    }

    // One step back: what is open, then the keyboard, then the program itself.
    function back(): void {
        if (open !== "" || loose.length > 0)
            close();
        else if (Daemon.keyboardVisible)
            Daemon.send({
                cmd: "keyboard",
                keyboard: "hide"
            });
        else
            Compositor.back();
    }

    // A tablet has all of the groups in the shade.
    function known(panel: string): string {
        return Daemon.tablet && groups[panel] ? "shade" : panel;
    }

    function show(wanted: string): void {
        const panel = known(wanted);
        hovering = false;
        if (groups[panel]) {
            showGroup(panel, focusedScreen());
            return;
        }
        if (names.includes(panel)) {
            add([panel], focusedScreen());
            return;
        }
        // The clipboard and emoji are tabs of the launcher.
        const inside = ["clipboard", "emoji"].includes(panel);
        tab = inside ? panel : "all";
        screen = focusedScreen();
        parts = parts.filter(part => places[part]);
        open = inside ? "launcher" : panel;
    }

    function settings(name: string): void {
        page = name;
        show("settings");
    }

    function hover(panel: string, name: string): void {
        if (open !== "" || pulled !== "" || loose.length > 0)
            return;
        hovering = true;
        if (groups[panel]) {
            showGroup(panel, name);
            return;
        }
        tab = "all";
        screen = name;
        open = panel;
    }

    // Keeps what was opened by the pointer until it is closed.
    function hold(): void {
        hovering = false;
    }

    // Popups that were dragged to a place stay.
    function close(): void {
        if (loose.length > 0)
            closing.restart();
        open = "";
        parts = parts.filter(part => places[part]);
        forget();
        hovering = false;
    }

    function toggle(wanted: string): void {
        const panel = known(wanted);
        if (groups[panel]) {
            if (loose.some(part => groups[panel].includes(part)))
                close();
            else
                show(panel);
            return;
        }
        if (names.includes(panel)) {
            part(panel);
            return;
        }
        const inside = ["clipboard", "emoji"].includes(panel);
        const same = open === (inside ? "launcher" : panel) && (open !== "launcher" || tab === (inside ? panel : "all"));
        if (same)
            close();
        else
            show(panel);
    }

    Connections {
        target: Daemon

        // The shade and the popups belong to their own modes.
        function onTabletChanged(): void {
            root.pulled = "";
            if (root.open === "shade" || root.open === "launcher" || root.loose.length > 0)
                root.close();
        }

        function onPanelRequested(panel: string, action: string): void {
            if (action === "toggle")
                root.toggle(panel);
            else if (action === "show")
                root.show(panel);
            else
                root.close();
        }
    }
}
