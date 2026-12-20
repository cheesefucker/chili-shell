import QtQuick
import Quickshell.Bluetooth
import Quickshell.Networking
import Quickshell.Services.UPower
import qs.components
import qs.effects
import qs.services

// Switches of the system.
Part {
    id: root

    readonly property var modes: [wifi, bluetooth, silent, night, awake, rotation, tablet, keyboard, power, models, screenshot, recording]

    title: Tr.t("Modes")

    Row {
        x: parent.width - 24 - count.width - width - 6
        y: 6
        spacing: 2

        IconButton {
            icon: "lock"
            size: 40
            color: "transparent"
            onClicked: Session.lock()
        }

        IconButton {
            icon: "power_settings_new"
            size: 40
            color: "transparent"
            onClicked: Panels.show("power")
        }
    }

    Digits {
        id: count

        x: parent.width - 20 - width
        y: 16
        waves: root.waves
        text: root.modes.filter(mode => mode.active && mode.visible).length
    }

    Grid {
        id: grid

        x: 20
        y: 46
        width: parent.width - 40
        columns: 4

        Mode {
            id: wifi

            visible: Networking.devices.values.some(device => device.type === DeviceType.Wifi)
            icon: active ? "wifi" : "wifi_off"
            title: Tr.t("Wi-Fi")
            active: Networking.wifiEnabled
            paged: true
            onClicked: Networking.wifiEnabled = !Networking.wifiEnabled
            onOpened: Panels.part("wifi")
        }

        Mode {
            id: bluetooth

            visible: SystemStatus.hasBluetooth
            icon: SystemStatus.bluetoothIcon
            title: "Bluetooth"
            active: Bluetooth.defaultAdapter?.enabled ?? false
            paged: true
            onClicked: Bluetooth.defaultAdapter.enabled = !Bluetooth.defaultAdapter.enabled
            onOpened: Panels.part("bluetooth")
        }

        Mode {
            id: silent

            icon: active ? "notifications_off" : "notifications"
            title: Tr.t("Silence")
            active: Notifications.silent
            onClicked: Notifications.silent = !Notifications.silent
        }

        Mode {
            id: night

            visible: Tools.nightLight
            icon: "bedtime"
            title: Tr.t("Night")
            tone: Theme.sun
            active: NightLight.active
            onClicked: NightLight.active = !NightLight.active
        }

        Mode {
            id: awake

            icon: "coffee"
            title: Tr.t("No sleep")
            active: Session.awake
            onClicked: Session.awake = !Session.awake
        }

        Mode {
            id: rotation

            icon: "screen_rotation"
            title: Tr.t("Rotation")
            spins: true
            active: !Daemon.rotationLocked
            onClicked: Daemon.send({
                cmd: "rotate",
                rotate: active ? "lock" : "auto"
            })
        }

        Mode {
            id: tablet

            icon: "tablet"
            title: Daemon.modeForced ? `${Tr.t("Tablet")}!` : Tr.t("Tablet")
            active: Daemon.tablet
            onClicked: Daemon.send({
                cmd: "mode",
                mode: Daemon.modeForced ? "auto" : "toggle"
            })
        }

        Mode {
            id: keyboard

            icon: "keyboard"
            title: Tr.t("Keys")
            active: Daemon.keyboardVisible
            onClicked: Daemon.send({
                cmd: "keyboard",
                keyboard: "toggle"
            })
        }

        Mode {
            id: power

            readonly property int profile: PowerProfiles.profile

            visible: Tools.powerProfiles
            icon: profile === PowerProfile.PowerSaver ? "energy_savings_leaf" : profile === PowerProfile.Performance ? "bolt" : "speed"
            title: profile === PowerProfile.PowerSaver ? Tr.t("Saving") : profile === PowerProfile.Performance ? Tr.t("Performance") : Tr.t("Balanced")
            tone: profile === PowerProfile.PowerSaver ? Theme.success : Theme.primary
            active: profile !== PowerProfile.Balanced
            onClicked: {
                const order = [PowerProfile.Balanced, PowerProfile.PowerSaver];
                if (PowerProfiles.hasPerformanceProfile)
                    order.push(PowerProfile.Performance);
                PowerProfiles.profile = order[(order.indexOf(profile) + 1) % order.length];
            }
        }

        Mode {
            id: models

            visible: Tools.llama
            icon: "neurology"
            title: Tr.t("Models")
            paged: true
            active: Panels.partOpen("models")
            onClicked: Panels.part("models")
            onOpened: Panels.part("models")
        }

        Mode {
            id: screenshot

            icon: "screenshot_region"
            title: Tr.t("Snapshot")
            momentary: true
            onClicked: Screenshot.take("region")
        }

        Mode {
            id: recording

            visible: Tools.recorder
            icon: active ? "stop_circle" : "screen_record"
            title: active ? Tr.t("Stop") : Tr.t("Record")
            tone: Theme.error
            pulsing: active
            active: Recorder.active
            onClicked: {
                if (!active)
                    Panels.close();
                Recorder.toggle();
            }
        }
    }

    component Mode: ModeButton {
        width: grid.width / 4
        waves: root.waves
    }
}
