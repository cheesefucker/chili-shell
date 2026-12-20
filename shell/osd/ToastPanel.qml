import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// Toasts. Each one is a block of its own that hangs in the bottom right corner.
Scope {
    id: root

    required property ShellScreen screen
    required property bool focused
    required property real bottomInset
    readonly property bool open: Toasts.list.length > 0 && focused && !Session.locked
    property bool loaded: false

    onOpenChanged: {
        if (open)
            loaded = true;
    }

    // Leaves time for the last block to slide away.
    Timer {
        interval: 600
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
            implicitWidth: Math.min(430, screen.width - 2 * Daemon.frameThickness)
            implicitHeight: Math.min(root.bottomInset + 440, screen.height)
            color: "transparent"
            // Never in the way of a click.
            mask: Region {}
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-toasts"

            ListView {
                width: parent.width
                height: parent.height - root.bottomInset - Theme.blockGap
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

                delegate: EdgeBlock {
                    id: block

                    required property var modelData
                    property var toast: modelData

                    width: ListView.view.width
                    height: row.implicitHeight + 24
                    blockWidth: row.implicitWidth + 24

                    // The same toast may get a new text.
                    Connections {
                        target: Toasts

                        function onListChanged(): void {
                            block.toast = Toasts.list.find(toast => toast.key === block.toast.key) ?? block.toast;
                        }
                    }

                    ToastRow {
                        id: row

                        x: 12
                        y: 12
                        toast: block.toast
                        room: window.width - 24 - 2 * Theme.blockGap - Daemon.frameThickness
                    }
                }
            }
        }
    }
}
