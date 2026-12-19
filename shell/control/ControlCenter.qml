import QtQuick
import QtQuick.Layouts
import Quickshell.Bluetooth
import Quickshell.Networking
import Quickshell.Services.UPower
import qs.components
import qs.notifications
import qs.services

// Quick settings. The panel grows out of the right border.
Rectangle {
    id: root

    property string page: "main"

    color: Theme.surface

    Fillet {
        x: -width
        y: Daemon.frameThickness
        rotation: 270
    }

    Fillet {
        x: -width
        y: parent.height - Daemon.frameThickness - height
    }

    MouseArea {
        anchors.fill: parent
    }

    Loader {
        anchors {
            fill: parent
            leftMargin: 20
            rightMargin: 20
            topMargin: 24
            bottomMargin: 24
        }
        sourceComponent: root.page === "wifi" ? wifi : root.page === "bluetooth" ? bluetooth : root.page === "llama" ? llama : main
    }

    Component {
        id: wifi

        WifiPage {
            onBack: root.page = "main"
        }
    }

    Component {
        id: bluetooth

        BluetoothPage {
            onBack: root.page = "main"
        }
    }

    Component {
        id: llama

        LlamaPage {
            onBack: root.page = "main"
        }
    }

    Component {
        id: main

        ColumnLayout {
            spacing: 14

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: Time.fullDate
                    font.pixelSize: 22
                    elide: Text.ElideRight
                }

                IconButton {
                    icon: "lock"
                    size: 48
                    onClicked: Session.lock()
                }

                IconButton {
                    icon: "power_settings_new"
                    size: 48
                    onClicked: Panels.show("power")
                }
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 10
                rowSpacing: 10

                Tile {
                    readonly property var wifi: Networking.devices.values.find(device => device.type === DeviceType.Wifi)
                    readonly property var network: wifi?.networks.values.find(network => network.connected)
                    readonly property bool wired: Networking.devices.values.some(device => device.type === DeviceType.Wired && device.connected)

                    visible: wifi !== undefined
                    icon: active ? "wifi" : "wifi_off"
                    title: Tr.t("Wi-Fi")
                    detail: !active ? Tr.t("Off") : network?.name ?? (wired ? Tr.t("Wired") : Tr.t("Not connected"))
                    active: Networking.wifiEnabled
                    paged: true
                    onClicked: Networking.wifiEnabled = !Networking.wifiEnabled
                    onOpened: root.page = "wifi"
                }

                Tile {
                    readonly property var device: Bluetooth.devices.values.find(device => device.connected)

                    visible: SystemStatus.hasBluetooth
                    icon: SystemStatus.bluetoothIcon
                    title: Tr.t("Bluetooth")
                    detail: !active ? Tr.t("Off") : device?.name ?? Tr.t("On")
                    active: Bluetooth.defaultAdapter?.enabled ?? false
                    paged: true
                    onClicked: Bluetooth.defaultAdapter.enabled = !Bluetooth.defaultAdapter.enabled
                    onOpened: root.page = "bluetooth"
                }

                Tile {
                    icon: "tablet"
                    title: Tr.t("Tablet mode")
                    detail: Daemon.modeForced ? Tr.t("Forced") : Tr.t("Auto")
                    active: Daemon.tablet
                    onClicked: Daemon.send({
                        cmd: "mode",
                        mode: Daemon.modeForced ? "auto" : "toggle"
                    })
                }

                Tile {
                    icon: active ? "screen_rotation" : "screen_lock_rotation"
                    title: Tr.t("Auto-rotate")
                    detail: active ? Tr.t("Like a tablet") : Tr.t("Locked")
                    active: !Daemon.rotationLocked
                    onClicked: Daemon.send({
                        cmd: "rotate",
                        rotate: active ? "lock" : "auto"
                    })
                }

                Tile {
                    icon: "keyboard"
                    title: Tr.t("Keyboard")
                    detail: active ? Tr.t("Shown") : Tr.t("Hidden")
                    active: Daemon.keyboardVisible
                    onClicked: Daemon.send({
                        cmd: "keyboard",
                        keyboard: "toggle"
                    })
                }

                Tile {
                    readonly property int profile: PowerProfiles.profile

                    visible: Tools.powerProfiles
                    icon: profile === PowerProfile.PowerSaver ? "energy_savings_leaf" : profile === PowerProfile.Performance ? "bolt" : "speed"
                    title: Tr.t("Power")
                    detail: profile === PowerProfile.PowerSaver ? Tr.t("Power saver") : profile === PowerProfile.Performance ? Tr.t("Performance") : Tr.t("Balanced")
                    active: profile !== PowerProfile.Balanced
                    onClicked: {
                        const order = [PowerProfile.Balanced, PowerProfile.PowerSaver];
                        if (PowerProfiles.hasPerformanceProfile)
                            order.push(PowerProfile.Performance);
                        PowerProfiles.profile = order[(order.indexOf(profile) + 1) % order.length];
                    }
                }

                Tile {
                    icon: active ? "notifications_off" : "notifications"
                    title: Tr.t("Do not disturb")
                    detail: active ? Tr.t("On") : Tr.t("Off")
                    active: Notifications.silent
                    onClicked: Notifications.silent = !Notifications.silent
                }

                Tile {
                    icon: "coffee"
                    title: Tr.t("Keep awake")
                    detail: active ? Tr.t("On") : Tr.t("Off")
                    active: Session.awake
                    onClicked: Session.awake = !Session.awake
                }

                Tile {
                    visible: Tools.nightLight
                    icon: "nightlight"
                    title: Tr.t("Night light")
                    detail: active ? Tr.t("On") : Tr.t("Off")
                    active: NightLight.active
                    onClicked: NightLight.active = !NightLight.active
                }

                Tile {
                    icon: "screenshot_region"
                    title: Tr.t("Screenshot")
                    detail: Tr.t("Part of screen")
                    onClicked: Screenshot.take("region")
                }

                Tile {
                    visible: Tools.llama
                    icon: "neurology"
                    title: Tr.t("Models")
                    detail: "llama.cpp"
                    paged: true
                    onClicked: root.page = "llama"
                    onOpened: root.page = "llama"
                }

                Tile {
                    visible: Tools.recorder
                    icon: active ? "stop_circle" : "screen_record"
                    title: Tr.t("Recording")
                    detail: active ? Tr.t("Stop") : Tr.t("Whole screen")
                    active: Recorder.active
                    onClicked: {
                        Panels.close();
                        Recorder.toggle();
                    }
                }
            }

            ValueSlider {
                readonly property var audio: SystemStatus.sink?.audio ?? null

                visible: audio !== null
                icon: SystemStatus.volumeIcon
                value: audio?.volume ?? 0
                muted: audio?.muted ?? false
                onMoved: value => {
                    audio.muted = false;
                    audio.volume = value;
                }
                onIconClicked: audio.muted = !audio.muted
            }

            ValueSlider {
                visible: Daemon.brightness >= 0
                icon: "light_mode"
                value: Daemon.brightness / 100
                onMoved: value => Daemon.send({
                    cmd: "brightness",
                    percent: Math.max(1, Math.round(value * 100))
                })
            }

            MediaCard {
                Layout.fillWidth: true
            }

            NotificationList {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.topMargin: 4
            }
        }
    }
}
