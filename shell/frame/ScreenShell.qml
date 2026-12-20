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
    readonly property bool dockOpen: Daemon.tablet && !keyboardOpen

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
        exclusiveZone: root.keyboardOpen ? 0 : root.dockOpen ? Theme.dockHeight : root.thickness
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
        dockHeight: root.dockOpen ? Theme.dockHeight : 0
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
        bottomInset: root.keyboardOpen ? root.keyboardHeight : root.dockOpen ? Theme.dockHeight : root.thickness
    }

    Levels {
        id: level

        screen: root.modelData
        focused: root.focused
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
        bottomInset: root.keyboardOpen ? root.keyboardHeight : root.dockOpen ? Theme.dockHeight : root.thickness
        shell: window
        levels: level
    }

    PanelWindow {
        id: window

        readonly property bool barOpen: !Daemon.tablet && (Daemon.barVisible || edge.revealed)
        // The edges feel the pointer even if there is no border.
        readonly property int hotThickness: Math.max(2, root.thickness)
        readonly property real leftInset: Math.max(0, leftSpring.value)
        readonly property real topInset: Math.max(0, topSpring.value)
        readonly property real bottomInset: Math.max(0, bottomSpring.value)

        Spring {
            id: leftSpring

            target: window.barOpen ? Theme.barWidth : root.thickness
            stiffness: 210
            damping: 19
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
            Region {
                item: dock
            }
            // A swipe goes on outside of the bar.
            Region {
                width: swipe.active ? window.width : 0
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

        // The panels that darken the screen end above the dock.
        Rectangle {
            id: dark

            readonly property string panel: Panels.pulled !== "" ? Panels.pulled : Panels.open
            readonly property bool here: (Panels.pulled !== "" ? Panels.pulledScreen : Panels.screen) === root.modelData.name
            readonly property real strength: !here ? 0 : panel === "launcher" ? 0.7 : panel === "overview" ? 0.8 : panel === "settings" ? 0.6 : 0

            x: root.thickness
            y: parent.height - height
            width: parent.width - 2 * x
            height: Theme.dockHeight
            visible: root.dockOpen && shade.value > 0.002
            color: Theme.surface
            opacity: shade.value

            Spring {
                id: shade

                target: dark.strength * (Panels.pulled !== "" ? Math.min(1, Panels.pull) : 1)
                held: Panels.pulled !== ""
                stiffness: 420
                damping: 40
                precision: 0.002
            }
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

            width: Math.max(window.hotThickness, window.leftInset)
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
                running: edge.revealed && !hover.hovered && !trayMenu.shown && !swipe.active && !Panels.besideOpen
                onTriggered: edge.revealed = false
            }

            // A swipe to the right pins the bar, and one to the left hides it.
            DragHandler {
                id: swipe

                enabled: !Daemon.tablet
                target: null
                yAxis.enabled: false
                onActiveTranslationChanged: {
                    if (!active || Math.abs(activeTranslation.x) < 20)
                        return;
                    const pin = activeTranslation.x > 0;
                    if (!pin) {
                        edge.revealed = false;
                        trayMenu.shown = false;
                    }
                    if (pin !== Daemon.barVisible)
                        Daemon.send({
                            cmd: "bar",
                            bar: pin ? "show" : "hide"
                        });
                }
            }

            Tube {
                x: parent.width - width
                width: Theme.barWidth
                height: parent.height
                visible: edge.width > root.thickness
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

        BarTip {
            bar: bar
            edge: window.leftInset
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

            y: window.topInset - height
            width: parent.width
            height: Daemon.tablet ? Theme.statusHeight : 0
            visible: window.topInset > root.thickness
        }

        Dock {
            id: dock

            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height - height * rise.value
            visible: rise.value > 0.01

            Spring {
                id: rise

                target: root.dockOpen ? 1 : 0
                stiffness: root.dockOpen ? 170 : 260
                damping: root.dockOpen ? 16 : 32
                precision: 0.002
            }
        }
    }
}
