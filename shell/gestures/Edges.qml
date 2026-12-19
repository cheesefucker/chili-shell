import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.services

// Swipes from the edges of the screen in tablet mode. Above everything, so that they
// also work in fullscreen programs.
PanelWindow {
    id: root

    readonly property int thickness: Math.max(12, Daemon.frameThickness)
    // Lets the keyboard keep its lowest keys.
    required property real keyboardHeight

    anchors {
        left: true
        top: true
        right: true
        bottom: true
    }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "chili-edges"
    mask: Region {
        Region {
            item: left
        }
        Region {
            item: right
        }
        Region {
            item: top
        }
        Region {
            item: bottomLeft
        }
        Region {
            item: bottom
        }
        Region {
            item: bottomRight
        }
    }

    Edge {
        id: left

        panel: "launcher"
        direction: Qt.vector2d(1, 0)
        width: root.thickness
        height: root.height - root.keyboardHeight
    }

    Edge {
        id: right

        panel: "control"
        direction: Qt.vector2d(-1, 0)
        x: root.width - width
        width: root.thickness
        height: root.height - root.keyboardHeight
    }

    Edge {
        id: top

        panel: "control"
        direction: Qt.vector2d(0, 1)
        x: root.thickness
        width: root.width - 2 * x
        height: root.thickness
        tappable: true
    }

    Edge {
        id: bottom

        panel: "overview"
        direction: Qt.vector2d(0, -1)
        x: root.width / 4
        y: root.height - height
        width: root.width / 2
        height: root.keyboardHeight > 0 ? 0 : root.thickness
    }

    component KeyboardEdge: Edge {
        direction: Qt.vector2d(0, -1)
        y: root.height - height
        width: root.width / 4 - root.thickness
        height: root.keyboardHeight > 0 ? 0 : root.thickness
        onSwiped: Daemon.send({
            cmd: "keyboard",
            keyboard: "show"
        })
    }

    KeyboardEdge {
        id: bottomLeft

        x: root.thickness
    }

    KeyboardEdge {
        id: bottomRight

        x: root.width - width - root.thickness
    }

    component Edge: Item {
        id: edge

        // The panel that follows the finger, if any.
        property string panel: ""
        property vector2d direction
        property bool tappable: false
        signal swiped

        function along(vector: var): real {
            return vector.x * direction.x + vector.y * direction.y;
        }

        DragHandler {
            property real pulled: 0

            target: null
            dragThreshold: 6
            onActiveTranslationChanged: {
                if (!active)
                    return;
                pulled = edge.along(activeTranslation);
                if (edge.panel !== "")
                    Panels.drag(edge.panel, root.screen.name, pulled / 320);
            }
            onActiveChanged: {
                if (active) {
                    pulled = 0;
                    return;
                }
                const speed = edge.along(centroid.velocity);
                const enough = pulled > 110 && speed > -200 || pulled > 24 && speed > 500;
                if (edge.panel !== "")
                    Panels.drop(enough);
                else if (enough)
                    edge.swiped();
            }
        }

        TapHandler {
            enabled: edge.tappable
            onTapped: Panels.toggle(edge.panel)
        }
    }
}
