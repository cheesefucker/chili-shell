import QtQuick
import qs.effects
import qs.services

// Anything on the bar that can be pressed.
Item {
    id: root

    required property Bar bar
    property string tip
    // The pressed area goes up this far, so that the pointer may be thrown into the corner.
    property real above: 0
    readonly property real middle: {
        let y = height / 2;
        for (let item = root; item !== null && item !== bar; item = item.parent)
            y += item.y;
        return y;
    }
    // Moves away from a press. Whole dots only.
    readonly property real lean: -Math.round(size.value * 3) * 2
    readonly property alias hovered: area.containsMouse
    readonly property alias pressed: area.pressed
    signal clicked(int button)
    signal turned(int step)

    width: Theme.barWidth

    Spring {
        id: size

        target: area.pressed ? 1 : 0
        stiffness: 500
        damping: 12
    }

    MouseArea {
        id: area

        property real turn: 0

        // Up to the edge of the screen, where the pointer stops by itself.
        anchors.fill: parent
        anchors.topMargin: -root.above
        anchors.leftMargin: -10
        anchors.rightMargin: 10
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
        onClicked: event => root.clicked(event.button)
        onContainsMouseChanged: {
            if (containsMouse)
                root.bar.pointed = root;
            else if (root.bar.pointed === root)
                root.bar.pointed = null;
        }
        onWheel: event => {
            // Two fingers are not a wheel.
            if (event.phase !== Qt.NoScrollPhase) {
                event.accepted = false;
                return;
            }
            turn += event.angleDelta.y;
            if (Math.abs(turn) < 60)
                return;
            root.turned(turn > 0 ? 1 : -1);
            turn = 0;
        }
    }
}
