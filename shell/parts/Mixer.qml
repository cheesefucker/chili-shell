import QtQuick
import Quickshell.Services.Pipewire
import qs.components
import qs.effects
import qs.services

// How loud each of the programs is.
Part {
    id: root

    PwObjectTracker {
        objects: SystemStatus.streams
    }

    Words {
        anchors.centerIn: parent
        visible: list.count === 0
        text: "No program plays"
        color: Theme.textDim
    }

    ListView {
        id: list

        x: 14
        y: 10
        width: parent.width - 28
        height: parent.height - 20
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: SystemStatus.streams

        delegate: Item {
            id: row

            required property PwNode modelData
            readonly property var audio: modelData.audio
            readonly property bool muted: audio?.muted ?? false
            readonly property string program: modelData.properties["application.name"] || modelData.description || modelData.name
            readonly property string playing: modelData.properties["media.name"] ?? ""

            width: list.width
            height: 80

            IconButton {
                y: 4
                icon: row.muted ? "volume_off" : "volume_up"
                ink: row.muted ? Theme.error : Theme.text
                onClicked: row.audio.muted = !row.muted
            }

            Words {
                x: 38
                y: 9
                width: parent.width - x - 60
                text: row.playing !== "" && row.playing !== row.program ? `${row.program}: ${row.playing}` : row.program
                elide: Text.ElideRight
            }

            Words {
                anchors.right: parent.right
                y: 9
                text: Math.round((row.audio?.volume ?? 0) * 100)
                color: row.muted ? Theme.textDim : Theme.accent
            }

            Slider {
                y: 38
                width: parent.width
                height: 32
                level: row.audio?.volume ?? 0
                fill: row.muted ? Theme.textDim : Theme.text
                onMoved: part => row.audio.volume = Math.max(0, Math.min(1, part))
                onTurned: step => row.audio.volume = Math.max(0, Math.min(1, row.audio.volume + step * 0.03))
            }
        }
    }
}
