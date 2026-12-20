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
        if (Panels.pulled !== "control")
            return;
        const speed = -centroid.velocity.x;
        const enough = back ? Panels.pull > 0.75 && speed > -500 || speed > 500 : Panels.pull > 0.3 && speed > -300 || Panels.pull > 0.05 && speed > 500;
        if (back && !enough)
            Panels.close();
        Panels.drop(enough && !back);
    }
}
