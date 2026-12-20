import QtQuick
import Quickshell.Services.UPower
import qs.components
import qs.effects
import qs.services

// What is left in the battery, and where it goes.
Part {
    id: root

    readonly property UPowerDevice battery: SystemStatus.battery
    readonly property real rate: Math.abs(battery?.changeRate ?? 0)
    readonly property bool full: SystemStatus.charging && rate < 0.5
    // The whole is a device made of all the batteries, and only a real one knows its health.
    readonly property UPowerDevice cell: UPower.devices.values.find(device => device.isLaptopBattery && device.healthSupported) ?? null

    Words {
        x: 18
        y: 8
        text: SystemStatus.batteryPercent
        font.pixelSize: 58
        color: SystemStatus.batteryLow ? Theme.error : Theme.text
    }

    Words {
        x: 18
        y: 88
        text: root.full ? "Plugged in" : SystemStatus.charging ? "Charging" : "On battery"
        color: SystemStatus.batteryLow ? Theme.error : Theme.textDim
    }

    Screen {
        x: 150
        y: 14
        width: 420
        height: parent.height - 28

        Scope {
            anchors.fill: parent
            look: 2
            time: root.time
            part: SystemStatus.batteryPercent / 100
            fill: SystemStatus.batteryLow ? Theme.error : Theme.text
        }
    }

    Column {
        x: 594
        y: 13
        width: parent.width - x - 18

        Pair {
            width: parent.width
            title: SystemStatus.charging ? "Full in" : "Empty in"
            text: {
                const left = (SystemStatus.charging ? root.battery?.timeToFull : root.battery?.timeToEmpty) ?? 0;
                return left > 0 ? Monitor.span(left) : "–";
            }
        }

        Pair {
            width: parent.width
            title: "Flow"
            text: root.rate > 0.05 ? `${SystemStatus.charging ? "+" : "-"}${root.rate.toFixed(1)} W` : "0 W"
            tone: Theme.accent
        }

        Pair {
            width: parent.width
            title: "Energy"
            text: `${(root.battery?.energy ?? 0).toFixed(1)}/${(root.battery?.energyCapacity ?? 0).toFixed(1)} Wh`
        }

        Pair {
            width: parent.width
            title: "Health"
            text: root.cell ? `${Math.round(root.cell.healthPercentage)}%` : "–"
            bad: root.cell !== null && root.cell.healthPercentage < 50
        }
    }
}
