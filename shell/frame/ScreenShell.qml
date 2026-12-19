import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.bar
import qs.components
import qs.services
import qs.tablet

Scope {
    id: root

    required property ShellScreen modelData
    readonly property int thickness: Daemon.frameThickness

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
        exclusiveZone: Daemon.tablet && dock.visible ? Theme.dockHeight : root.thickness
    }

    PanelWindow {
        id: window

        readonly property bool barOpen: !Daemon.tablet && (Daemon.barVisible || edge.revealed)
        property real leftInset: barOpen ? Theme.barWidth : root.thickness
        property real topInset: Daemon.tablet ? Theme.statusHeight : root.thickness

        Behavior on leftInset {
            Motion {}
        }
        Behavior on topInset {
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

        Border {
            anchors.fill: parent
            leftInset: window.leftInset
            topInset: window.topInset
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
            y: parent.height - (Daemon.tablet ? height : 0)

            Behavior on y {
                Motion {}
            }
        }
    }
}
