pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Networking
import Quickshell.Services.UPower

// Short messages about changes in the system: the layout, locks, connections and so on.
Singleton {
    id: root

    // Stays as it was while the panel goes away.
    property var list: []
    property bool open: false
    // The first values are not a change.
    property bool ready: false

    function show(kind: string, key: string, toast: var): void {
        if (!ready || Session.locked || kind !== "errors" && !Daemon.toasts.show.includes(kind))
            return;
        // The quick settings show these themselves.
        if (Panels.open === "control" && ["modes", "connections"].includes(kind))
            return;
        const next = Object.assign({
            key: key,
            detail: "",
            urgent: false,
            until: Date.now() + (toast.urgent ? 6000 : 1800)
        }, toast);
        const current = open ? list.slice() : [];
        const at = current.findIndex(other => other.key === key);
        if (at >= 0)
            current[at] = next;
        else
            current.push(next);
        list = current.slice(-3);
        open = true;
        arm();
    }

    function toggled(kind: string, key: string, icon: string, title: string, on: bool): void {
        show(kind, key, {
            icon: icon,
            title: Tr.t(title),
            detail: Tr.t(on ? "On" : "Off")
        });
    }

    function arm(): void {
        timer.interval = Math.max(1, Math.min(...list.map(toast => toast.until)) - Date.now());
        timer.restart();
    }

    function expire(): void {
        const left = list.filter(toast => toast.until > Date.now());
        if (left.length === 0) {
            open = false;
            return;
        }
        list = left;
        arm();
    }

    Timer {
        id: timer

        onTriggered: root.expire()
    }

    Timer {
        interval: 3000
        running: true
        onTriggered: root.ready = true
    }

    Connections {
        target: KeyboardLayout

        function onLayoutChanged(): void {
            if (KeyboardLayout.layout !== "")
                root.show("layout", "layout", {
                    badge: KeyboardLayout.layout,
                    title: KeyboardLayout.title
                });
        }
    }

    Connections {
        target: Daemon

        function onCapsLockChanged(): void {
            root.toggled("locks", "caps", "keyboard_capslock", "Caps Lock", Daemon.capsLock);
        }

        function onNumLockChanged(): void {
            root.toggled("locks", "num", "dialpad", "Num Lock", Daemon.numLock);
        }

        function onTabletChanged(): void {
            root.toggled("modes", "tablet", Daemon.tablet ? "tablet" : "laptop_windows", "Tablet mode", Daemon.tablet);
        }

        function onRotationLockedChanged(): void {
            root.toggled("modes", "rotation", Daemon.rotationLocked ? "screen_lock_rotation" : "screen_rotation", "Auto-rotate", !Daemon.rotationLocked);
        }

        function onFailed(message: string): void {
            root.show("errors", "error", {
                icon: "warning",
                title: Tr.t("Error"),
                detail: message,
                urgent: true
            });
        }
    }

    Connections {
        target: Notifications

        function onSilentChanged(): void {
            root.toggled("modes", "silent", Notifications.silent ? "notifications_off" : "notifications", "Do not disturb", Notifications.silent);
        }
    }

    Connections {
        target: Session

        function onAwakeChanged(): void {
            root.toggled("modes", "awake", "coffee", "Keep awake", Session.awake);
        }
    }

    Connections {
        target: NightLight

        function onActiveChanged(): void {
            root.toggled("modes", "night", "nightlight", "Night light", NightLight.active);
        }
    }

    Connections {
        target: Recorder

        function onActiveChanged(): void {
            root.show("modes", "recorder", {
                icon: Recorder.active ? "screen_record" : "stop_circle",
                title: Tr.t("Recording"),
                detail: Tr.t(Recorder.active ? "Started" : "Finished")
            });
        }
    }

    Connections {
        target: PowerProfiles

        function onProfileChanged(): void {
            const profile = PowerProfiles.profile;
            root.show("modes", "profile", {
                icon: profile === PowerProfile.PowerSaver ? "energy_savings_leaf" : profile === PowerProfile.Performance ? "bolt" : "speed",
                title: Tr.t("Power"),
                detail: Tr.t(profile === PowerProfile.PowerSaver ? "Power saver" : profile === PowerProfile.Performance ? "Performance" : "Balanced")
            });
        }
    }

    // Sound. A new default device brings a state of its own, which is not a change.
    Item {
        id: microphone

        readonly property var source: SystemStatus.source
        readonly property bool known: source?.ready ?? false
        readonly property bool muted: source?.audio?.muted ?? false
        property bool settled: false

        onSourceChanged: settled = false
        onMutedChanged: {
            if (settled)
                root.toggled("sound", "microphone", muted ? "mic_off" : "mic", "Microphone", !muted);
        }

        Timer {
            interval: 1000
            running: microphone.known && !microphone.settled
            onTriggered: microphone.settled = true
        }
    }

    Item {
        readonly property string output: SystemStatus.sink?.description || SystemStatus.sink?.nickname || SystemStatus.sink?.name || ""

        onOutputChanged: {
            if (output !== "")
                root.show("sound", "output", {
                    icon: "media_output",
                    title: Tr.t("Sound output"),
                    detail: output
                });
        }
    }

    // Power. One warning for every level on the way down.
    Item {
        id: battery

        readonly property bool charging: SystemStatus.charging
        readonly property int level: {
            if (!SystemStatus.hasBattery || charging)
                return 0;
            return [5, 10, 20].find(level => SystemStatus.batteryPercent <= level) ?? 100;
        }
        property int warned: 100

        onChargingChanged: {
            if (!SystemStatus.hasBattery)
                return;
            root.show("power", "power", {
                icon: charging ? "power" : "power_off",
                title: Tr.t(charging ? "Charger connected" : "On battery"),
                detail: `${SystemStatus.batteryPercent}%`
            });
        }
        onLevelChanged: warn()

        function warn(): void {
            if (!root.ready)
                return;
            if (level > 0 && level < warned)
                root.show("power", "battery", {
                    icon: "battery_alert",
                    title: Tr.t("Battery is low"),
                    detail: `${SystemStatus.batteryPercent}%`,
                    urgent: true
                });
            warned = level || 100;
        }

        // A battery that is low from the start is worth a warning too.
        Connections {
            target: root

            function onReadyChanged(): void {
                battery.warn();
            }
        }
    }

    // Connections. A network may drop for a moment while it is being changed.
    Item {
        id: wifi

        readonly property string network: Networking.devices.values.find(device => device.type === DeviceType.Wifi && device.connected)?.networks.values.find(network => network.connected)?.name ?? ""
        property string last: ""

        onNetworkChanged: network === "" ? lost.restart() : connected()
        Component.onCompleted: last = network

        function connected(): void {
            lost.stop();
            if (network === last)
                return;
            last = network;
            root.show("connections", "wifi", {
                icon: "wifi",
                title: network,
                detail: Tr.t("Connected")
            });
        }

        Timer {
            id: lost

            interval: 2000
            onTriggered: {
                if (wifi.last !== "")
                    root.show("connections", "wifi", {
                        icon: "wifi_off",
                        title: wifi.last,
                        detail: Tr.t("Disconnected")
                    });
                wifi.last = "";
            }
        }
    }

    Instantiator {
        model: Bluetooth.devices

        QtObject {
            required property BluetoothDevice modelData
            readonly property bool connected: modelData.connected

            onConnectedChanged: root.show("connections", modelData.address, {
                icon: connected ? "bluetooth_connected" : "bluetooth_disabled",
                title: modelData.name,
                detail: Tr.t(connected ? "Connected" : "Disconnected")
            })
        }
    }
}
