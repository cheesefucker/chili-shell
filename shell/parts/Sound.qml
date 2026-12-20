import QtQuick
import Quickshell.Services.Pipewire
import qs.components
import qs.effects
import qs.services

Part {
    id: root

    readonly property real volume: SystemStatus.volume
    readonly property bool muted: SystemStatus.muted
    title: "Sound"

    // What was asked for, until the sound gets there.
    property real asked: -1

    onVolumeChanged: {
        if (!slider.pressed)
            asked = -1;
    }

    Spring {
        id: mark

        target: root.asked >= 0 ? root.asked : root.volume
        held: slider.pressed
        stiffness: 400
        damping: 40
        precision: 0.0005
    }

    // How loud it is now.
    PwNodePeakMonitor {
        id: ear

        node: SystemStatus.sink
        enabled: root.visible
    }

    Spring {
        id: loud

        target: root.muted ? 0 : Math.min(1, Math.pow(ear.peak, 0.6))
        stiffness: 420
        damping: 34
        precision: 0.01
    }

    Rectangle {
        x: 14
        y: 14
        width: parent.width - 150
        height: 74
        radius: 9
        color: Qt.darker(Theme.surface, 1.8)
        border.width: 1
        border.color: Theme.edge

        Marks {
            readonly property real level: root.muted ? 0 : Math.max(0, Math.min(1, mark.value))
            readonly property real power: Math.max(0, loud.value)
            readonly property real time: root.time

            anchors.fill: parent
            anchors.margins: 5
            shader: "wave"
        }
    }

    Words {
        x: parent.width - width - 14
        y: 10
        text: Math.round(Math.max(0, Math.min(1, mark.value)) * 100)
        font.pixelSize: 48
        color: root.muted ? Theme.textDim : Theme.text
    }

    Button {
        x: parent.width - width - 14
        y: 62
        width: 108
        height: 26
        text: root.muted ? "Muted" : "Mute"
        active: root.muted
        tone: Theme.error
        onClicked: {
            root.waves?.tear(0.6);
            SystemStatus.mute();
        }
    }

    Slider {
        id: slider

        x: 14
        y: 98
        width: parent.width - 28
        level: mark.value
        fill: root.muted ? Theme.textDim : Theme.text
        onMoved: part => {
            root.asked = Math.max(0, Math.min(1, part));
            SystemStatus.setVolume(part);
        }
        onTurned: step => SystemStatus.setVolume(root.volume + step * 0.03)
    }
}
