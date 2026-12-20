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
        }

        IdleInhibitor {
            window: window
            enabled: Session.awake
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

            width: window.leftInset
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
                running: edge.revealed && !hover.hovered
                onTriggered: edge.revealed = false
            }

            Bar {
                x: parent.width - width
                height: parent.height
                visible: edge.width > root.thickness
                screen: root.modelData
                window: window
            }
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
