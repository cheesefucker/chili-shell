pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Mirrors the state and config of chili-d. The defaults keep the shell usable without it.
Singleton {
    id: root

    readonly property bool tablet: state.mode === "tablet"
    readonly property bool barVisible: state.bar_visible

    readonly property string scheme: config.theme.scheme
    readonly property string font: config.theme.font
    readonly property string monoFont: config.theme.mono_font
    readonly property int frameThickness: config.frame.thickness
    readonly property int frameRounding: config.frame.rounding
    readonly property int workspaces: config.bar.workspaces
    readonly property list<string> dockApps: config.dock.apps

    property var state: ({
            mode: "laptop",
            bar_visible: true
        })
    property var config: ({
            theme: {
                scheme: `${Quickshell.env("HOME")}/.local/state/caelestia/scheme.json`,
                font: "Rubik",
                mono_font: "JetBrainsMono Nerd Font"
            },
            frame: {
                thickness: 10,
                rounding: 24
            },
            bar: {
                workspaces: 5
            },
            dock: {
                apps: []
            }
        })

    function receive(line: string): void {
        const event = JSON.parse(line);
        if (event.type === "state")
            state = event;
        else if (event.type === "config")
            config = event.config;
        else
            console.warn("chili-d:", event.message);
    }

    Socket {
        id: socket

        path: Quickshell.env("CHILI_SOCKET") || `${Quickshell.env("XDG_RUNTIME_DIR")}/chili.sock`
        connected: true
        parser: SplitParser {
            onRead: line => root.receive(line)
        }
        onConnectedChanged: {
            if (connected) {
                write('{"cmd":"subscribe"}\n');
                flush();
            }
        }
    }

    Timer {
        interval: 3000
        repeat: true
        running: !socket.connected
        onTriggered: socket.connected = true
    }
}
