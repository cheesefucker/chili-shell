import QtQuick
import qs.gestures

// Feels where a field is held. Goes beyond the ends, so that the field can stretch.
MouseArea {
    id: root

    // Space around the field.
    property real margin: 0
    property bool vertical: false
    // Two fingers on a touchpad go on from here.
    property real level: 0
    readonly property bool held: pressed || fingers.going
    readonly property alias strength: grab.value
    readonly property bool busy: grab.running
    signal moved(real part)
    signal dropped
    signal turned(int step)

    function part(event: var): real {
        return (event.x - margin) / (width - 2 * margin);
    }

    preventStealing: true
    cursorShape: Qt.SizeHorCursor
    onPressed: event => moved(part(event))
    onPositionChanged: event => {
        if (pressed)
            moved(part(event));
    }
    onReleased: dropped()
    onCanceled: dropped()
    onWheel: event => {
        // Up and down two fingers scroll the page under it.
        if (event.phase !== Qt.NoScrollPhase)
            event.accepted = false;
        else
            turned(event.angleDelta.y > 0 ? 1 : -1);
    }

    Fingers {
        id: fingers

        property real from: 0

        onBeginning: from = root.level
        onMoved: root.moved(Math.max(0, Math.min(1, from + far * 1.3 / (root.width - 2 * root.margin))))
        onDropped: root.dropped()
    }

    Spring {
        id: grab

        target: root.held ? 1 : 0
        stiffness: 260
        damping: 20
    }
}
