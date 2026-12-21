pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Mirrors the state and config of chili-d. The defaults keep the shell usable without it.
Singleton {
    id: root

    readonly property bool tablet: state.mode === "tablet"
    readonly property bool modeForced: !!state.forced
    readonly property bool barVisible: state.bar_visible

    readonly property bool keyboardVisible: state.keyboard_visible ?? false
    readonly property string textField: state.text_field ?? ""
    readonly property bool rotationLocked: state.rotation_locked ?? false
    readonly property int brightness: state.brightness ?? -1
    readonly property string wallpaper: config.wallpaper.enabled ? state.wallpaper ?? "" : ""
    readonly property var keyboard: config.keyboard
    readonly property var lock: config.lock
    readonly property var idle: config.idle
    readonly property var notifications: config.notifications
    readonly property var pen: config.pen
    readonly property string niaServer: config.nia.server
    readonly property var toasts: config.toasts
    readonly property bool capsLock: state.caps_lock ?? false
    readonly property bool numLock: state.num_lock ?? false
    readonly property bool penUsed: state.pen ?? false

    readonly property string scheme: state.scheme || config.theme.scheme
    readonly property int frameThickness: config.frame.thickness
    readonly property int frameRounding: config.frame.rounding
    readonly property int workspaces: config.bar.workspaces
    readonly property list<string> dockApps: config.dock.apps

    property var state: ({
            mode: "laptop",
            bar_visible: false
        })
    property var config: ({
            theme: {
                scheme: "",
                programs: []
            },
            frame: {
                thickness: 10,
                rounding: 24,
                windows: true
            },
            bar: {
                workspaces: 5
            },
            overview: {
                special: []
            },
            dock: {
                apps: []
            },
            keyboard: {
                layouts: ["us", "ru"],
                split: false,
                scale: 1
            },
            wallpaper: {
                enabled: true
            },
            lock: {
                fingerprint: false
            },
            idle: {
                lock: 0,
                screen_off: 0,
                sleep: 0,
                sleep_on_battery: 0
            },
            notifications: {
                timeout: 5
            },
            toasts: {
                show: ["layout", "locks", "sound", "power", "connections", "modes"]
            },
            pen: {
                notes: "xournalpp"
            },
            nia: {
                server: ""
            }
        })

    property bool greeted: false
    readonly property alias connected: socket.connected
    property bool screenLocked: false

    signal lockRequested(locked: bool)
    signal lockLeftBehind
    signal failed(message: string)
    signal screenshotRequested(area: string)
    signal panelRequested(panel: string, action: string)
    signal pullRequested(panel: string, amount: real, swipe: real, at: real)
    signal dropRequested(panel: string, speed: real, swipe: real, at: real)
    signal resultsReceived(kind: string, text: string, items: var)
    signal statsReceived(stats: var)
    signal defaultsReceived(openers: var, programs: var)

    function send(request: var): void {
        if (socket.connected) {
            socket.write(JSON.stringify(request) + "\n");
            socket.flush();
        } else {
            console.warn("chili-d is not running");
        }
    }

    function reportLock(locked: bool): void {
        screenLocked = locked;
        send({
            cmd: "locked",
            locked: locked
        });
    }

    function receive(line: string): void {
        const event = JSON.parse(line);
        if (event.type === "state")
            receiveState(event);
        else if (event.type === "config")
            config = event.config;
        else if (event.type === "lock")
            lockRequested(event.locked);
        else if (event.type === "screenshot")
            screenshotRequested(event.area);
        else if (event.type === "panel")
            panelRequested(event.panel, event.action);
        else if (event.type === "pull")
            pullRequested(event.panel, event.amount, event.swipe ?? 0, event.at ?? 0);
        else if (event.type === "drop")
            dropRequested(event.panel, event.speed, event.swipe ?? 0, event.at ?? 0);
        else if (event.type === "results")
            resultsReceived(event.kind, event.text, event.items);
        else if (event.type === "stats")
            statsReceived(event);
        else if (event.type === "defaults")
            defaultsReceived(event.openers, event.programs);
        else if (event.type === "error")
            fail(event.message);
        else
            console.warn("chili-d sent an unknown event:", event.type);
    }

    function fail(message: string): void {
        console.warn("chili-d:", message);
        failed(message);
    }

    function receiveState(event: var): void {
        state = event;
        if (greeted)
            return;
        greeted = true;
        if (event.locked && !screenLocked)
            lockLeftBehind();
        else if (!event.locked && screenLocked)
            reportLock(true);
    }

    Socket {
        id: socket

        path: Quickshell.env("CHILI_SOCKET") || `${Quickshell.env("XDG_RUNTIME_DIR")}/chili.sock`
        connected: true
        parser: SplitParser {
            onRead: line => root.receive(line)
        }
        onConnectedChanged: {
            root.greeted = false;
            if (connected)
                root.send({
                    cmd: "subscribe"
                });
        }
    }

    Timer {
        interval: 3000
        repeat: true
        running: !socket.connected
        onTriggered: socket.connected = true
    }
}
