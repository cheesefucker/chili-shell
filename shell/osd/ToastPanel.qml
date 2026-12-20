import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// Toasts. Each one jumps into the bottom right corner by itself.
Scope {
    id: root

    required property ShellScreen screen
    required property bool focused
    required property real bottomInset
    signal hit(real at)
    readonly property bool open: Toasts.list.length > 0 && focused && !Session.locked
    property bool loaded: false

    onOpenChanged: {
        if (open)
            loaded = true;
    }

    // Leaves time for the last block to slide away.
    Timer {
        interval: 900
        running: root.loaded && !root.open
        onTriggered: root.loaded = false
    }

    LazyLoader {
        active: root.loaded

        PanelWindow {
            id: window

            screen: root.screen
            anchors {
                right: true
                bottom: true
            }
            exclusionMode: ExclusionMode.Ignore
            implicitWidth: Math.min(500, screen.width - 2 * Daemon.frameThickness)
            implicitHeight: Math.min(root.bottomInset + 440, screen.height)
            color: "transparent"
            // Never in the way of a click.
            mask: Region {}
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-toasts"

            ListView {
                width: parent.width - Daemon.frameThickness - 24
                height: parent.height - root.bottomInset - 24
                spacing: 10
                interactive: false
                // New ones go on top, and the others stay where they are.
                verticalLayoutDirection: ListView.BottomToTop
                model: ScriptModel {
                    values: root.open ? Toasts.list : []
                    objectProp: "key"
                }
                displaced: Transition {
                    Motion {
                        property: "y"
                    }
                }

                delegate: Flyer {
                    id: block

                    required property var modelData
                    property var toast: modelData

                    width: ListView.view.width
                    height: row.implicitHeight + 16
                    bodyWidth: Math.ceil(row.implicitWidth / 2) * 2 + 20
                    onLanded: root.hit(root.screen.height - root.bottomInset - 60)

                    // The same toast may get a new text.
                    Connections {
                        target: Toasts

                        function onListChanged(): void {
                            block.toast = Toasts.list.find(toast => toast.key === block.toast.key) ?? block.toast;
                        }
                    }

                    Surface {
                        anchors.fill: parent
                    }

                    ToastRow {
                        id: row

                        x: 10
                        y: 8
                        toast: block.toast
                        room: window.width - 90
                    }
                }
            }
        }
    }
}
