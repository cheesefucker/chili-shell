import QtQuick
import Quickshell.Bluetooth
import qs.services

ListPart {
    id: root

    readonly property var adapter: Bluetooth.defaultAdapter

    title: Tr.t("Bluetooth")
    checked: adapter?.enabled ?? false
    empty: Tr.t("No devices nearby")
    onToggled: adapter.enabled = !adapter.enabled

    // Devices without a name are beacons nobody wants to pair with.
    model: checked ? Bluetooth.devices.values.filter(device => device.deviceName !== "").sort((a, b) => b.connected - a.connected || b.paired - a.paired || a.name.localeCompare(b.name)) : []

    Binding {
        target: root.adapter
        property: "discovering"
        value: true
        when: root.checked
        restoreMode: Binding.RestoreNone
    }

    Component.onDestruction: {
        if (adapter?.discovering)
            adapter.discovering = false;
    }

    function symbol(name: string): string {
        const symbols = {
            "audio-headset": "headset_mic",
            "audio-headphones": "headphones",
            "audio-card": "speaker",
            "input-keyboard": "keyboard",
            "input-mouse": "mouse",
            "input-gaming": "sports_esports",
            "input-tablet": "stylus",
            "phone": "smartphone",
            "computer": "computer"
        };
        return symbols[name] ?? "bluetooth";
    }

    delegate: DeviceRow {
        required property var modelData

        icon: root.symbol(modelData.icon)
        title: modelData.name
        detail: {
            if (modelData.connected)
                return modelData.batteryAvailable ? `${Tr.t("Connected")} · ${Math.round(modelData.battery * 100)}%` : Tr.t("Connected");
            return modelData.paired ? Tr.t("Paired") : "";
        }
        active: modelData.connected
        busy: modelData.pairing || modelData.state === BluetoothDeviceState.Connecting || modelData.state === BluetoothDeviceState.Disconnecting
        onClicked: {
            if (modelData.connected)
                modelData.disconnect();
            else if (modelData.paired)
                modelData.connect();
            else {
                modelData.trusted = true;
                modelData.pair();
            }
        }
    }
}
