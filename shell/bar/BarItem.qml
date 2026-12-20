import QtQuick
import qs.effects
import qs.services

// Anything on the bar that grows when the pointer comes near.
Item {
    id: root

    required property Bar bar
    property string tip
    property real grows: 0.2
    readonly property real middle: {
        let y = height / 2;
        for (let item = root; item !== null && item !== bar; item = item.parent)
            y += item.y;
        return y;
    }
    readonly property real near: bar.near(middle)
    readonly property alias grown: size.value
    readonly property alias pressed: area.pressed
    signal clicked(int button)
    signal turned(int step)

    width: Theme.barWidth

    Spring {
        id: size

        target: (area.pressed ? 0.8 : 1) + root.near * root.grows
        stiffness: 300
        damping: 17
    }

    MouseArea {
        id: area

        property real turn: 0

        anchors.fill: parent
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
            turn += event.angleDelta.y;
            if (Math.abs(turn) < 60)
                return;
            root.turned(turn > 0 ? 1 : -1);
            turn = 0;
        }
    }
}
