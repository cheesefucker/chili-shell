import QtQuick

// Feels where a field is held. Goes beyond the ends, so that the field can stretch.
MouseArea {
    id: root

    // Space around the field.
    property real margin: 0
    property bool vertical: false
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
    onWheel: event => turned(event.angleDelta.y > 0 ? 1 : -1)

    Spring {
        id: grab

        target: root.pressed ? 1 : 0
        stiffness: 260
        damping: 20
    }
}
