import QtQuick
import qs.services

// A part of the border that opens a panel when the pointer stays on it.
Item {
    id: root

    // Empty, if it opens something else by itself.
    property string panel: ""
    // How long the pointer stays before it opens.
    property int wait: 120
    required property string screen
    // The pointer came here by itself, and was not left behind by a closed panel.
    property bool entered: false
    // While a button is held, the pointer belongs to this window wherever it goes.
    readonly property alias pressed: press.active
    signal opened

    HoverHandler {
        id: hover

        onHoveredChanged: {
            Panels.edgeHovered = hovered;
            root.entered = hovered && !Panels.justClosed;
        }
    }

    PointHandler {
        id: press
    }

    Timer {
        interval: root.wait
        // What opens would take the pointer away from the hand.
        running: root.entered && !root.pressed
        onTriggered: {
            root.opened();
            if (root.panel !== "")
                Panels.hover(root.panel, root.screen);
        }
    }
}
