import QtQuick
import Quickshell.Io
import qs.components
import qs.effects
import qs.services

// What comes from the network and what goes there.
Part {
    id: root

    property string address
    // Both are in the same scale.
    readonly property real peak: Math.max(10240, ...Monitor.received, ...Monitor.sent)

    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Process {
        command: ["ip", "-j", "-4", "addr", "show", "dev", Monitor.link]
        running: Monitor.link !== ""
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    root.address = JSON.parse(text)[0].addr_info[0].local;
                } catch (error) {
                    root.address = "";
                }
            }
        }
    }

    Flow_ {
        x: 15
        symbol: "arrow_downward"
        values: Monitor.received
        total: Monitor.totals.received
    }

    Flow_ {
        x: 15 + width + 12
        symbol: "arrow_upward"
        values: Monitor.sent
        total: Monitor.totals.sent
    }

    Rule {
        y: parent.height - 36
        width: parent.width
    }

    Words {
        x: 18
        y: parent.height - 36
        width: parent.width - 36 - where.width - 12
        height: 36
        text: SystemStatus.networkName || "Not connected"
        elide: Text.ElideRight
    }

    Words {
        id: where

        x: parent.width - width - 18
        y: parent.height - 36
        height: 36
        text: [Monitor.link, root.address].filter(Boolean).join(" · ")
        font.capitalization: Font.MixedCase
        color: Theme.textDim
    }

    component Flow_: Item {
        id: flow

        property string symbol
        property var values: []
        property real total: 0

        y: 15
        width: (root.width - 42) / 2
        height: 160

        Screen {
            width: parent.width
            height: 90

            Scope {
                anchors.fill: parent
                look: 3
                time: root.time
                values: flow.values.map(amount => amount / root.peak)
            }
        }

        Icon {
            y: 98
            height: 30
            text: flow.symbol
            color: Theme.accent
        }

        Words {
            x: 28
            y: 98
            height: 30
            text: `${Monitor.size(flow.values[flow.values.length - 1] ?? 0)}/s`
        }

        Words {
            anchors.right: parent.right
            y: 98
            height: 30
            text: Monitor.size(flow.total)
            color: Theme.textDim
        }
    }
}
