pragma Singleton

import QtQuick
import Quickshell

Singleton {
    id: root

    // One pixel of the picture. Everything is drawn on this grid.
    readonly property int dot: 2

    property color surface: Look.tube.colors[0]
    property color low: Look.tube.colors[1]
    property color textDim: Look.tube.colors[2]
    property color text: Look.tube.colors[3]
    property color accent: Look.tube.colors[4]
    property color error: Look.tube.colors[5]

    // Nodes: the body, its edge, fields on it, the one under the pointer, what is chosen, and
    // text that is not important.
    readonly property color node: grey(0.07)
    readonly property color edge: grey(0.42)
    readonly property color field: grey(0.2)
    readonly property color hover: grey(0.33)
    readonly property color pick: mix(surface, textDim, 0.6)
    readonly property color dull: mix(grey(1), text, 0.45)
    readonly property int radius: 0
    readonly property int letters: 13
    // Every kind of nodes has a colour, as far from the main one.
    readonly property var kinds: ({
            sound: 0.4,
            player: 0.4,
            clock: 0.75,
            calendar: 0.75,
            hardware: 0.88,
            model: 0.88,
            models: 0.88,
            news: 0.25
        })

    readonly property string font: letters.font.family
    readonly property string icons: symbols.font.family

    readonly property int barWidth: 60
    readonly property int statusHeight: 44
    readonly property int launcherWidth: 660
    readonly property int dashboardWidth: 880
    // The dock and the space under it.
    readonly property int dockHeight: 84 + 12 + Daemon.frameThickness
    readonly property int touchTarget: 60
    readonly property int durationShort: 120
    readonly property int durationLong: 450
    readonly property list<real> emphasized: [0.05, 0.7, 0.1, 1, 1, 1]

    function keyboardHeight(screen: var): real {
        const landscape = screen.width > screen.height;
        const size = landscape ? Math.min(426, screen.height * 0.42) : Math.min(460, screen.height * 0.27);
        return Math.round(size * Daemon.keyboard.scale);
    }

    // Between the background and the middle colour, with little of their hue.
    function grey(part: real): color {
        const tint = mix(surface, textDim, part);
        const light = 0.3 * tint.r + 0.59 * tint.g + 0.11 * tint.b;
        return mix(tint, Qt.rgba(light, light, light, 1), 0.7);
    }

    function kind(name: string, light: real): color {
        return Qt.hsva((Math.max(0, textDim.hsvHue) + (kinds[name] ?? 0)) % 1, 0.78, light, 1);
    }

    function head(name: string): color {
        return kind(name, 0.95);
    }

    function wire(name: string): color {
        return kind(name, 1);
    }

    function mix(a: color, b: color, part: real): color {
        return Qt.rgba(a.r + (b.r - a.r) * part, a.g + (b.g - a.g) * part, a.b + (b.b - a.b) * part, a.a + (b.a - a.a) * part);
    }

    FontLoader {
        id: letters

        source: Qt.resolvedUrl("../fonts/ChiliMono.ttf")
    }

    FontLoader {
        id: symbols

        source: Qt.resolvedUrl("../fonts/ChiliIcons.ttf")
    }

    component Fade: ColorAnimation {
        duration: 350
    }

    Behavior on surface {
        Fade {}
    }
    Behavior on low {
        Fade {}
    }
    Behavior on textDim {
        Fade {}
    }
    Behavior on text {
        Fade {}
    }
    Behavior on accent {
        Fade {}
    }
    Behavior on error {
        Fade {}
    }
}
