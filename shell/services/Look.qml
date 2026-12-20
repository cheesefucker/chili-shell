pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower
import Quickshell.Wayland

// How the picture looks: the palette and the faults of the tube. It is remembered between
// sessions.
Singleton {
    id: root

    // Background, low, middle, ink, the second colour and alarm. The choice is remembered by its
    // place here, so new ones go to the end.
    readonly property var tubes: [
        {
            name: "Wall",
            group: "wall",
            colors: wall
        },
        {
            name: "Ice",
            group: "vivid",
            colors: ["#05070b", "#1d3c66", "#3f8fdc", "#b4ecff", "#ff2f7d", "#ff5a3c"]
        },
        {
            name: "Dogma",
            group: "vivid",
            colors: ["#0a0410", "#4a1f78", "#9a45e0", "#ff4b9c", "#ffd84a", "#ff3030"]
        },
        {
            name: "Seraph",
            group: "vivid",
            colors: ["#060824", "#0f4d63", "#2fb3a0", "#f6f1cf", "#ff6a4d", "#ff3d5e"]
        },
        {
            name: "Grove",
            group: "vivid",
            colors: ["#050805", "#1f4a24", "#5da646", "#dcf5c2", "#8ea8ff", "#ff9d3a"]
        },
        {
            name: "Signal",
            group: "vivid",
            colors: ["#0a0502", "#6e1c10", "#e0521c", "#ffc65e", "#3fe0c8", "#ff2d2d"]
        },
        {
            name: "Graphite",
            group: "quiet",
            colors: ["#0a0a0b", "#2a2b2e", "#85878c", "#dcdde0", "#8fb4d9", "#e5786d"]
        },
        {
            name: "Ash",
            group: "quiet",
            colors: ["#0b0a09", "#2d2a27", "#8c857c", "#e0dad0", "#d9a066", "#e0705f"]
        },
        {
            name: "Moss",
            group: "quiet",
            colors: ["#090b0a", "#262c28", "#7f8a82", "#d5ddd6", "#9cc48a", "#e07a68"]
        },
        {
            name: "Plum",
            group: "quiet",
            colors: ["#0b0a0d", "#2b2830", "#88828f", "#ddd8e2", "#b9a0e0", "#e5768a"]
        },
        {
            name: "Onyx",
            group: "quiet",
            colors: ["#050505", "#262626", "#808080", "#d6d6d6", "#f4f4f4", "#d96c6c"]
        },
        {
            name: "Mocha",
            group: "known",
            colors: ["#11111b", "#313244", "#9399b2", "#cdd6f4", "#cba6f7", "#f38ba8"]
        },
        {
            name: "Gruvbox",
            group: "known",
            colors: ["#1d2021", "#3c3836", "#a89984", "#ebdbb2", "#fabd2f", "#fb4934"]
        },
        {
            name: "Rose Pine",
            group: "known",
            colors: ["#191724", "#403d52", "#908caa", "#e0def4", "#ebbcba", "#eb6f92"]
        },
        {
            name: "One Dark",
            group: "known",
            colors: ["#1e2127", "#3e4451", "#8b93a2", "#d7dae0", "#61afef", "#e06c75"]
        },
        {
            name: "Everforest",
            group: "known",
            colors: ["#232a2e", "#475258", "#9da9a0", "#d3c6aa", "#a7c080", "#e67e80"]
        },
        {
            name: "Nord",
            group: "known",
            colors: ["#242933", "#434c5e", "#98a2b5", "#e5e9f0", "#88c0d0", "#bf616a"]
        }
    ]
    readonly property var tube: tubes[Math.max(0, Math.min(tubes.length - 1, saved.tube))]
    // How strong the light, the oil film and the grain are: a grey palette stays grey and calm.
    readonly property real mood: {
        const middle = Qt.color(tube.colors[2]);
        return Math.min(1, 0.3 + 2.1 * (Math.max(middle.r, middle.g, middle.b) - Math.min(middle.r, middle.g, middle.b)));
    }
    // The oil film on black: where the plates have no colour, black stays black.
    readonly property real film: {
        const low = Qt.color(tube.colors[1]);
        return Math.min(1, 0.15 + 5 * (Math.max(low.r, low.g, low.b) - Math.min(low.r, low.g, low.b)));
    }
    // All of them at once: the choice of the single ones is kept.
    readonly property bool effects: saved.effects
    readonly property bool crt: effects && saved.crt
    readonly property bool glow: effects && saved.glow
    readonly property bool motion: effects && saved.motion
    readonly property bool trails: effects && saved.trails
    readonly property bool glitches: effects && saved.glitches
    readonly property bool vision: effects && saved.vision
    // What was chosen, even while all of them are off.
    readonly property var chosen: saved
    // From 1 to 0 after the phosphor changes.
    property real degauss: 0
    // The palette that chili-d makes from the wallpaper.
    property var palette: ({})
    property var own: null
    // The size of the wallpaper and the things that were found on it.
    property var picture: null
    readonly property var wall: {
        if (own?.length === 6)
            return own;
        // A palette of another program has no colours for the tube.
        const role = (name, fallback) => palette[name] ? `#${palette[name]}` : fallback;
        const primary = Qt.color(role("primary", "#f9b7a5"));
        const surface = Qt.color(role("surface", "#130d0b"));
        const mix = part => Qt.rgba(surface.r + (primary.r - surface.r) * part, surface.g + (primary.g - surface.g) * part, surface.b + (primary.b - surface.b) * part, 1);
        return [surface, mix(0.3), mix(0.62), role("onSurface", "#f9e0da"), role("tertiary", "#ffce74"), role("error", "#fa746f")];
    }

    // Seconds for what moves by itself. They run while somebody watches.
    property real time: Math.random() * 60
    // The same for slow waves. What they are drawn on is not made anew for every tick.
    property real drift: time
    property int ticks: 0
    readonly property bool smooth: PowerProfiles.profile === PowerProfile.Performance && !SystemStatus.onBattery
    property int watchers: 0
    // How many pictures move over the screen now.
    property int movers: 0
    // Nobody touched anything for a while: what only moves to look nice stands still.
    readonly property alias resting: rest.isIdle

    // The same colours for other programs. While the palette of the wallpaper is not there yet, they
    // are not known.
    readonly property string inks: Daemon.connected && (tube !== tubes[0] || own !== null || palette.primary !== undefined) ? tube.colors.map(colour => `${Qt.color(colour)}`.slice(-6)).join(" ") : ""

    onInksChanged: telling.restart()

    // Somebody who looks through the palettes does not repaint everything at each of them.
    Timer {
        id: telling

        interval: 500
        onTriggered: {
            if (root.inks !== "")
                Daemon.send({
                    cmd: "tube",
                    colours: root.inks.split(" ")
                });
        }
    }

    signal glitched

    function next(): void {
        pick((saved.tube + 1) % tubes.length);
    }

    function pick(index: int): void {
        if (index === saved.tube || !tubes[index])
            return;
        saved.tube = index;
        shake.from = 1;
        shake.restart();
    }

    function toggle(name: string): void {
        saved[name] = !saved[name];
        if (name === "crt" || name === "effects") {
            shake.from = 0.5;
            shake.restart();
        }
    }

    IdleMonitor {
        id: rest

        timeout: 20
        // A film keeps the screen on, but it does not need the waves.
        respectInhibitors: false
    }

    NumberAnimation {
        id: shake

        target: root
        property: "degauss"
        to: 0
        duration: 700
        easing.type: Easing.OutQuad
    }

    // Not every frame, to leave the machine alone. With the performance profile everything that
    // moves by itself is smooth, the slow waves too.
    Timer {
        property real last: 0

        interval: root.smooth ? 33 : 100
        repeat: true
        running: root.watchers > 0 && root.motion && !root.resting && !SystemStatus.onBattery
        onRunningChanged: last = Date.now()
        onTriggered: {
            const now = Date.now();
            // A late tick does not slow the waves down, and a long pause is not a jump.
            root.time = (root.time + Math.max(0, Math.min(0.2, (now - last) / 1000))) % 3600;
            last = now;
            root.ticks = (root.ticks + 1) % 3;
            if (root.smooth || root.ticks === 0)
                root.drift = root.time;
        }
    }

    // A fault now and then, but not on the battery.
    Timer {
        interval: 14000
        repeat: true
        running: root.glitches && root.crt && !root.resting && !SystemStatus.onBattery
        onTriggered: {
            interval = 9000 + Math.random() * 20000;
            root.glitched();
        }
    }

    FileView {
        path: Quickshell.statePath("look.json")
        blockLoading: true
        printErrors: false
        onAdapterUpdated: writeAdapter()

        JsonAdapter {
            id: saved

            property int tube: 0
            property bool effects: true
            property bool crt: true
            property bool glow: true
            property bool motion: true
            property bool trails: true
            property bool glitches: true
            property bool vision: true
        }
    }

    FileView {
        path: Daemon.scheme
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            try {
                const scheme = JSON.parse(text());
                root.own = scheme.tube ?? null;
                root.palette = scheme.colours ?? {};
                root.picture = scheme.picture ?? null;
            } catch (error) {
                console.warn(`${path}: ${error.message}`);
            }
        }
    }
}
