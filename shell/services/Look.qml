pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower

// How the picture looks: the palette and the faults of the tube. It is remembered between
// sessions.
Singleton {
    id: root

    // Background, low, middle, ink, the second colour and alarm.
    readonly property var tubes: [
        {
            name: "Wall",
            colors: wall
        },
        {
            name: "Ice",
            colors: ["#05070b", "#1d3c66", "#3f8fdc", "#b4ecff", "#ff2f7d", "#ff5a3c"]
        },
        {
            name: "Dogma",
            colors: ["#0a0410", "#4a1f78", "#9a45e0", "#ff4b9c", "#ffd84a", "#ff3030"]
        },
        {
            name: "Seraph",
            colors: ["#060824", "#0f4d63", "#2fb3a0", "#f6f1cf", "#ff6a4d", "#ff3d5e"]
        },
        {
            name: "Grove",
            colors: ["#050805", "#1f4a24", "#5da646", "#dcf5c2", "#8ea8ff", "#ff9d3a"]
        },
        {
            name: "Signal",
            colors: ["#0a0502", "#6e1c10", "#e0521c", "#ffc65e", "#3fe0c8", "#ff2d2d"]
        }
    ]
    readonly property var tube: tubes[Math.max(0, Math.min(tubes.length - 1, saved.tube))]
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

    signal glitched

    function next(): void {
        pick((saved.tube + 1) % tubes.length);
    }

    function pick(index: int): void {
        if (index === saved.tube)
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

    // A new wallpaper brings its own palette.
    Connections {
        property string last: Daemon.wallpaper

        target: Daemon

        function onWallpaperChanged(): void {
            if (last !== "" && last !== Daemon.wallpaper)
                saved.tube = 0;
            last = Daemon.wallpaper;
        }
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
        running: root.watchers > 0 && root.motion && !SystemStatus.onBattery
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
        running: root.glitches && root.crt && !SystemStatus.onBattery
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
