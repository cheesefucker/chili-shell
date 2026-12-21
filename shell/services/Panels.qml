pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Networking
import qs.effects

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

    // Names of the open popups.
    property list<string> parts: []
    // Popups that were called from the bar hang beside it, at the height of their buttons.
    property var beside: ({})
    readonly property bool besideOpen: parts.some(part => beside[part] !== undefined)
    property string partsScreen: ""
    // The group for the top edge is in the middle, the popups of the bar are beside it.
    property bool central: false
    // Something of the group for the right edge is at its place.
    readonly property bool drawerOpen: parts.some(part => ["news", "modes"].includes(part) && beside[part] === undefined)
    // Where the blocks of the dashboard were dragged to, on each screen. They stay there for good.
    readonly property var spots: saved.spots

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

    // Whether something is open: a panel takes the screen, and the popups live beside it.
    readonly property bool busy: open !== "" || parts.length > 0

    // Tells chili-d which panels are open, so that the touchpad gestures know
    // what a swipe should close first. It computes from the properties directly,
    // because their bindings are not yet fresh inside the change handlers.
    function report(): void {
        Daemon.send({
            cmd: "panels",
            launcher: ["launcher", "clipboard", "emoji"].includes(open),
            dashboard: parts.some(part => groupOf(part) === "dashboard")
        });
    }

    onOpenChanged: {
        if (open === "")
            closing.restart();
        else
            flung = "";
        Daemon.send({
            cmd: "shown",
            shown: open !== ""
        });
        report();
    }

    onPartsChanged: report()

    FileView {
        path: Quickshell.statePath("dashboard.json")
        blockLoading: true
        printErrors: false
        onAdapterUpdated: writeAdapter()

        JsonAdapter {
            id: saved

            property var spots: ({})
        }
    }

    Timer {
        id: closing

        interval: 500
    }

    // The end of a swipe may be lost, if its process fails. When nothing comes for a long while,
    // the fingers are taken to be gone, so that a panel is not left held halfway. The wait is
    // long, because fingers that rest on the touchpad tell nothing either.
    Timer {
        id: idle

        interval: 5000

        onTriggered: root.finish(0)
    }

    // The fingers over the touchpad move in steps, and the messages come unevenly, each in a
    // process of its own. The panel follows them on a stiff spring that is never late by more
    // than a frame or two, and goes evenly between the steps.
    Spring {
        id: glide

        property bool live: false

        stiffness: 1800
        damping: 85
        precision: 0.0005
        onValueChanged: {
            if (!live)
                return;
            if (root.swipeTugs)
                root.tug = 1 - Math.exp(-value / root.enough * 0.8);
            else if (root.swipeTakes)
                root.take(value);
            else
                root.touch(value);
        }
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

    // Changes the theme.
    function choose(name: string): void {
        if (name === theme)
            return;
        const old = groups.dashboard;
        theme = name;
        parts = parts.filter(part => part === "topics" || !old.includes(part));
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
        flung = "";
        open = "";
        if (partsScreen !== name) {
            parts = [];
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
        if (!parts.some(other => groupOf(other) === "dashboard"))
            central = false;
        hovering = false;
        add([name], focusedScreen());
    }

    // Opens or closes a popup beside the button of the bar. There is one at a time.
    function call(name: string, middle: real): void {
        if (parts.includes(name) && !hovering && beside[name] !== undefined) {
            shut(name);
            return;
        }
        const beyond = beside.modes !== undefined ? lists : [];
        parts = parts.filter(part => part === name || beside[part] === undefined && !beyond.includes(part));
        beside = Object.assign({}, beside, {
            [name]: middle
        });
        hovering = false;
        add([name], focusedScreen());
    }

    function shut(name: string): void {
        // The list that was opened from the modes goes with them.
        const led = name === "modes" && beside.modes !== undefined ? lists : [];
        parts = parts.filter(part => part !== name && !led.includes(part));
        const called = Object.assign({}, beside);
        delete called[name];
        beside = called;
    }

    // Where a block of the dashboard was dragged to on a screen, or undefined.
    function spot(screen: string, name: string): var {
        const at = spots[`${screen}/${name}`];
        return at ? Qt.point(at[0], at[1]) : undefined;
    }

    function place(screen: string, name: string, at: point): void {
        saved.spots = Object.assign({}, saved.spots, {
            [`${screen}/${name}`]: [at.x, at.y]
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
        saved.spots = {};
        hovering = false;
    }

    function showGroup(group: string, name: string): void {
        central = true;
        // Groups need the same room.
        parts = [];
        forget();
        add(groups[group], name);
    }

    function drag(panel: string, name: string, amount: real): void {
        pulledScreen = name;
        // The right edge stretches a little further.
        pull = amount > 1 && panel === "control" ? 1 + stretch * (1 - Math.exp((1 - amount) * 4)) : Math.max(0, Math.min(1, amount));
        // The groups come to the middle of the screen, so a group must be in the middle while
        // the finger pulls it, not only after it is let go. Otherwise it starts at the left and
        // flies to the middle at the end.
        if (groups[panel] !== undefined)
            central = true;
        pulled = panel;
    }

    // The swipe of two fingers that goes on now.
    property var hand: null

    // The swipe of three fingers over the touchpad: by the time it began, and the time of its
    // newest message. Messages of a swipe that is over, or older than the newest, are late.
    property real swipe: -1
    property real swipeAt: 0
    property bool swipeOver: true
    // The swipe began while something else was open: it only closes that, and pulls nothing out.
    property bool swipeCloses: false
    // The swipe goes the way of the panel that is open: it only tugs it, and it springs back.
    property bool swipeTugs: false
    // The swipe goes against the panel that is open: it takes it away with the fingers.
    property bool swipeTakes: false
    // The panel that was open when the swipe began, if the fingers tug it or take it away.
    property string swipeShown: ""
    // How far the open panel is tugged, from 0 toward 1, which it never reaches.
    property real tug: 0
    readonly property bool tugging: !swipeOver && swipeTugs
    readonly property bool taking: !swipeOver && swipeTakes
    // The fingers have let the dashboard or the launcher go, and its blocks shrink where they stand.
    property string flung: ""
    property string swipePanel: ""
    property string swipeScreen: ""
    // How far the fingers pull until the panel is at its place. Let go from there, and it opens.
    readonly property real enough: 0.6
    // Taken away as far as this, the panel goes when the fingers are gone.
    readonly property real gone: 0.25
    // Let go now, and the panel opens, or goes if the fingers are taking it away.
    readonly property bool armed: {
        if (swipeOver || swipeCloses || swipeTugs)
            return false;
        if (swipeTakes)
            return pulled === swipeShown && pull <= gone;
        return pulled === swipePanel && pull >= 1;
    }

    // The panel at its place is 1. Further on it only stretches a little, and harder and harder.
    function touch(amount: real): void {
        const whole = amount / enough;
        pulledScreen = swipeScreen;
        pull = whole <= 1 ? Math.max(0, whole) : 1 + 0.14 * (1 - Math.exp((1 - whole) * 1.6));
        if (groups[swipePanel] !== undefined)
            central = true;
        pulled = swipePanel;
    }

    // The open panel goes away with the fingers, as far as they took it out. Past the point where
    // it goes it only gives way a little more, and harder and harder, so that it stays in sight.
    function take(amount: real): void {
        const whole = amount / enough;
        pulledScreen = swipeScreen;
        pull = whole <= 1 ? 1 - (1 - gone) * Math.max(0, whole) : gone - 0.1 * (1 - Math.exp((1 - whole) * 1.6));
        pulled = swipeShown;
    }

    function begin(panel: string, swipe: real): void {
        if (!swipeOver)
            finish(0);
        root.swipe = swipe;
        swipeAt = 0;
        swipeOver = false;
        swipePanel = panel;
        swipeScreen = focusedScreen();
        tug = 0;
        // The overview goes back down with a swipe down, and up only it is tugged. A swipe that
        // would pull the launcher only closes it.
        swipeShown = parts.includes("topics") ? "dashboard" : open === "launcher" ? "launcher" : open === "overview" && panel !== "launcher" ? "overview" : "";
        swipeTugs = swipeShown === panel;
        swipeTakes = swipeShown !== "" && !swipeTugs;
        if (swipeShown !== "")
            swipeScreen = swipeShown === "dashboard" ? partsScreen : screen;
        swipeCloses = swipeShown === "" && (open !== "" || parts.some(part => groupOf(part) === "dashboard"));
        if (swipeCloses) {
            close();
            return;
        }
        glide.live = false;
        glide.target = 0;
        glide.jump(0);
        glide.live = true;
    }

    // The fingers are gone. The panel opens if they brought it to its place, or goes if they
    // took it far enough away; otherwise it returns. A cancelled swipe has a speed far below zero.
    function finish(speed: real): void {
        idle.stop();
        if (swipeOver)
            return;
        swipeOver = true;
        glide.live = false;
        glide.stop();
        tug = 0;
        if (swipeTakes) {
            if (pulled !== swipeShown)
                return;
            if (speed > -5000 && (pull <= gone || glide.target >= enough)) {
                flung = swipeShown;
                close();
            }
            release();
            return;
        }
        if (swipeCloses || swipeTugs || pulled !== swipePanel)
            return;
        drop(speed > -5000 && Math.max(pull, glide.target / enough) >= 1);
    }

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
        pull = 0;
    }

    // Lets the panel go where it was before.
    function release(): void {
        pulled = "";
        pull = 0;
    }

    // The finger that pulled the apps has stopped: the workspaces come instead.
    function recents(name: string): void {
        hovering = false;
        screen = name;
        parts = [];
        open = "overview";
        pulled = "";
        pull = 0;
    }

    // One step back: what is open, then the keyboard, then the program itself.
    function back(): void {
        if (open !== "" || parts.length > 0)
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
        parts = [];
        open = inside ? "launcher" : panel;
    }

    function settings(name: string): void {
        page = name;
        show("settings");
    }

    function hover(panel: string, name: string): void {
        if (open !== "" || pulled !== "" || parts.length > 0)
            return;
        // The dashboard and the launcher stay until a click beside their blocks.
        hovering = panel !== "dashboard" && panel !== "launcher";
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

    function close(): void {
        if (parts.length > 0)
            closing.restart();
        open = "";
        parts = [];
        forget();
        hovering = false;
    }

    function toggle(wanted: string): void {
        const panel = known(wanted);
        if (groups[panel]) {
            if (parts.some(part => groups[panel].includes(part)))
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
            if (root.open === "shade" || root.open === "launcher" || root.parts.length > 0)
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

        // Fingers over the touchpad pull a panel out with them. A swipe the way of the panel that
        // is open only tugs it, and a swipe against it takes it away. Anything else that is open
        // is closed by any swipe, and only the next swipe opens the panel it belongs to.
        function onPullRequested(panel: string, amount: real, swipe: real, at: real): void {
            // The clock of the touchpad may begin anew, and then a swipe far older is new.
            const fresh = swipe > root.swipe || swipe < root.swipe - 600000;
            if (!fresh && (swipe !== root.swipe || root.swipeOver || at < root.swipeAt))
                return;
            if (fresh)
                root.begin(panel, swipe);
            root.swipeAt = at;
            idle.restart();
            if (!root.swipeCloses)
                glide.target = amount;
        }

        function onDropRequested(panel: string, speed: real, swipe: real, at: real): void {
            if (swipe === root.swipe)
                root.finish(speed);
        }
    }
}
