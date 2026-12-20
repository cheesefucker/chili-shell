import QtQuick
import qs.components
import qs.effects
import qs.services

Part {
    id: root

    // What was asked for, until the screen gets there.
    property real asked: -1
    readonly property real brightness: Daemon.brightness / 100

    title: Tr.t("Brightness")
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

    Digits {
        x: parent.width - 20 - width
        y: 16
        waves: root.waves
        text: Math.round(Math.max(0, Math.min(1, mark.value)) * 100)
    }

    Marks {
        id: field

        readonly property real level: Math.max(0, mark.value)
        readonly property real grab: grip.strength
        readonly property color sky: Theme.sun

        x: 20
        y: 46
        width: parent.width - 40
        height: parent.height - 60
        shader: "sun"
        waves: root.waves
    }

    Grip {
        id: grip

        anchors.fill: field
        anchors.leftMargin: -20
        anchors.rightMargin: -20
        margin: 20
        onMoved: part => root.set(part)
        onTurned: step => root.set(mark.target + step * 0.04)
    }
}
