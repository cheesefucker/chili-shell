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
                once: true,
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
                once: true,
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

    icon: "tune"
    room: wallpapers.visible ? 102 : 68

    // In the head, next to the cross.
    Row {
        x: parent.width - width - 32
        y: -27

        IconButton {
            id: wallpapers

            size: 26
            width: 34
            visible: Panels.exists("wallpapers")
            icon: "image"
            active: Panels.partOpen("wallpapers")
            onClicked: Panels.part("wallpapers")
        }

        IconButton {
            size: 26
            width: 34
            icon: "lock"
            onClicked: Session.lock()
        }

        IconButton {
            size: 26
            width: 34
            icon: "power_settings_new"
            onClicked: Panels.show("power")
        }
    }

    Grid {
        id: grid

        x: 2
        y: 2
        width: parent.width - 4
        columns: 4

        Repeater {
            model: Panels.modes

            Item {
                id: cell

                required property string modelData
                required property int index
                readonly property var mode: root.list[modelData]

                width: grid.width / 4
                height: 92

                Tile {
                    anchors.fill: parent
                    anchors.rightMargin: cell.index % 4 < 3 ? 2 : 0
                    anchors.bottomMargin: 2
                    icon: cell.mode.icon
                    title: cell.mode.title
                    active: cell.mode.active
                    paged: cell.mode.page !== undefined
                    momentary: cell.mode.once ?? false
                    pulsing: cell.mode.alarm === true && active
                    tone: cell.mode.alarm ? Theme.error : Theme.text
                    onClicked: (x, y) => {
                        root.waves?.spawn(cell.x + x, cell.y + y + 30, 0.8, active ? Theme.textDim : Theme.accent);
                        cell.mode.run();
                    }
                    onOpened: Panels.part(cell.mode.page)
                }

                Rectangle {
                    x: parent.width - 2
                    width: 2
                    height: parent.height
                    color: Theme.textDim
                    visible: cell.index % 4 < 3
                }

                Rectangle {
                    y: parent.height - 2
                    width: parent.width
                    height: 2
                    color: Theme.textDim
                    visible: cell.index + 4 < Panels.modes.length || Panels.modes.length % 4 > 0
                }

                Rectangle {
                    x: parent.width - 4
                    y: parent.height - 4
                    width: 6
                    height: 6
                    color: Theme.text
                    visible: cell.index % 4 < 3 && cell.index + 4 < Panels.modes.length
                }
            }
        }
    }
}
