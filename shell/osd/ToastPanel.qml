import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// Toasts, in a panel that grows out of the top border.
Scope {
    id: root

    required property ShellScreen screen
    required property bool focused
    required property real topInset
    readonly property bool open: Toasts.open && focused && !Session.locked
    property bool loaded: false

    onOpenChanged: {
        if (open)
            loaded = true;
    }

    LazyLoader {
        active: root.loaded

        PanelWindow {
            id: window

            property real progress: 0

            Component.onCompleted: progress = Qt.binding(() => root.open ? 1 : 0)
            onProgressChanged: {
                if (progress === 0 && !root.open)
                    root.loaded = false;
            }

            Behavior on progress {
                Motion {
                    duration: 300
                }
            }

            screen: root.screen
            anchors.top: true
            exclusionMode: ExclusionMode.Ignore
            implicitWidth: Math.min(460, screen.width)
            implicitHeight: root.topInset + 240
            color: "transparent"
            // Never in the way of a click.
            mask: Region {}
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-toasts"

            Rectangle {
                id: panel

                anchors.horizontalCenter: parent.horizontalCenter
                y: (root.topInset - Daemon.frameRounding - height) * (1 - window.progress)
                width: Math.min(column.implicitWidth + 32, parent.width - 2 * Daemon.frameRounding)
                height: root.topInset + column.implicitHeight + 12
                bottomLeftRadius: 28
                bottomRightRadius: 28
                color: Theme.surface

                Behavior on width {
                    Motion {
                        duration: Theme.durationShort
                    }
                }
                Behavior on height {
                    Motion {
                        duration: Theme.durationShort
                    }
                }

                Fillet {
                    x: -width
                    y: root.topInset - panel.y
                    visible: window.progress > 0.5
                    rotation: 270
                }

                Fillet {
                    x: parent.width
                    y: root.topInset - panel.y
                    visible: window.progress > 0.5
                    rotation: 180
                }

                Column {
                    id: column

                    anchors.horizontalCenter: parent.horizontalCenter
                    y: root.topInset
                    spacing: 6

                    Repeater {
                        // By number, so that a toast changes in place.
                        model: Toasts.list.length

                        ToastRow {
                            required property int index

                            toast: Toasts.list[index] ?? null
                            room: window.width - 2 * Daemon.frameRounding - 32
                        }
                    }
                }
            }
        }
    }
}
