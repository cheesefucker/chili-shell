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

    Grid {
        id: grid

        x: 12
        y: 12
        width: parent.width - 24
        columns: 4
        spacing: 6

        Repeater {
            model: Panels.modes

            Tile {
                required property string modelData
                readonly property var mode: root.list[modelData]

                width: Math.floor((grid.width - 18) / 4)
                height: 68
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

    Row {
        id: others

        readonly property bool pictures: Panels.exists("wallpapers")
        readonly property real part: (width - (pictures ? 12 : 6)) / (pictures ? 3 : 2)

        x: 12
        y: grid.y + grid.height + 10
        width: parent.width - 24
        spacing: 6

        Button {
            width: others.part
            height: 34
            visible: others.pictures
            icon: "image"
            active: Panels.partOpen("wallpapers")
            onClicked: Panels.part("wallpapers")
        }

        Button {
            width: others.part
            height: 34
            icon: "lock"
            onClicked: Session.lock()
        }

        Button {
            width: others.part
            height: 34
            icon: "power_settings_new"
            onClicked: Panels.show("power")
        }
    }
}
