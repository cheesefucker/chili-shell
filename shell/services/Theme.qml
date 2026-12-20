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

    function mix(a: color, b: color, part: real): color {
        return Qt.rgba(a.r + (b.r - a.r) * part, a.g + (b.g - a.g) * part, a.b + (b.b - a.b) * part, a.a + (b.a - a.a) * part);
    }

    FontLoader {
        id: letters

        source: Qt.resolvedUrl("../fonts/ChiliPixel.ttf")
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
