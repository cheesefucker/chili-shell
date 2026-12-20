import QtQuick
import Quickshell
import Quickshell.Services.SystemTray
import Quickshell.Services.UPower
import qs.components
import qs.effects
import qs.services

// The left bar is made of islands: workspaces, the tray that unfolds, the state of the system and the clock.
Item {
    id: root

    required property ShellScreen screen
    required property TrayMenu menu
    // It is on the screen at all.
    required property bool shown
    property bool unfolded: false

    // The button of the overview reaches this far down from the top of the screen.
    readonly property real corner: upper.y + glance.height
    readonly property bool cornerTaken: overview.hovered

    // The icons of the tray get smaller when there is little room.
    readonly property real unit: Math.max(0.6, Math.min(1, (height - 168 - glance.height - upper.spacing - spaces.room - power.height - system.height - clock.height) / Math.max(1, 36 * SystemTray.items.values.length)))

    width: Theme.barWidth

    onShownChanged: {
        if (!shown)
            unfolded = false;
    }

    Column {
        id: upper

        y: 20
        spacing: 12

        Item {
            id: glance

            width: Theme.barWidth
            height: 44

            Surface {
                x: 10
                width: 52
                height: parent.height
                corner: Theme.corner
                quiet: true
            }

            Small {
                id: overview

                y: 4
                // Up to the top of the screen.
                above: upper.y + y
                icon: "select_window"
                lit: Panels.open === "overview"
                onClicked: Panels.toggle("overview")
            }
        }

        Workspaces {
            id: spaces

            bar: root
            screen: root.screen
        }
    }

    // A quiet island takes the rest of the room: it lies low, with a thin dim edge.
    Surface {
        readonly property real from: upper.y + upper.height + 12

        x: 10
        y: Math.round(from / 2) * 2
        width: 52
        height: Math.max(0, Math.round((lower.y - 12 - from) / 2) * 2)
        visible: height > 36
        corner: Theme.corner
        quiet: true
        raised: false
    }

    Surface {
        x: 10
        y: lower.y
        width: 52
        height: lower.height
        visible: height > 0
        corner: Theme.corner
        quiet: true
    }

    Column {
        id: lower

        anchors {
            bottom: power.top
            bottomMargin: height > 0 ? 12 : 0
        }

        // The tray unfolds under the pointer and folds a little after it has gone.
        HoverHandler {
            id: trayHover
        }

        Timer {
            interval: 500
            running: root.unfolded && !trayHover.hovered && !root.menu.shown
            onTriggered: root.unfolded = false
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
            onHoveredChanged: {
                if (hovered)
                    root.unfolded = true;
            }
            onClicked: root.unfolded = !root.unfolded
        }
    }

    Surface {
        x: 10
        y: power.y
        width: 52
        height: power.height
        corner: Theme.corner
        quiet: true
    }

    // Saver, normal and turbo.
    Column {
        id: power

        anchors {
            bottom: system.top
            bottomMargin: 12
        }
        topPadding: 4
        bottomPadding: 4

        Small {
            icon: "energy_savings_leaf"
            lit: PowerProfiles.profile === PowerProfile.PowerSaver
            onClicked: PowerProfiles.profile = PowerProfile.PowerSaver
        }

        Small {
            icon: "speed"
            lit: PowerProfiles.profile === PowerProfile.Balanced
            onClicked: PowerProfiles.profile = PowerProfile.Balanced
        }

        Small {
            visible: PowerProfiles.hasPerformanceProfile
            icon: "bolt"
            lit: PowerProfiles.profile === PowerProfile.Performance
            onClicked: PowerProfiles.profile = PowerProfile.Performance
        }
    }

    Surface {
        x: 10
        y: system.y
        width: 52
        height: system.height
        corner: Theme.corner
        quiet: true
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
            onClicked: KeyboardLayout.next()
        }

        Small {
            icon: SystemStatus.networkIcon
            lit: Panels.partOpen("wifi")
            onClicked: Panels.call("wifi", middle)
        }

        Small {
            visible: SystemStatus.hasBluetooth
            icon: SystemStatus.bluetoothIcon
            lit: Panels.partOpen("bluetooth")
            onClicked: Panels.call("bluetooth", middle)
        }

        Small {
            visible: SystemStatus.hasBattery
            height: 48
            icon: SystemStatus.batteryIcon
            note: `${SystemStatus.batteryPercent}`
            tone: SystemStatus.batteryLow ? Theme.error : Theme.dull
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
        onClicked: button => {
            if (button === Qt.LeftButton)
                Panels.call("clock", clock.middle);
            else
                Panels.tidy();
        }

        Surface {
            x: 10 + clock.lean
            width: 52
            height: parent.height
            corner: Theme.corner
            quiet: true
            bright: clock.hovered || Panels.partOpen("clock")
        }

        Digits {
            x: 18 + clock.lean
            y: 6
            height: 40
            size: 32
            echoes: false
            text: Time.hours
        }

        Digits {
            x: 18 + clock.lean
            y: 46
            height: 40
            size: 32
            echoes: false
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
