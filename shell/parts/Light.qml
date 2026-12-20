import QtQuick
import qs.components
import qs.effects
import qs.services

Part {
    id: root

    // What was asked for, until the screen gets there.
    property real asked: -1
    readonly property real brightness: Daemon.brightness / 100

    icon: "light_mode"
    onBrightnessChanged: {
        if (!grip.pressed)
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
        stiffness: 170
        damping: 15
        precision: 0.0005
    }

    Label {
        x: parent.width - 12 - width
        y: 10
        text: Math.round(Math.max(0, Math.min(1, mark.value)) * 100)
        zoom: 2
    }

    Marks {
        id: field

        readonly property real level: Math.max(0, mark.value)
        readonly property real grab: grip.strength

        x: 14
        y: 10
        width: parent.width - 28
        height: parent.height - 18
        shader: "sun"
        z: -1
    }

    Grip {
        id: grip

        anchors.fill: field
        anchors.leftMargin: -14
        anchors.rightMargin: -14
        margin: 14
        onMoved: part => root.set(part)
        onTurned: step => root.set(mark.target + step * 0.04)
    }
}
