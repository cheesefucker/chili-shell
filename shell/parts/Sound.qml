import QtQuick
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

    IconButton {
        x: parent.width - width - 8
        y: 6
        icon: SystemStatus.volumeIcon
        ink: root.muted ? Theme.error : Theme.text
        onClicked: {
            root.waves?.tear(0.6);
            SystemStatus.mute();
        }
    }

    Slider {
        id: slider

        x: 8
        y: 8
        width: parent.width - 50
        title: "Volume"
        text: `${Math.round(Math.max(0, Math.min(1, mark.value)) * 100)}%`
        level: mark.value
        fill: root.muted ? Theme.hover : Theme.pick
        onMoved: part => {
            root.asked = Math.max(0, Math.min(1, part));
            SystemStatus.setVolume(part);
        }
        onTurned: step => SystemStatus.setVolume(root.volume + step * 0.03)
    }
}
