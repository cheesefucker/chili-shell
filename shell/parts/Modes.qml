import QtQuick
import Quickshell.Bluetooth
import Quickshell.Networking
import Quickshell.Services.UPower
import qs.components
import qs.effects
import qs.services

// Switches of the system, and of the screen that it is drawn on.
Part {
    id: root

    readonly property int profile: PowerProfiles.profile
    readonly property var list: ({
            wifi: {
                icon: Networking.wifiEnabled ? "wifi" : "wifi_off",
                title: "Wi-Fi",
                active: Networking.wifiEnabled,
                run: () => Networking.wifiEnabled = !Networking.wifiEnabled,
                page: "wifi"
            },
            bluetooth: {
                icon: SystemStatus.bluetoothIcon,
                title: "BT",
                active: Bluetooth.defaultAdapter?.enabled ?? false,
                run: () => Bluetooth.defaultAdapter.enabled = !Bluetooth.defaultAdapter.enabled,
                page: "bluetooth"
            },
            silent: {
                icon: Notifications.silent ? "notifications_off" : "notifications",
                title: "Silent",
                active: Notifications.silent,
                run: () => Notifications.silent = !Notifications.silent
            },
            night: {
                icon: "bedtime",
                title: "Night",
                active: NightLight.active,
                run: () => NightLight.active = !NightLight.active
            },
            awake: {
                icon: "coffee",
                title: "Awake",
                active: Session.awake,
                run: () => Session.awake = !Session.awake
            },
            rotation: {
                icon: "screen_rotation",
                title: "Rotate",
                active: !Daemon.rotationLocked,
                run: () => Daemon.send({
                        cmd: "rotate",
                        rotate: Daemon.rotationLocked ? "auto" : "lock"
                    })
            },
            tablet: {
                icon: "tablet",
                title: Daemon.modeForced ? "Tablet!" : "Tablet",
                active: Daemon.tablet,
                run: () => Daemon.send({
                        cmd: "mode",
                        mode: Daemon.modeForced ? "auto" : "toggle"
                    })
            },
            keyboard: {
                icon: "keyboard",
                title: "Keys",
                active: Daemon.keyboardVisible,
                run: () => Daemon.send({
                        cmd: "keyboard",
                        keyboard: "toggle"
                    })
            },
            power: {
                icon: profile === PowerProfile.PowerSaver ? "energy_savings_leaf" : profile === PowerProfile.Performance ? "bolt" : "speed",
                title: profile === PowerProfile.PowerSaver ? "Saver" : profile === PowerProfile.Performance ? "Turbo" : "Normal",
                active: profile !== PowerProfile.Balanced,
                run: () => {
                    const order = [PowerProfile.Balanced, PowerProfile.PowerSaver];
                    if (PowerProfiles.hasPerformanceProfile)
                        order.push(PowerProfile.Performance);
                    PowerProfiles.profile = order[(order.indexOf(profile) + 1) % order.length];
                }
            },
            models: {
                icon: "neurology",
                title: "Models",
                active: Panels.partOpen("models"),
                run: () => Panels.part("models"),
                page: "models"
            },
            screenshot: {
                icon: "screenshot_region",
                title: "Shot",
                active: false,
                run: () => Screenshot.take("region")
            },
            recording: {
                icon: Recorder.active ? "stop_circle" : "screen_record",
                title: "Record",
                active: Recorder.active,
                alarm: true,
                run: () => {
                    if (!Recorder.active)
                        Panels.close();
                    Recorder.toggle();
                }
            },
            phosphor: {
                icon: "palette",
                title: Look.tube.name,
                active: false,
                run: () => Look.next(),
                page: Panels.exists("wallpapers") ? "wallpapers" : undefined
            },
            crt: {
                icon: "crt",
                title: "CRT",
                active: Look.crt,
                run: () => Look.toggle("crt")
            },
            glitches: {
                icon: "glitch",
                title: "Glitch",
                active: Look.glitches,
                run: () => Look.toggle("glitches")
            },
            vision: {
                icon: "vision",
                title: "Vision",
                active: Look.vision,
                run: () => Look.toggle("vision")
            }
        })

    title: "Modes"

    // In the head, next to the cross.
    Row {
        x: parent.width - width - 32
        y: -25

        IconButton {
            id: wallpapers

            size: 24
            width: 28
            ink: hovered ? Theme.text : Theme.surface
            visible: Panels.exists("wallpapers")
            icon: "image"
            active: Panels.partOpen("wallpapers")
            onClicked: Panels.part("wallpapers")
        }

        IconButton {
            size: 24
            width: 28
            ink: hovered ? Theme.text : Theme.surface
            icon: "lock"
            onClicked: Session.lock()
        }

        IconButton {
            size: 24
            width: 28
            ink: hovered ? Theme.text : Theme.surface
            icon: "power_settings_new"
            onClicked: Panels.show("power")
        }
    }

    Grid {
        id: grid

        x: 8
        y: 8
        width: parent.width - 16
        columns: 4
        spacing: 4

        Repeater {
            model: Panels.modes

            Tile {
                required property string modelData
                readonly property var mode: root.list[modelData]

                width: Math.floor((grid.width - 12) / 4)
                height: 56
                icon: mode.icon
                title: mode.title
                active: mode.active
                paged: mode.page !== undefined
                pulsing: mode.alarm === true && active
                tone: mode.alarm ? Theme.error : Theme.pick
                onClicked: {
                    root.waves?.tear(0.5);
                    mode.run();
                }
                onOpened: Panels.part(mode.page)
            }
        }
    }
}
