import QtQuick
import Quickshell.Services.Pipewire
import qs.components
import qs.effects
import qs.services

// Where the sound goes, and where it comes from.
Part {
    id: root

    PwObjectTracker {
        objects: [...SystemStatus.sinks, ...SystemStatus.sources]
    }

    Side {
        x: 14
        title: "Output"
        symbol: "speaker"
        nodes: SystemStatus.sinks
        chosen: SystemStatus.sink
        onPicked: node => Pipewire.preferredDefaultAudioSink = node
    }

    Rule {
        x: Math.round(parent.width / 2)
        height: parent.height
    }

    Side {
        x: parent.width / 2 + 14
        title: "Input"
        symbol: "mic"
        nodes: SystemStatus.sources
        chosen: SystemStatus.source
        onPicked: node => Pipewire.preferredDefaultAudioSource = node
    }

    component Side: Item {
        id: side

        property string title
        property string symbol
        property var nodes: []
        property PwNode chosen: null
        readonly property var audio: chosen?.audio ?? null
        signal picked(PwNode node)

        y: 10
        width: root.width / 2 - 28
        height: root.height - 20

        Words {
            x: 4
            height: 30
            text: side.title
            color: Theme.dull
        }

        Words {
            x: parent.width - width - 40
            height: 30
            text: side.audio?.muted ? "Muted" : Math.round((side.audio?.volume ?? 0) * 100)
            color: side.audio?.muted ? Theme.error : Theme.text
            visible: side.audio !== null
        }

        IconButton {
            x: parent.width - width
            visible: side.audio !== null
            icon: side.symbol === "mic" ? side.audio?.muted ? "mic_off" : "mic" : side.audio?.muted ? "volume_off" : "volume_up"
            ink: side.audio?.muted ? Theme.error : Theme.text
            onClicked: side.audio.muted = !side.audio.muted
        }

        Slider {
            y: 34
            width: parent.width
            height: 32
            visible: side.audio !== null
            level: side.audio?.volume ?? 0
            fill: side.audio?.muted ? Theme.textDim : Theme.text
            onMoved: part => side.audio.volume = Math.max(0, Math.min(1, part))
            onTurned: step => side.audio.volume = Math.max(0, Math.min(1, side.audio.volume + step * 0.03))
        }

        Words {
            y: 76
            width: parent.width
            height: 38
            visible: side.nodes.length === 0
            text: "Nothing here"
            horizontalAlignment: Text.AlignHCenter
            color: Theme.textDim
        }

        Column {
            y: 76
            width: parent.width
            spacing: 2

            Repeater {
                model: side.nodes

                Item {
                    id: device

                    required property PwNode modelData
                    readonly property bool active: modelData === side.chosen

                    width: side.width
                    height: 36

                    Charge {
                        anchors.fill: parent
                        visible: device.active
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: Theme.radius
                        color: Theme.hover
                        visible: area.containsMouse && !device.active
                    }

                    Icon {
                        x: 10
                        height: parent.height
                        text: side.symbol
                        color: device.active ? Theme.text : Theme.dull
                    }

                    Words {
                        x: 42
                        width: parent.width - x - 10
                        height: parent.height
                        text: device.modelData.description || device.modelData.nickname || device.modelData.name
                        color: device.active || area.containsMouse ? Theme.text : Theme.dull
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        id: area

                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: side.picked(device.modelData)
                    }
                }
            }
        }
    }
}
