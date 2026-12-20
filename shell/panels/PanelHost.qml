import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.control
import qs.dashboard
import qs.launcher
import qs.overview
import qs.pen
import qs.power
import qs.services

// Holds the open panel. The window exists only while there is something to show.
Scope {
    id: root

    required property ShellScreen screen
    // Space at the bottom that belongs to the on-screen keyboard or the dock.
    required property real keyboardHeight
    required property real dockHeight
    readonly property real bottomInset: keyboardHeight + (["launcher", "overview"].includes(panel) ? dockHeight : 0)
    required property real topInset

    readonly property bool open: Panels.open !== "" && Panels.screen === screen.name
    readonly property bool pulling: Panels.pulled !== "" && Panels.pulledScreen === screen.name
    // Outlives the request, so that the panel can leave the screen.
    property string panel: ""
    property bool loaded: false

    onOpenChanged: {
        if (open) {
            panel = Panels.open;
            loaded = true;
        }
    }

    onPullingChanged: {
        if (pulling) {
            panel = Panels.pulled;
            loaded = true;
        } else if (!open && Panels.pull === 0) {
            loaded = false;
        }
    }

    Connections {
        target: Panels

        function onOpenChanged(): void {
            if (root.open)
                root.panel = Panels.open;
        }
    }

    LazyLoader {
        active: root.loaded

        PanelWindow {
            id: window

            property real progress: 0

            Component.onCompleted: progress = Qt.binding(() => root.pulling ? Panels.pull : root.open ? 1 : 0)
            onProgressChanged: {
                if (progress === 0 && !root.open && !root.pulling)
                    root.loaded = false;
            }

            Behavior on progress {
                enabled: !root.pulling

                Motion {
                    duration: root.open ? Theme.durationLong : Theme.durationShort
                }
            }

            screen: root.screen
            anchors {
                left: true
                top: true
                right: true
                bottom: true
            }
            exclusionMode: ExclusionMode.Ignore
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-panel"
            WlrLayershell.keyboardFocus: !root.open ? WlrKeyboardFocus.None : Panels.hovering && root.panel !== "launcher" ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.Exclusive

            // Something was typed, so the panel is in use even without the pointer.
            readonly property bool typed: (area.Window.activeFocusItem?.text ?? "") !== ""
            readonly property Item hovered: !Panels.hovering || !root.open ? null : root.panel === "launcher" ? launcher : root.panel === "control" ? control : dashboard

            onTypedChanged: {
                if (typed)
                    Panels.hold();
            }

            Timer {
                interval: 350
                running: root.open && Panels.hovering && !Panels.edgeHovered && !pointer.hovered
                onTriggered: Panels.close()
            }

            // The keyboard and the dock keep their own touches. Everything around a panel
            // that was opened by the pointer belongs to the windows.
            mask: Region {
                item: window.hovered
                width: root.open ? window.width : 0
                height: root.open ? window.height - root.bottomInset : 0
            }

            MouseArea {
                anchors.fill: parent
                onClicked: Panels.close()
            }

            Item {
                id: area

                width: parent.width
                height: parent.height - root.bottomInset
                focus: true
                Keys.onEscapePressed: Panels.close()

                HoverHandler {
                    id: pointer
                }

                Loader {
                    id: launcher

                    active: root.panel === "launcher" && !Daemon.tablet
                    x: (parent.width - width) / 2
                    y: parent.height - height * window.progress

                    sourceComponent: Launcher {}
                }

                Loader {
                    active: root.panel === "launcher" && Daemon.tablet
                    anchors {
                        fill: parent
                        topMargin: root.topInset
                        leftMargin: Daemon.frameThickness
                        rightMargin: Daemon.frameThickness
                        bottomMargin: root.bottomInset > 0 ? 0 : Daemon.frameThickness
                    }
                    opacity: window.progress
                    scale: 0.96 + 0.04 * window.progress

                    sourceComponent: TabletLauncher {}
                }

                Loader {
                    active: root.panel === "overview"
                    focus: active
                    anchors {
                        fill: parent
                        topMargin: root.topInset
                        leftMargin: Daemon.frameThickness
                        rightMargin: Daemon.frameThickness
                        bottomMargin: root.bottomInset > 0 ? 0 : Daemon.frameThickness
                    }
                    opacity: window.progress
                    scale: 1.06 - 0.06 * window.progress

                    sourceComponent: Overview {
                        screen: root.screen
                    }
                }

                Loader {
                    active: root.panel === "pen"
                    focus: active
                    x: (parent.width - width) / 2
                    y: parent.height - height * window.progress

                    sourceComponent: PenMenu {}
                }

                Loader {
                    active: root.panel === "power"
                    focus: active
                    x: (parent.width - width) / 2
                    y: parent.height - height * window.progress

                    sourceComponent: PowerMenu {}
                }

                Loader {
                    id: dashboard

                    active: root.panel === "dashboard"
                    focus: active
                    x: (parent.width - width) / 2
                    y: -height * (1 - window.progress)

                    sourceComponent: Dashboard {
                        width: Math.min(Theme.dashboardWidth, area.width - 2 * (Daemon.frameThickness + Daemon.frameRounding))
                        topInset: root.topInset
                        room: area.height - Daemon.frameThickness - Theme.blockGap
                    }
                }

                Loader {
                    id: control

                    active: root.panel === "control"
                    x: parent.width - width * window.progress
                    width: Math.min(470, parent.width)
                    height: parent.height

                    sourceComponent: ControlCenter {}
                }
            }
        }
    }
}
