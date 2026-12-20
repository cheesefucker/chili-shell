import QtQuick
import Quickshell
import Quickshell.Services.SystemTray
import qs.components
import qs.effects
import qs.services

// The left bar is made of islands: the logo, workspaces, the tray that unfolds, the state of the system and the clock.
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
    readonly property real unit: Math.max(0.6, Math.min(1, (height - 168 - logo.height - spaces.room - system.height - clock.height) / Math.max(1, 36 * SystemTray.items.values.length)))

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
        id: upper

        y: 20
        spacing: 12

        BarItem {
            id: logo

            bar: root
            tip: "Launcher"
            height: 52
            onClicked: button => {
                if (button === Qt.LeftButton)
                    Panels.toggle("launcher");
                else
                    Panels.tidy();
            }

            Surface {
                x: 10 + logo.lean
                width: 52
                height: 52
                corner: 14
                bright: logo.hovered
            }

            Icon {
                anchors.centerIn: parent
                anchors.horizontalCenterOffset: logo.lean
                text: "arch"
                font.pixelSize: 28
                color: logo.hovered ? Theme.text : Theme.accent
            }
        }

        Workspaces {
            id: spaces

            bar: root
            screen: root.screen
        }
    }

    // The beams float in the middle of what is left.
    Surface {
        id: beams

        readonly property real from: upper.y + upper.height + 12
        readonly property real room: lower.y - 12 - from

        x: 10
        y: Math.round((from + (room - height) / 2) / 2) * 2
        width: 52
        height: Math.max(0, Math.round(Math.min(220, room) / 2) * 2)
        corner: 14
        visible: height > 90

        Marks {
            readonly property real time: Look.time
            readonly property real touch: root.at - beams.y - y
            readonly property real near: near_.value

            y: 6
            width: parent.width
            height: Math.max(0, parent.height - 12)
            shader: "spine"

            Spring {
                id: near_

                target: hover.hovered ? 1 : 0
                stiffness: 260
                damping: 30
            }
        }
    }

    Surface {
        x: 10
        y: lower.y
        width: 52
        height: lower.height
        visible: height > 0
        corner: 14
    }

    Column {
        id: lower

        anchors {
            bottom: system.top
            bottomMargin: height > 0 ? 12 : 0
        }

        // The icons come up from behind the arrow.
        Item {
            x: -10
            width: Theme.barWidth + 10
            height: Math.round((tray.height + 6) * Math.max(0, unfold.value) / 2) * 2
            clip: true

            Spring {
                id: unfold

                target: root.unfolded ? 1 : 0
                stiffness: 260
                damping: 26
            }

            Column {
                id: tray

                x: 10
                anchors.bottom: parent.bottom

                HoverHandler {
                    onHoveredChanged: root.menu.trayHovered = hovered
                }

                Repeater {
                    model: SystemTray.items

                    TrayItem {
                        bar: root
                        menu: root.menu
                        height: 36 * root.unit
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
    }

    Surface {
        x: 10
        y: system.y
        width: 52
        height: system.height
        corner: 14
    }

    Column {
        id: system

        anchors {
            bottom: clock.top
            bottomMargin: 12
        }
        topPadding: 4
        bottomPadding: 4

        Small {
            visible: KeyboardLayout.several
            note: KeyboardLayout.layout
            tip: KeyboardLayout.title
            onClicked: KeyboardLayout.next()
        }

        Small {
            icon: SystemStatus.networkIcon
            tip: SystemStatus.networkName || "Not connected"
            lit: Panels.partOpen("wifi")
            onClicked: Panels.call("wifi", middle)
        }

        Small {
            visible: SystemStatus.hasBluetooth
            icon: SystemStatus.bluetoothIcon
            tip: "Bluetooth"
            lit: Panels.partOpen("bluetooth")
            onClicked: Panels.call("bluetooth", middle)
        }

        Small {
            visible: SystemStatus.hasBattery
            height: 48
            icon: SystemStatus.batteryIcon
            note: `${SystemStatus.batteryPercent}`
            tone: SystemStatus.batteryLow ? Theme.error : Theme.dull
            tip: SystemStatus.charging ? `Battery ${SystemStatus.batteryPercent}%, plugged in` : `Battery ${SystemStatus.batteryPercent}%`
            lit: Panels.partOpen("modes")
            onClicked: Panels.call("modes", middle)
        }
    }

    BarItem {
        id: clock

        bar: root
        anchors {
            bottom: parent.bottom
            bottomMargin: 20
        }
        height: 92
        tip: Time.fullDate
        onClicked: Panels.call("clock", clock.middle)

        Surface {
            x: 10 + clock.lean
            width: 52
            height: parent.height
            corner: 14
            bright: clock.hovered || Panels.partOpen("clock")
        }

        Digits {
            x: 18 + clock.lean
            y: 6
            height: 40
            size: 32
            text: Time.hours
        }

        Digits {
            x: 18 + clock.lean
            y: 46
            height: 40
            size: 32
            tone: Theme.accent
            text: Time.minutes
        }
    }

    component Small: BarItem {
        id: small

        property string icon
        // Letters under the icon, or instead of it.
        property string note
        property bool lit: false
        property color tone: Theme.dull
        readonly property color ink: hovered || lit ? Theme.text : tone

        bar: root
        height: 36

        Charge {
            x: 14 + small.lean
            y: 2
            width: 44
            height: parent.height - 4
            visible: small.lit
        }

        Rectangle {
            x: 14 + small.lean
            y: 2
            width: 44
            height: parent.height - 4
            radius: Theme.radius
            color: Theme.hover
            visible: small.hovered && !small.lit
        }

        Column {
            anchors.centerIn: parent
            anchors.horizontalCenterOffset: small.lean

            Icon {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: small.icon !== ""
                text: small.icon
                font.pixelSize: 22
                color: small.ink
            }

            Words {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: small.note !== ""
                text: small.note
                font.pixelSize: small.icon !== "" ? 12 : 16
                color: small.ink
            }
        }
    }
}
