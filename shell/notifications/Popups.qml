import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// New notifications. Each one is a block of its own that hangs beside the right border.
Scope {
    id: root

    required property ShellScreen screen
    required property bool focused
    required property real topInset
    readonly property bool open: focused && Notifications.popups.length > 0 && Panels.open !== "control" && !Session.locked
    property bool loaded: false

    onOpenChanged: {
        if (open)
            loaded = true;
    }
    Component.onCompleted: loaded = open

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

            readonly property real blockWidth: Math.min(410, screen.width - 2 * (Daemon.frameThickness + Theme.blockGap))

            screen: root.screen
            anchors {
                top: true
                right: true
            }
            exclusionMode: ExclusionMode.Ignore
            implicitWidth: blockWidth + 2 * Theme.blockGap + Daemon.frameThickness
            implicitHeight: screen.height
            color: "transparent"
            mask: Region {
                item: touchable
            }
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-notifications"
            // For replies.
            WlrLayershell.keyboardFocus: Notifications.popups.some(n => n.hasInlineReply) ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

            Item {
                id: touchable

                x: Theme.blockGap
                y: list.y
                width: window.blockWidth
                height: root.open ? Math.min(list.contentHeight, list.height) : 0
            }

            ListView {
                id: list

                y: root.topInset + Theme.blockGap
                width: parent.width
                height: parent.height - y
                spacing: 10
                interactive: false
                model: ScriptModel {
                    values: root.open ? Notifications.popups : []
                }
                displaced: Transition {
                    Motion {
                        property: "y"
                    }
                }

                delegate: EdgeBlock {
                    id: block

                    required property var modelData
                    readonly property real lifetime: Notifications.lifetime(modelData)

                    width: ListView.view.width
                    height: card.implicitHeight
                    blockWidth: window.blockWidth
                    pushed: card.swipe

                    // A closed notification keeps its text while it slides away.
                    RetainableLock {
                        object: block.modelData
                        locked: true
                    }

                    NotificationCard {
                        id: card

                        width: parent.width
                        attached: true
                        notification: block.modelData
                    }

                    Timer {
                        interval: block.lifetime * 1000
                        running: block.lifetime > 0 && !card.hovered && !block.leaving
                        onTriggered: Notifications.hide(block.modelData)
                    }
                }
            }
        }
    }
}
