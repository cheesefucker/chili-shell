import QtQuick
import Quickshell
import qs.services

// A part of the screen that is swiped away from its edge.
Item {
    id: edge

    required property ShellScreen screen
    // The panel that follows the finger, if any.
    property string panel: ""
    property vector2d direction
    // How far the finger goes until the panel is whole.
    property real reach: 320
    property bool tappable: false
    // A finger that stops on its way means something else.
    property bool holdable: false
    readonly property alias active: drag.active
    readonly property alias pulled: drag.pulled
    readonly property point at: drag.centroid.position

    signal swiped
    signal held

    function along(vector: var): real {
        return vector.x * direction.x + vector.y * direction.y;
    }

    DragHandler {
        id: drag

        property real pulled: 0
        // Where the finger was slow for the last time.
        property real rest: 0
        property bool done: false

        target: null
        dragThreshold: 6
        onActiveTranslationChanged: {
            if (!active || done)
                return;
            pulled = edge.along(activeTranslation);
            if (edge.panel !== "")
                Panels.drag(edge.panel, edge.screen.name, pulled / edge.reach);
            if (edge.holdable && Math.abs(pulled - rest) > 10) {
                rest = pulled;
                still.restart();
            }
        }
        onActiveChanged: {
            if (active) {
                pulled = 0;
                rest = 0;
                done = false;
                return;
            }
            still.stop();
            if (done)
                return;
            const speed = edge.along(centroid.velocity);
            const enough = pulled > 110 && speed > -200 || pulled > 24 && speed > 500;
            pulled = 0;
            if (edge.panel !== "")
                Panels.drop(enough);
            else if (enough)
                edge.swiped();
        }
    }

    Timer {
        id: still

        interval: 260
        onTriggered: {
            if (!drag.active || drag.pulled < 60 || drag.pulled > edge.reach * 0.6)
                return;
            drag.done = true;
            edge.held();
        }
    }

    TapHandler {
        enabled: edge.tappable
        onTapped: Panels.toggle(edge.panel)
    }
}
