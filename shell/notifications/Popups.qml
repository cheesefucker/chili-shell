import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// New notifications, in a panel that grows out of the top right corner.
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
                    duration: root.open ? Theme.durationLong : Theme.durationShort
                }
            }

            screen: root.screen
            anchors {
                top: true
                right: true
            }
            exclusionMode: ExclusionMode.Ignore
            implicitWidth: Math.min(440, screen.width) + Daemon.frameRounding
            implicitHeight: screen.height
            color: "transparent"
            mask: Region {
                item: panel
            }
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-notifications"
            // For replies.
            WlrLayershell.keyboardFocus: Notifications.popups.some(n => n.hasInlineReply) ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

            Rectangle {
                id: panel

                x: parent.width - width * window.progress
                width: parent.width - Daemon.frameRounding
                height: root.topInset + column.implicitHeight + 16
                bottomLeftRadius: 32
                color: Theme.surface

                Behavior on height {
                    Motion {}
                }

                Fillet {
                    x: -width
                    y: root.topInset
                    rotation: 270
                }

                Fillet {
                    x: parent.width - Daemon.frameThickness - width
                    y: parent.height
                    rotation: 270
                }

                Column {
                    id: column

                    x: 14
                    y: root.topInset
                    width: parent.width - 14 - Math.max(10, Daemon.frameThickness)
                    spacing: 8

                    Repeater {
                        model: ScriptModel {
                            values: Notifications.popups
                        }

                        NotificationCard {
                            id: card

                            required property var modelData
                            readonly property real lifetime: Notifications.lifetime(modelData)

                            notification: modelData
                            width: column.width

                            Timer {
                                interval: card.lifetime * 1000
                                running: card.lifetime > 0 && !card.hovered
                                onTriggered: Notifications.hide(card.modelData)
                            }
                        }
                    }
                }
            }
        }
    }
}
