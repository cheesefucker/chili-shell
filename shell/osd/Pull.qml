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
    onActiveTranslationChanged: {
        if (active && !Panels.drawerOpen)
            Panels.drag("control", screen.name, -activeTranslation.x / (Theme.drawerWidth(screen) + 34));
    }
    onActiveChanged: {
        if (active)
            return;
        if (Panels.pulled === "control") {
            const speed = -centroid.velocity.x;
            Panels.drop(Panels.pull > 0.3 && speed > -300 || Panels.pull > 0.05 && speed > 500);
        } else if (Panels.drawerOpen && persistentTranslation.x > 60) {
            Panels.close();
        }
    }
    // The next one starts from nothing.
    onGrabChanged: transition => {
        if (transition === PointerDevice.GrabExclusive)
            persistentTranslation = Qt.vector2d(0, 0);
    }
}
