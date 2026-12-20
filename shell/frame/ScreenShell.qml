import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import qs.bar
import qs.components
import qs.effects
import qs.gestures
import qs.keyboard
import qs.notifications
import qs.osd
import qs.panels
import qs.popups
import qs.services
import qs.tablet
import qs.wallpaper

Scope {
    id: root

    required property ShellScreen modelData
    readonly property int thickness: Daemon.frameThickness
    readonly property bool focused: (Hyprland.focusedMonitor?.name ?? modelData.name) === modelData.name
    readonly property bool keyboardOpen: Daemon.keyboardVisible && focused
    readonly property real keyboardHeight: Theme.keyboardHeight(modelData)

    Reserve {
        screen: root.modelData
        anchors.left: true
        exclusiveZone: !Daemon.tablet && Daemon.barVisible ? Theme.barWidth : root.thickness
    }

    Reserve {
        screen: root.modelData
        anchors.top: true
        exclusiveZone: Daemon.tablet ? Theme.statusHeight : root.thickness
    }

    Reserve {
        screen: root.modelData
        anchors.right: true
        exclusiveZone: root.thickness
    }

    Reserve {
        screen: root.modelData
        anchors.bottom: true
        exclusiveZone: root.keyboardOpen ? 0 : root.thickness
    }

    LazyLoader {
        active: root.keyboardOpen

        KeyboardWindow {
            screen: root.modelData
            boardHeight: root.keyboardHeight
        }
    }

    PanelHost {
        screen: root.modelData
        keyboardHeight: root.keyboardOpen ? root.keyboardHeight : 0
        topInset: Daemon.tablet ? Theme.statusHeight : root.thickness
    }

    LazyLoader {
        active: Daemon.wallpaper !== "" || Look.vision

        Wallpaper {
            screen: root.modelData
        }
    }

    LazyLoader {
        active: Daemon.tablet && Panels.open === ""

        Edges {
            screen: root.modelData
            keyboardHeight: root.keyboardOpen ? root.keyboardHeight : 0
        }
    }

    Popups {
        screen: root.modelData
        focused: root.focused
        topInset: Daemon.tablet ? Theme.statusHeight : root.thickness
    }

    ToastPanel {
        screen: root.modelData
        focused: root.focused
        bottomInset: root.keyboardOpen ? root.keyboardHeight : root.thickness
    }

    Levels {
        id: level

        screen: root.modelData
        focused: root.focused
        gripped: rightEdge.pressed
        topInset: Daemon.tablet ? Theme.statusHeight : root.thickness
        bottomInset: root.keyboardOpen ? root.keyboardHeight : root.thickness
        onHoveredChanged: {
            if (!hovered)
                rightEdge.entered = false;
        }
    }

    PopupHost {
        screen: root.modelData
        topInset: Daemon.tablet ? Theme.statusHeight : root.thickness
        bottomInset: root.keyboardOpen ? root.keyboardHeight : root.thickness
        shell: window
        levels: level
    }

    PanelWindow {
        id: window

        readonly property bool barOpen: !Daemon.tablet && (Daemon.barVisible || edge.revealed)
        // The edges feel the pointer even if there is no border.
        readonly property int hotThickness: Math.max(2, root.thickness)
        readonly property real leftInset: Math.max(root.thickness, leftSpring.value)
        // Where the edge of the hidden bar is: its shadow is out of the screen too.
        readonly property real barAway: -46
        readonly property real topInset: Math.max(0, topSpring.value)
        readonly property real bottomInset: Math.max(0, bottomSpring.value)

        Spring {
            id: leftSpring

            target: edge.taken ? edge.from + edge.pulled : window.barOpen ? Theme.barWidth : window.barAway
            held: edge.taken
            // It swings when it comes. On its way out it would look in again.
            stiffness: window.barOpen ? 210 : 260
            damping: window.barOpen ? 19 : 33
            precision: 0.05
        }

        Spring {
            id: topSpring

            target: Daemon.tablet ? Theme.statusHeight : root.thickness
            damping: 22
            precision: 0.05
        }

        Spring {
            id: bottomSpring

            target: root.keyboardOpen ? root.keyboardHeight : root.thickness
            damping: 26
            precision: 0.05
        }

        screen: root.modelData
        anchors {
            left: true
            top: true
            right: true
            bottom: true
        }
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        WlrLayershell.namespace: "chili-shell"

        mask: Region {
            Region {
                item: edge
            }
            Region {
                item: statusLine
            }
            // A swipe goes on outside of the bar and of the edge. What lies under them would
            // take the pointer as soon as it is there.
            Region {
                width: edge.taken || edge.pressed || rightEdge.pressed ? window.width : 0
                height: window.height
            }
            Region {
                x: trayMenu.x - trayMenu.gap
                y: trayMenu.y
                width: trayMenu.ready ? trayMenu.width + trayMenu.gap : 0
                height: trayMenu.height
            }
            Region {
                item: topEdge
            }
            Region {
                item: rightEdge
            }
            Region {
                item: bottomEdge
            }
        }

        IdleInhibitor {
            window: window
            enabled: Session.awake
        }

        Border {
            anchors.fill: parent
            leftInset: root.thickness
            topInset: window.topInset
            bottomInset: window.bottomInset
        }

        Item {
            id: edge

            property bool revealed: false

            // It does not slip away from under the pointer while it is pulled.
            width: Math.max(window.hotThickness, window.leftInset, taken ? Theme.barWidth : 0)
            height: parent.height

            HoverHandler {
                id: hover

                onHoveredChanged: {
                    if (hovered)
                        edge.revealed = true;
                }
            }

            Timer {
                interval: 400
                running: edge.revealed && !hover.hovered && !trayMenu.shown && !edge.taken && !Panels.besideOpen
                onTriggered: edge.revealed = false
            }

            readonly property alias pressed: press.active

            // A quick click into the corner does not wait for the bar to come out.
            TapHandler {
                enabled: !Daemon.tablet
                onTapped: point => {
                    if (point.position.y < bar.corner && !bar.cornerTaken)
                        Panels.toggle("overview");
                }
            }

            PointHandler {
                id: press
            }

            // The bar goes with the hand: to the right it is pinned, and to the left it hides.
            property bool taken: false
            property real from: 0
            property real pulled: 0

            function take(): void {
                from = leftSpring.value;
                pulled = 0;
                taken = true;
            }

            function pull(far: real): void {
                pulled = far < 0 ? far : 18 * (1 - Math.exp(-far / 50));
            }

            function letGo(far: real, speed: real): void {
                if (far + speed * 0.1 > 40)
                    pin(true);
                else if (far + speed * 0.1 < -24)
                    pin(false);
                taken = false;
            }

            // With two fingers on a touchpad.
            Fingers {
                enabled: going || !Daemon.tablet && window.barOpen
                onBeginning: edge.take()
                onMoved: edge.pull(far)
                onDropped: edge.letGo(far, speed)
            }

            function pin(on: bool): void {
                if (!on) {
                    revealed = false;
                    trayMenu.shown = false;
                }
                if (on !== Daemon.barVisible)
                    Daemon.send({
                        cmd: "bar",
                        bar: on ? "show" : "hide"
                    });
            }

            DragHandler {
                id: swipe

                // The translation is already gone when the button is let go.
                property real far: 0

                enabled: !Daemon.tablet
                target: null
                yAxis.enabled: false
                dragThreshold: 6
                onActiveTranslationChanged: {
                    if (!active)
                        return;
                    far = activeTranslation.x;
                    edge.pull(far);
                }
                onActiveChanged: {
                    if (active) {
                        far = 0;
                        edge.take();
                    } else {
                        edge.letGo(far, centroid.velocity.x);
                    }
                }
            }

            Tube {
                x: leftSpring.value - width
                width: Theme.barWidth
                height: parent.height
                visible: leftSpring.value > window.barAway + 1
                // Small icons and digits have to be read at a glance.
                crt: false
                psy: 0
                // It may be there all day: it lives while the pointer is on it.
                alive: hover.hovered || trayMenu.shown

                Bar {
                    id: bar

                    // The islands end where the windows begin.
                    x: 10

                    shown: window.barOpen
                    height: parent.height
                    screen: root.modelData
                    menu: trayMenu
                }
            }
        }

        TrayMenu {
            id: trayMenu

            edge: window.leftInset
            upper: window.topInset
            lower: window.height - window.bottomInset
        }

        Wire {
            leash: true
            from: Item {
                readonly property bool seen: true
                readonly property real lit: 1

                x: window.leftInset
                y: trayMenu.center
            }
            to: trayMenu
        }

        HotEdge {
            id: topEdge

            panel: "dashboard"
            screen: root.modelData.name
            anchors.horizontalCenter: parent.horizontalCenter
            width: Daemon.tablet ? 0 : Theme.dashboardWidth
            height: window.hotThickness
        }

        HotEdge {
            id: rightEdge

            screen: root.modelData.name
            onOpened: level.hovered = true
            x: parent.width - width
            width: Daemon.tablet ? 0 : window.hotThickness
            height: parent.height

            Pull {
                screen: root.modelData
            }

            Reel {
                screen: root.modelData
            }

            Turn {
                anchors.fill: parent
            }
        }

        HotEdge {
            id: bottomEdge

            panel: "launcher"
            screen: root.modelData.name
            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height - height
            width: Daemon.tablet ? 0 : Theme.launcherWidth
            height: window.hotThickness
        }

        StatusLine {
            id: statusLine

            screen: root.modelData
            y: window.topInset - height
            width: parent.width
            height: Daemon.tablet ? Theme.statusHeight : 0
            visible: window.topInset > root.thickness
        }
    }
}
