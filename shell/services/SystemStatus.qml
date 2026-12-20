pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Networking
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower

// Icons for the state of the system, shared by the bar and the tablet status line.
Singleton {
    id: root

    readonly property UPowerDevice battery: UPower.displayDevice
    readonly property bool hasBattery: battery?.isLaptopBattery ?? false
    readonly property bool onBattery: hasBattery && UPower.onBattery
    readonly property int batteryPercent: Math.round((battery?.percentage ?? 0) * 100)
    readonly property bool charging: hasBattery && !UPower.onBattery
    readonly property bool batteryLow: hasBattery && !charging && batteryPercent <= 15
    readonly property string batteryIcon: {
        if (charging)
            return "battery_charging_full";
        const level = Math.floor(batteryPercent / 100 * 7.99);
        return level >= 7 ? "battery_full" : `battery_${level}_bar`;
    }

    readonly property string networkIcon: {
        const online = Networking.devices.values.filter(d => d.connected);
        if (online.some(d => d.type === DeviceType.Wired))
            return "lan";
        const network = online.find(d => d.type === DeviceType.Wifi)?.networks.values.find(n => n.connected);
        if (!network)
            return Networking.wifiEnabled ? "signal_wifi_off" : "wifi_off";
        if (network.signalStrength > 0.66)
            return "wifi";
        return network.signalStrength > 0.33 ? "wifi_2_bar" : "wifi_1_bar";
    }

    readonly property string networkName: {
        const online = Networking.devices.values.filter(device => device.connected);
        if (online.some(device => device.type === DeviceType.Wired))
            return "Wired";
        return online.find(device => device.type === DeviceType.Wifi)?.networks.values.find(network => network.connected)?.name ?? "";
    }

    readonly property bool hasBluetooth: Bluetooth.defaultAdapter !== null
    readonly property string bluetoothIcon: {
        if (!Bluetooth.defaultAdapter?.enabled)
            return "bluetooth_disabled";
        return Bluetooth.devices.values.some(d => d.connected) ? "bluetooth_connected" : "bluetooth";
    }

    readonly property PwNode sink: Pipewire.defaultAudioSink
    readonly property PwNode source: Pipewire.defaultAudioSource
    readonly property var sinks: Pipewire.nodes.values.filter(node => node.audio && node.isSink && !node.isStream)
    readonly property var sources: Pipewire.nodes.values.filter(node => node.audio && !node.isSink && !node.isStream)
    // Programs that play something.
    readonly property var streams: Pipewire.nodes.values.filter(node => node.audio && node.isSink && node.isStream)
    readonly property real volume: sink?.audio?.volume ?? 0
    readonly property bool muted: sink?.audio?.muted ?? false
    readonly property string volumeIcon: {
        const audio = sink?.audio;
        if (!audio || audio.muted)
            return "volume_off";
        if (audio.volume < 0.01)
            return "volume_mute";
        return audio.volume < 0.5 ? "volume_down" : "volume_up";
    }

    function setVolume(next: real): void {
        if (!sink?.audio)
            return;
        sink.audio.muted = false;
        sink.audio.volume = Math.max(0, Math.min(1, next));
    }

    function mute(): void {
        if (sink?.audio)
            sink.audio.muted = !sink.audio.muted;
    }

    PwObjectTracker {
        objects: [root.sink, root.source]
    }
}
