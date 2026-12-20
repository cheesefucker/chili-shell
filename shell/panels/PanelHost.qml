import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.effects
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
    required property Item border

    readonly property bool open: Panels.open !== "" && Panels.screen === screen.name
    readonly property bool pulling: Panels.pulled !== "" && Panels.groups[Panels.pulled] === undefined && Panels.pulledScreen === screen.name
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

            readonly property real progress: Math.max(0, spring.value)
            readonly property real clear: Math.min(1, progress)
            // Between a popup and the edge of the screen.
            readonly property real gap: 24 + (root.bottomInset > 0 ? 0 : Daemon.frameThickness)

            Spring {
                id: spring

                property bool born: false

                target: !born ? 0 : root.pulling ? Panels.pull : root.open ? 1 : 0
                stiffness: root.pulling ? 600 : root.open ? 190 : 300
                damping: root.pulling ? 40 : root.open ? 18 : 34
                precision: 0.002
                Component.onCompleted: born = true
                onTargetChanged: {
                    if (born && !root.pulling && root.panel !== "overview")
                        root.border.hit("bottom", root.screen.width / 2, target > 0 ? 1100 : -700);
                }
                onRunningChanged: {
                    if (!running && value === 0 && !root.open && !root.pulling)
                        root.loaded = false;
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
            WlrLayershell.keyboardFocus: !root.open ? WlrKeyboardFocus.None : WlrKeyboardFocus.Exclusive

            // Something was typed, so the panel is in use even without the pointer.
            readonly property bool typed: (area.Window.activeFocusItem?.text ?? "") !== ""
            readonly property Item hovered: !Panels.hovering || !root.open ? null : launcher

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
                    y: parent.height + 30 - (height + 30 + window.gap) * window.progress
                    scale: 0.8 + 0.2 * window.progress
                    transformOrigin: Item.Bottom

                    sourceComponent: Launcher {}
                }

                Loader {
                    active: root.panel === "launcher" && Daemon.tablet
                    focus: active
                    anchors {
                        fill: parent
                        topMargin: root.topInset
                        leftMargin: Daemon.frameThickness
                        rightMargin: Daemon.frameThickness
                        bottomMargin: root.bottomInset > 0 ? 0 : Daemon.frameThickness
                    }
                    opacity: window.clear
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
                    opacity: window.clear
                    scale: 1.06 - 0.06 * window.progress

                    sourceComponent: Overview {
                        screen: root.screen
                    }
                }

                Loader {
                    active: root.panel === "pen"
                    focus: active
                    x: (parent.width - width) / 2
                    y: parent.height + 30 - (height + 30 + window.gap) * window.progress
                    scale: 0.8 + 0.2 * window.progress
                    transformOrigin: Item.Bottom

                    sourceComponent: PenMenu {}
                }

                Loader {
                    active: root.panel === "power"
                    focus: active
                    x: (parent.width - width) / 2
                    y: parent.height + 30 - (height + 30 + window.gap) * window.progress
                    scale: 0.8 + 0.2 * window.progress
                    transformOrigin: Item.Bottom

                    sourceComponent: PowerMenu {}
                }
            }
        }
    }
}
