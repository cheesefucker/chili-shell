import QtQuick
import qs.components
import qs.effects
import qs.services

Part {
    id: root

    title: "Light"

    // What was asked for, until the screen gets there.
    property real asked: -1
    readonly property real brightness: Daemon.brightness / 100

    onBrightnessChanged: {
        if (!slider.pressed)
            asked = -1;
    }

    function set(part: real): void {
        asked = Math.max(0.01, Math.min(1, part));
        sending.start();
    }

    // The screen is slower than the finger.
    Timer {
        id: sending

        interval: 40
        onTriggered: Daemon.send({
            cmd: "brightness",
            percent: Math.max(1, Math.round(root.asked * 100))
        })
    }

    Spring {
        id: mark

        target: root.asked >= 0 ? root.asked : root.brightness
        held: slider.pressed
        stiffness: 400
        damping: 40
        precision: 0.0005
    }

    Slider {
        id: slider

        x: 8
        y: 8
        width: parent.width - 16
        title: "Brightness"
        text: `${Math.round(Math.max(0, Math.min(1, mark.value)) * 100)}%`
        level: mark.value
        onMoved: part => root.set(part)
        onTurned: step => root.set(mark.target + step * 0.04)
    }
}
