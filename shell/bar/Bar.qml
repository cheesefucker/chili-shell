import QtQuick
import Quickshell
import Quickshell.Services.SystemTray
import qs.components
import qs.effects
import qs.services

// The left bar: the pepper, workspaces, buttons that are filled with what they stand for,
// the tray, connections and the clock.
Item {
    id: root

    required property ShellScreen screen
    required property TrayMenu menu
    required property Item border
    // It is on the screen at all.
    required property bool shown

    // What the pointer is on.
    property Item pointed: null
    readonly property alias reach: reach.value
    readonly property alias at: at.value

    // The lower part gets smaller when there is little room.
    readonly property real unit: Math.max(0.6, Math.min(1, (height - 28 - logo.height - 12 - spaces.room - clock.height - 16) / lower.wanted))

    width: Theme.barWidth

    function near(y: real): real {
        const far = (y - at.value) / 46;
        return Math.max(0, reach.value) * Math.exp(-far * far);
    }

    function turn(amount: real): void {
        Daemon.send({
            cmd: "brightness",
            percent: Math.max(1, Math.min(100, Daemon.brightness + amount))
        });
    }

    onPointedChanged: {
        if (pointed !== null && pointed !== models && !models.watching)
            return;
        models.watching = pointed === models;
    }

    Spring {
        id: reach

        target: hover.hovered ? 1 : 0
        stiffness: 220
        damping: 20
    }

    Spring {
        id: at

        target: hover.hovered ? hover.point.position.y : value
        stiffness: 320
        damping: 26
        precision: 0.05
    }

    HoverHandler {
        id: hover

        onHoveredChanged: {
            if (hovered && reach.value < 0.05)
                at.jump(point.position.y);
        }
    }

    // Load and the player are looked at while the bar is seen, but not often.
    Binding {
        target: Monitor
        property: "glance"
        value: root.shown
    }

    Timer {
        interval: 5000
        repeat: true
        running: root.shown && (Players.active?.isPlaying ?? false)
        onTriggered: Players.active.positionChanged()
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
                text: "chili"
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
        id: lower

        readonly property int gauges: 5 + (player.visible ? 1 : 0) + (models.visible ? 1 : 0) + (light.visible ? 1 : 0) - (sound.visible ? 0 : 1)
        readonly property int small: SystemTray.items.values.length + (layout.visible ? 1 : 0) + 1 + (bluetooth.visible ? 1 : 0)
        readonly property real wanted: gauges * 44 + small * 32 + (battery.visible ? 44 : 0)

        anchors {
            bottom: clock.top
            bottomMargin: 8
        }

        Big {
            id: calendar

            icon: "calendar_month"
            tip: "Calendar"
            onClicked: Panels.part("calendar")
        }

        Big {
            id: player

            visible: Players.active !== null
            icon: "music_note"
            tip: Players.active?.trackTitle || "Player"
            level: Players.progress
            onClicked: button => button === Qt.MiddleButton ? Players.active.togglePlaying() : Panels.part("player")
            onTurned: step => {
                if (step > 0 ? Players.active.canGoNext : Players.active.canGoPrevious)
                    step > 0 ? Players.active.next() : Players.active.previous();
            }
        }

        Big {
            icon: "memory"
            tip: `Processor ${Monitor.cpu?.percent ?? 0}%`
            level: (Monitor.cpu?.percent ?? 0) / 100
            onClicked: Panels.part("hardware")
        }

        Big {
            id: models

            property bool watching: false

            visible: Tools.llama
            icon: "neurology"
            tip: Llama.loaded?.name ?? "No model loaded"
            level: Llama.loaded !== null && Llama.gpu?.vramTotal ? Llama.gpu.vramUsed / Llama.gpu.vramTotal : 0
            onWatchingChanged: Llama.watchers += watching ? 1 : -1
            onClicked: Panels.part("model")
        }

        Big {
            id: sound

            visible: SystemStatus.sink !== null
            icon: SystemStatus.volumeIcon
            tip: `Volume ${Math.round(SystemStatus.volume * 100)}%`
            level: SystemStatus.muted ? 0 : SystemStatus.volume
            onClicked: button => button === Qt.MiddleButton ? SystemStatus.mute() : Panels.part("sound")
            onTurned: step => SystemStatus.setVolume(SystemStatus.volume + step * 0.03)
        }

        Big {
            id: light

            visible: Daemon.brightness >= 0
            icon: "light_mode"
            tip: `Brightness ${Daemon.brightness}%`
            level: Daemon.brightness / 100
            onClicked: Panels.part("light")
            onTurned: step => root.turn(step * 4)
        }

        Big {
            icon: "tune"
            tip: "Modes"
            onClicked: Panels.part("modes")
        }

        Big {
            id: bell

            icon: Notifications.silent ? "notifications_off" : "notifications"
            tip: Notifications.count > 0 ? `Notifications: ${Notifications.count}` : "No notifications"
            shake: Math.round(ring.value * 3) * 2
            onClicked: button => button === Qt.MiddleButton ? Notifications.silent = !Notifications.silent : Panels.part("news")

            Rectangle {
                x: parent.width / 2 + 10 + bell.lean
                y: parent.height / 2 - 14
                width: 6
                height: 6
                color: Theme.error
                visible: Notifications.count > 0
            }

            Spring {
                id: ring

                stiffness: 260
                damping: 7
            }

            Connections {
                target: Notifications

                function onCountChanged(): void {
                    if (root.shown)
                        ring.kick(14);
                }
            }
        }

        Item {
            width: 1
            height: 8 * root.unit
        }

        Column {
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

        Small {
            id: layout

            visible: KeyboardLayout.layout !== ""
            tip: KeyboardLayout.title

            Label {
                anchors.centerIn: parent
                anchors.horizontalCenterOffset: layout.lean
                text: KeyboardLayout.layout
                color: Theme.textDim
            }
        }

        Small {
            icon: SystemStatus.networkIcon
            tip: SystemStatus.networkName || "Not connected"
            onClicked: Panels.part("wifi")
        }

        Small {
            id: bluetooth

            visible: SystemStatus.hasBluetooth && SystemStatus.bluetoothIcon === "bluetooth_connected"
            icon: "bluetooth_connected"
            tip: "Bluetooth"
            onClicked: Panels.part("bluetooth")
        }

        Gauge {
            id: battery

            bar: root
            visible: SystemStatus.hasBattery
            size: 36 * root.unit
            icon: SystemStatus.batteryIcon
            tone: SystemStatus.batteryLow ? Theme.error : Theme.textDim
            level: SystemStatus.batteryPercent / 100
            tip: `Battery ${SystemStatus.batteryPercent}%`
            onClicked: Panels.part("hardware")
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
            color: Theme.low
            visible: clock.open
        }

        Label {
            x: 18 + clock.lean
            y: 6
            text: Time.hours
        }

        Label {
            x: 18 + clock.lean
            y: 26
            text: Time.minutes
            color: Theme.accent
        }
    }

    component Big: Gauge {
        bar: root
        size: 40 * root.unit
        height: 44 * root.unit
        active: Panels.partOpen(icon === "calendar_month" ? "calendar" : icon === "music_note" ? "player" : icon === "memory" ? "hardware" : icon === "neurology" ? "model" : icon === "light_mode" ? "light" : icon === "tune" ? "modes" : icon.startsWith("notifications") ? "news" : "sound")
    }

    component Small: BarItem {
        id: small

        property string icon

        bar: root
        height: 32 * root.unit

        Icon {
            anchors.centerIn: parent
            anchors.horizontalCenterOffset: small.lean
            text: small.icon
            color: small.hovered ? Theme.text : Theme.textDim
        }
    }
}
