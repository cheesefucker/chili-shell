import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// New notifications. Each one jumps out of the right edge by itself.
Scope {
    id: root

    required property ShellScreen screen
    required property bool focused
    required property real topInset
    readonly property bool open: focused && Notifications.popups.length > 0 && !Panels.partOpen("news") && !Session.locked
    // The column of popups is in their place.
    readonly property bool crowded: Panels.partsScreen === screen.name && Panels.parts.some(part => Panels.groups.control.includes(part))
    property bool loaded: false

    onOpenChanged: {
        if (open)
            loaded = true;
    }
    Component.onCompleted: loaded = open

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

            readonly property real blockWidth: Math.min(400, screen.width - 48)

            screen: root.screen
            anchors {
                top: true
                right: true
            }
            exclusionMode: ExclusionMode.Ignore
            // Room for a card that is swiped to the left.
            implicitWidth: Math.min(screen.width, blockWidth * 2.2 + 60)
            margins.right: root.crowded ? Math.min(416, screen.width - implicitWidth) : 0
            implicitHeight: screen.height
            color: "transparent"
            mask: Region {
                item: touchable

                // The hand goes on outside of the card.
                Region {
                    width: hold.active ? window.width : 0
                    height: window.height
                }
            }
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-notifications"
            // For replies.
            WlrLayershell.keyboardFocus: Notifications.popups.some(n => n.hasInlineReply) ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

            Item {
                id: touchable

                x: window.width - 24 - Daemon.frameThickness - width
                y: list.y
                width: window.blockWidth
                height: root.open ? Math.min(list.contentHeight, list.height) : 0
            }

            ListView {
                id: list

                y: root.topInset + 34
                width: parent.width - 24 - Daemon.frameThickness
                height: parent.height - y
                spacing: 10
                interactive: false
                model: ScriptModel {
                    values: root.open ? Notifications.popups : []
                }

                delegate: NotificationCard {
                    id: card

                    required property var modelData
                    readonly property real lifetime: Notifications.lifetime(modelData)

                    notification: modelData
                    width: ListView.view.width
                    bodyWidth: window.blockWidth

                    // A closed notification keeps its text while it flies away.
                    RetainableLock {
                        object: card.modelData
                        locked: true
                    }

                    Timer {
                        interval: card.lifetime * 1000
                        running: card.lifetime > 0 && !card.hovered && !card.held && !card.leaving
                        onTriggered: Notifications.hide(card.modelData)
                    }
                }
            }

            // Over the cards, to know of every press. It only looks.
            Item {
                anchors.fill: parent

                PointHandler {
                    id: hold
                }
            }
        }
    }
}
