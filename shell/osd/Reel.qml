import QtQuick
import Quickshell
import qs.gestures
import qs.services

// Pulls the drawer out of the right edge with two fingers on a touchpad, or pushes it back.
Fingers {
    id: root

    required property ShellScreen screen
    property bool back: false
    // Another window may have begun it.
    property real from: 0

    shared: true
    onBegan: {
        from = Panels.pulled === "control" ? Panels.pull : Panels.drawerOpen ? 1 : 0;
        back = Panels.drawerOpen;
    }
    onMoved: {
        // The way of the fingers is short.
        if (Panels.hand === root)
            Panels.drag("control", screen.name, from - far * 2.4 / (Theme.drawerWidth(screen) + 34));
    }
    onDropped: {
        if (Panels.hand === root)
            Panels.letGo(back, -speed * 2.4);
    }
}
