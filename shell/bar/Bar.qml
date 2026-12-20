import QtQuick
import Quickshell
import Quickshell.Services.SystemTray
import qs.components
import qs.effects
import qs.services

// The left bar: the logo, workspaces, the tray that unfolds, connections and the clock.
Item {
    id: root

    required property ShellScreen screen
    required property TrayMenu menu
    // It is on the screen at all.
    required property bool shown
    property bool unfolded: false

    // What the pointer is on.
    property Item pointed: null
    property real at: 0

    // The icons of the tray get smaller when there is little room.
    readonly property real unit: Math.max(0.6, Math.min(1, (height - 28 - logo.height - 12 - spaces.room - clock.height - 16 - 3 * 32) / Math.max(1, 32 * SystemTray.items.values.length)))

    width: Theme.barWidth

    onShownChanged: {
        if (!shown)
            unfolded = false;
    }

    HoverHandler {
        id: hover

        // Stays at the last place when the pointer leaves.
        onPointChanged: {
            if (hovered)
                root.at = point.position.y;
        }
    }

    Column {
        y: 12
        spacing: 8

        BarItem {
            id: logo

            bar: root
            tip: "Launcher"
            height: 36
            onClicked: button => {
                if (button === Qt.LeftButton)
                    Panels.toggle("launcher");
                else
                    Panels.tidy();
            }

            Icon {
                anchors.centerIn: parent
                anchors.horizontalCenterOffset: logo.lean
                text: "arch"
                color: logo.hovered ? Theme.text : Theme.error
            }
        }

        Workspaces {
            id: spaces

            bar: root
            screen: root.screen
        }
    }

    Column {
        anchors {
            bottom: clock.top
            bottomMargin: 8
        }

        // The icons come up from behind the arrow.
        Item {
            width: Theme.barWidth
            height: Math.round(tray.height * Math.max(0, unfold.value) / 2) * 2
            clip: true

            Spring {
                id: unfold

                target: root.unfolded ? 1 : 0
                stiffness: 260
                damping: 26
            }

            Column {
                id: tray

                anchors.bottom: parent.bottom

                HoverHandler {
                    onHoveredChanged: root.menu.trayHovered = hovered
                }

                Repeater {
                    model: SystemTray.items

                    TrayItem {
                        bar: root
                        menu: root.menu
                        height: 32 * root.unit
                    }
                }
            }
        }

        Small {
            visible: SystemTray.items.values.length > 0
            icon: root.unfolded ? "expand_more" : "expand_less"
            tip: root.unfolded ? "Hide the tray" : "Tray"
            onClicked: root.unfolded = !root.unfolded
        }

        Small {
            icon: SystemStatus.networkIcon
            tip: SystemStatus.networkName || "Not connected"
            onClicked: Panels.part("wifi")
        }

        Small {
            visible: SystemStatus.hasBluetooth
            icon: SystemStatus.bluetoothIcon
            tip: "Bluetooth"
            onClicked: Panels.part("bluetooth")
        }
    }

    BarItem {
        id: clock

        readonly property bool open: Panels.partOpen("clock")

        bar: root
        anchors {
            bottom: parent.bottom
            bottomMargin: 14
        }
        height: 52
        tip: Time.fullDate
        onClicked: Panels.part("clock")

        Rectangle {
            anchors.centerIn: parent
            anchors.horizontalCenterOffset: clock.lean
            width: 44
            height: parent.height
            radius: Theme.radius
            color: Theme.hover
            visible: clock.open
        }

        Label {
            x: clock.lean
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            y: 6
            text: Time.hours
        }

        Label {
            x: clock.lean
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            y: 26
            text: Time.minutes
            color: Theme.accent
        }
    }

    component Small: BarItem {
        id: small

        property string icon

        bar: root
        height: 32

        Icon {
            anchors.centerIn: parent
            anchors.horizontalCenterOffset: small.lean
            text: small.icon
            color: small.hovered ? Theme.text : Theme.textDim
        }
    }
}
