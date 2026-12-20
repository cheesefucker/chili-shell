import QtQuick
import Quickshell
import qs.services

// Pulls the drawer out of the right edge together with the pointer, or pushes it back.
DragHandler {
    id: root

    required property ShellScreen screen

    target: null
    yAxis.enabled: false
    dragThreshold: 4
    // It was open when it was taken.
    property bool back: false

    onActiveTranslationChanged: {
        if (active)
            Panels.drag("control", screen.name, (back ? 1 : 0) - activeTranslation.x / (Theme.drawerWidth(screen) + 34));
    }
    onActiveChanged: {
        if (active) {
            back = Panels.drawerOpen;
            return;
        }
        Panels.letGo(back, -centroid.velocity.x);
    }
}
