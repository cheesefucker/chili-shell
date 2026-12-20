import QtQuick
import qs.gestures
import qs.services

// Here the wheel, and two fingers up and down, are for the sound.
Item {
    id: root

    readonly property real volume: SystemStatus.sink?.audio?.volume ?? 0

    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        blocking: false
        onWheel: event => {
            if (event.phase === Qt.NoScrollPhase)
                SystemStatus.setVolume(root.volume + (event.angleDelta.y > 0 ? 0.03 : -0.03));
        }
    }

    Fingers {
        property real from: 0

        orientation: Qt.Vertical
        onBeginning: from = root.volume
        onMoved: SystemStatus.setVolume(Math.max(0, Math.min(1, from - far / 300)))
    }
}
