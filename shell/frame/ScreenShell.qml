import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import qs.bar
import qs.components
import qs.gestures
import qs.keyboard
import qs.notifications
import qs.osd
import qs.panels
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
        active: Daemon.wallpaper !== ""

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

    Osd {
        screen: root.modelData
    }

    PanelWindow {
        id: window

        readonly property bool barOpen: !Daemon.tablet && (Daemon.barVisible || edge.revealed)
        // The edges feel the pointer even if there is no border.
        readonly property int hotThickness: Math.max(2, root.thickness)
        property real leftInset: barOpen ? Theme.barWidth : root.thickness
        property real topInset: Daemon.tablet ? Theme.statusHeight : root.thickness
        property real bottomInset: root.keyboardOpen ? root.keyboardHeight : root.thickness

        Behavior on leftInset {
            Motion {}
        }
        Behavior on topInset {
            Motion {}
        }
        Behavior on bottomInset {
            Motion {}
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
                x: trayMenu.x
                y: trayMenu.y
                width: trayMenu.ready ? trayMenu.width : 0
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

        // Under the border, so that it comes from behind the bar.
        TrayMenu {
            id: trayMenu

            edge: window.leftInset
            upper: window.topInset
            lower: window.height - window.bottomInset
        }

        Border {
            anchors.fill: parent
            leftInset: window.leftInset
            topInset: window.topInset
            bottomInset: window.bottomInset
        }

        Item {
            id: edge

            property bool revealed: false

            width: Math.max(window.hotThickness, window.leftInset)
            height: parent.height
            clip: true

            HoverHandler {
                id: hover

                onHoveredChanged: {
                    if (hovered)
                        edge.revealed = true;
                }
            }

            Timer {
                interval: 400
                running: edge.revealed && !hover.hovered && !trayMenu.shown && !swipe.active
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

            Bar {
                x: parent.width - width
                height: parent.height
                visible: edge.width > root.thickness
                screen: root.modelData
                menu: trayMenu
            }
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

            panel: "control"
            screen: root.modelData.name
            x: parent.width - width
            width: Daemon.tablet ? 0 : window.hotThickness
            height: parent.height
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
            y: parent.height - (root.dockOpen ? height : 0)
            visible: y < parent.height

            Behavior on y {
                Motion {}
            }
        }
    }
}
