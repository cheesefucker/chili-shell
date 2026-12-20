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
        text: `${SystemStatus.batteryPercent}%`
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
        x: 190
        y: 16
        width: 220
        height: parent.height - 32

        Scope {
            anchors.fill: parent
            look: 2
            time: root.time
            part: SystemStatus.batteryPercent / 100
            fill: SystemStatus.batteryLow ? Theme.error : Theme.text
        }
    }

    Grid {
        id: facts

        readonly property real cell: (width - columnSpacing) / 2

        x: 436
        y: 12
        width: parent.width - x - 18
        columns: 2
        columnSpacing: 24
        rowSpacing: 2

        Fact {
            width: facts.cell
            title: SystemStatus.charging ? "Full in" : "Empty in"
            text: {
                const left = (SystemStatus.charging ? root.battery?.timeToFull : root.battery?.timeToEmpty) ?? 0;
                return left > 0 ? Monitor.span(left) : "–";
            }
        }

        Fact {
            width: facts.cell
            title: "Flow"
            text: root.rate > 0.05 ? `${SystemStatus.charging ? "+" : "-"}${root.rate.toFixed(1)} W` : "0 W"
            tone: Theme.accent
        }

        Fact {
            width: facts.cell
            title: "Energy"
            text: `${(root.battery?.energy ?? 0).toFixed(1)} / ${(root.battery?.energyCapacity ?? 0).toFixed(1)} Wh`
        }

        Fact {
            width: facts.cell
            title: "Health"
            text: root.cell ? `${Math.round(root.cell.healthPercentage)}%` : "–"
            bad: root.cell !== null && root.cell.healthPercentage < 50
        }
    }
}
