import QtQuick
import qs.components
import qs.effects
import qs.services


// The processor: its load in time, and what each of the cores does.
Part {
    id: root

    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Words {
        id: load

        x: 18
        y: 6
        text: `${Monitor.cpu?.percent ?? 0}%`
        font.pixelSize: 48
    }

    Words {
        x: 150
        y: 14
        width: parent.width - x - 18
        horizontalAlignment: Text.AlignRight
        text: Monitor.cpu?.name || "Processor"
        elide: Text.ElideRight
    }

    Words {
        x: 150
        y: 37
        width: parent.width - x - 18
        horizontalAlignment: Text.AlignRight
        font.pixelSize: 23
        text: [Monitor.frequency > 0 ? `${(Monitor.frequency / 1000).toFixed(1)} GHz` : "", Monitor.cpu?.temperature ? `${Monitor.cpu.temperature}°` : ""].filter(Boolean).join(" · ")
        color: Monitor.cpu?.temperature > 85 ? Theme.error : Theme.text
    }

    Screen {
        x: 15
        y: 76
        width: parent.width - 30
        height: 64

        Scope {
            anchors.fill: parent
            time: root.time
            values: Monitor.loads
        }
    }

    Grid {
        id: cores

        x: 18
        y: 148
        columns: Monitor.coreColumns
        columnSpacing: 14

        Repeater {
            // By number, so that a new answer does not make them anew.
            model: Monitor.cores.length

            Item {
                id: core

                required property int index
                readonly property real part: Monitor.cores[index] ?? 0

                width: (root.width - 36 - (cores.columns - 1) * 14) / cores.columns
                height: 42

                Words {
                    height: 26
                    // There is no room for both, when there are many.
                    visible: core.width > 70
                    text: core.index + 1
                    font.pixelSize: 14
                    color: Theme.dull
                }

                Words {
                    anchors.right: parent.right
                    height: 26
                    text: `${Math.round(core.part * 100)}%`
                    font.pixelSize: core.width > 70 ? 19 : 15
                    color: core.part > 0.9 ? Theme.accent : Theme.text
                }

                Meter {
                    y: 26
                    width: parent.width
                    height: 8
                    part: core.part
                    fill: core.part > 0.9 ? Theme.accent : Theme.text
                }
            }
        }
    }

    Rule {
        y: parent.height - 36
        width: parent.width
    }

    Words {
        x: 18
        y: parent.height - 36
        height: 36
        text: "Load 1, 5, 15 min"
        color: Theme.dull
    }

    Words {
        x: parent.width - width - 18
        y: parent.height - 36
        height: 36
        text: Monitor.load.join("  ")
        font.pixelSize: 19
    }
}
