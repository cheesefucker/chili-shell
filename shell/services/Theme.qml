pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root

    property var palette: ({})

    readonly property color surface: role("surface", "#130d0b")
    readonly property color surfaceContainer: role("surfaceContainer", "#221714")
    readonly property color surfaceContainerHigh: role("surfaceContainerHigh", "#291d1a")
    readonly property color surfaceContainerHighest: role("surfaceContainerHighest", "#30231f")
    // Not named after the Material roles: QML takes "onSurface" for a signal handler.
    readonly property color text: role("onSurface", "#f9e0da")
    readonly property color textDim: role("onSurfaceVariant", "#bca6a1")
    readonly property color primary: role("primary", "#f9b7a5")
    readonly property color primaryText: role("onPrimary", "#613427")
    readonly property color primaryContainer: role("primaryContainer", "#764638")
    readonly property color primaryContainerText: role("onPrimaryContainer", "#ffdcd2")
    readonly property color secondaryContainer: role("secondaryContainer", "#51342d")
    readonly property color secondaryContainerText: role("onSecondaryContainer", "#dfb6ab")
    readonly property color error: role("error", "#fa746f")
    readonly property color success: role("success", "#b5ccba")

    // Daylight, and the lights of the waves. They do not depend on the wallpaper.
    readonly property color sun: "#ffce74"
    readonly property list<color> flashes: ["#ff705c", "#68beff", "#ffc85c", "#ba9aff", "#6ee6b4"]
    // Hatch and other marks for what is left.
    readonly property color hatch: mix(surface, textDim, 0.45)
    // A hairline around everything that floats.
    readonly property color ring: Qt.alpha(text, 0.12)

    readonly property int barWidth: 64
    readonly property int statusHeight: 44
    readonly property int launcherWidth: 700
    readonly property int dashboardWidth: 880
    // The dock and the space under it.
    readonly property int dockHeight: 84 + 12 + Daemon.frameThickness
    // Around the blocks that hang beside the border.
    readonly property int blockGap: 14
    readonly property int touchTarget: 60

    readonly property int durationShort: 200
    readonly property int durationLong: 450
    readonly property list<real> emphasized: [0.05, 0.7, 0.1, 1, 1, 1]

    function keyboardHeight(screen: var): real {
        const landscape = screen.width > screen.height;
        const size = landscape ? Math.min(426, screen.height * 0.42) : Math.min(460, screen.height * 0.27);
        return Math.round(size * Daemon.keyboard.scale);
    }

    function mix(a: color, b: color, part: real): color {
        return Qt.rgba(a.r + (b.r - a.r) * part, a.g + (b.g - a.g) * part, a.b + (b.b - a.b) * part, a.a + (b.a - a.a) * part);
    }

    function role(name: string, fallback: color): color {
        return palette[name] ? `#${palette[name]}` : fallback;
    }

    FileView {
        path: Daemon.scheme
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            try {
                root.palette = JSON.parse(text()).colours ?? {};
            } catch (error) {
                console.warn(`${path}: ${error.message}`);
            }
        }
    }
}
