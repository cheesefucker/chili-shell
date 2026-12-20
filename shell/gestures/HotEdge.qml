import QtQuick
import qs.services

// A part of the border that opens a panel when the pointer stays on it.
Item {
    id: root

    // Empty, if it opens something else by itself.
    property string panel: ""
    required property string screen
    // The pointer came here by itself, and was not left behind by a closed panel.
    property bool entered: false
    signal opened

    HoverHandler {
        id: hover

        onHoveredChanged: {
            Panels.edgeHovered = hovered;
            root.entered = hovered && !Panels.justClosed;
        }
    }

    Timer {
        interval: 120
        running: root.entered
        onTriggered: {
            root.opened();
            if (root.panel !== "")
                Panels.hover(root.panel, root.screen);
        }
    }
}
