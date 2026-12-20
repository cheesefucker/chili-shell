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

    // The buttons below the switches.
    property bool footer: true
    // Where the lists go, and which one is there.
    property var opener: name => Panels.part(name)
    property string shown: ""
    readonly property real needed: grid.y + grid.height + 12 + (footer ? 46 : 0)
    readonly property int profile: PowerProfiles.profile
    readonly property var list: ({
            wifi: {
                icon: Networking.wifiEnabled ? "wifi" : "wifi_off",
                title: "Wi-Fi",
                detail: Networking.wifiEnabled ? SystemStatus.networkName || "Not connected" : "Off",
                active: Networking.wifiEnabled,
                run: () => Networking.wifiEnabled = !Networking.wifiEnabled,
                page: "wifi"
            },
            bluetooth: {
                icon: SystemStatus.bluetoothIcon,
                title: "Bluetooth",
                detail: !(Bluetooth.defaultAdapter?.enabled ?? false) ? "Off" : Bluetooth.devices.values.filter(device => device.connected).map(device => device.name).join(", ") || "Not connected",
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
                active: pageOpen("models"),
                run: () => opener("models"),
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
            effects: {
                icon: "crt",
                title: "Effects",
                active: Look.effects,
                run: () => Look.toggle("effects"),
                page: "effects"
            }
        })

    readonly property var wide: ["wifi", "bluetooth"].filter(name => Panels.modes.includes(name))
    readonly property var small: Panels.modes.filter(name => !wide.includes(name))

    function pageOpen(name: string): bool {
        return shown === name || Panels.partOpen(name);
    }

    function press(mode: var): void {
        waves?.tear(0.5);
        mode.run();
    }

    // What has a list tells what it is connected to.
    Row {
        id: links

        x: 12
        y: 12
        spacing: 6

        Repeater {
            model: root.wide

            Rectangle {
                id: link

                required property string modelData
                readonly property var mode: root.list[modelData]

                width: (root.width - 24 - (root.wide.length - 1) * 6) / root.wide.length
                height: 60
                radius: Theme.radius
                color: area.containsMouse ? Theme.hover : "transparent"
                border.width: 1
                border.color: area.containsMouse ? Theme.text : Theme.edge

                Charge {
                    anchors.fill: parent
                    visible: link.mode.active
                    fill: area.containsMouse ? Qt.lighter(Theme.pick, 1.2) : Theme.pick
                }

                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: event => {
                        if (event.button === Qt.LeftButton)
                            root.press(link.mode);
                        else
                            root.opener(link.mode.page);
                    }
                    onPressAndHold: root.opener(link.mode.page)
                }

                Icon {
                    x: 14
                    height: parent.height
                    text: link.mode.icon
                    color: link.mode.active ? Theme.text : Theme.dull
                }

                Words {
                    x: 46
                    y: 9
                    text: link.mode.title
                    color: link.mode.active ? Theme.text : Theme.dull
                }

                Label {
                    x: 46
                    y: 31
                    width: parent.width - x - 40
                    text: link.mode.detail
                    textFormat: Text.PlainText
                    font.pixelSize: 14
                    color: link.mode.active ? Theme.text : Theme.dull
                    elide: Text.ElideRight
                }

                // Its list.
                IconButton {
                    x: parent.width - width - 6
                    anchors.verticalCenter: parent.verticalCenter
                    size: Daemon.tablet ? 48 : 30
                    icon: root.footer ? "chevron_left" : "chevron_right"
                    active: root.pageOpen(link.mode.page)
                    onClicked: root.opener(link.mode.page)
                }
            }
        }
    }

    Grid {
        id: grid

        x: 12
        y: 78
        width: parent.width - 24
        columns: 5
        spacing: 6

        Repeater {
            model: root.small

            Tile {
                required property string modelData
                readonly property var mode: root.list[modelData]

                width: Math.floor((grid.width - 24) / 5)
                height: 62
                icon: mode.icon
                title: mode.title
                active: mode.active
                paged: mode.page !== undefined
                pulsing: mode.alarm === true && active
                tone: mode.alarm ? Theme.error : Theme.pick
                onClicked: root.press(mode)
                onOpened: root.opener(mode.page)
            }
        }
    }

    Row {
        id: others

        readonly property bool pictures: Panels.exists("wallpapers")
        readonly property real part: (width - (pictures ? 18 : 12)) / (pictures ? 4 : 3)

        x: 12
        y: parent.height - height - 12
        width: parent.width - 24
        spacing: 6
        visible: root.footer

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
            icon: "settings"
            onClicked: Panels.show("settings")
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
