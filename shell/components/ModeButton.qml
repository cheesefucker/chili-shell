import QtQuick
import qs.components
import qs.effects
import qs.services

// A mode. Its halo shines while it is on, and reaches for the pointer.
Item {
    id: root

    property string icon
    property string title
    property real textSize: 13
    property bool active: false
    // Holding it, or the right button, opens its list.
    property bool paged: false
    // It does something once and has no state.
    property bool momentary: false
    property bool pulsing: false
    property bool spins: false
    property color tone: Theme.primary
    property Waves waves: null
    signal clicked
    signal opened

    readonly property real centerX: width / 2
    readonly property real centerY: 34
    readonly property real far: hover.hovered ? Math.hypot(hover.point.position.x - centerX, hover.point.position.y - centerY) : 100

    implicitHeight: 86

    onActiveChanged: {
        if (active)
            waves?.spawn(x + parent.x + centerX, y + parent.y + centerY, 1.1, null);
    }

    Spring {
        id: power

        target: root.active ? 1 : 0
        stiffness: 170
        damping: 11
    }

    Spring {
        id: press

        target: area.pressed ? 0.8 : 1
        stiffness: 380
        damping: 13
    }

    Spring {
        id: near

        target: Math.max(0, Math.min(1, 1 - (root.far - 24) / 50))
        stiffness: 180
        damping: 20
    }

    FrameAnimation {
        property real time: 0

        id: clock

        running: root.visible && (root.pulsing || near.target > 0 && root.active)
        onTriggered: time += Math.min(0.034, frameTime)
    }

    HoverHandler {
        id: hover
    }

    Marks {
        id: field

        readonly property real power: Math.max(0, power.value)
        readonly property real press: press.value
        readonly property real near_: Math.max(0, near.value)
        readonly property real beat: root.pulsing ? Math.sin(clock.time * 5) * 4 : Math.sin(clock.time * 2.6) * 2 * near_

        x: root.centerX - width / 2
        y: root.centerY - height / 2
        width: 106
        height: 84
        origin: Qt.point(x + root.x + (root.parent?.x ?? 0), y + root.y + (root.parent?.y ?? 0))
        shader: "halo"
        waves: root.waves
        fill: root.tone
    }

    Rectangle {
        x: root.centerX - width / 2
        y: root.centerY - height / 2
        width: 42 * press.value * (1 + Math.min(0.16, Math.abs(power.velocity) * 0.02))
        height: width
        radius: width / 2
        color: Theme.mix(Theme.surfaceContainerHigh, root.tone, Math.max(0, Math.min(1, power.value)))
    }

    // Leans to the pointer.
    Icon {
        x: root.centerX - width / 2 + (hover.hovered ? (hover.point.position.x - root.centerX) * 0.08 * near.value : 0)
        y: root.centerY - height / 2 + (hover.hovered ? (hover.point.position.y - root.centerY) * 0.1 * near.value : 0)
        text: root.icon
        filled: root.active
        color: power.value > 0.45 ? Theme.surface : Theme.text
        font.pixelSize: 26
        scale: press.value * (1 + Math.min(0.3, Math.abs(power.velocity) * 0.04))
        rotation: Math.max(-26, Math.min(26, power.velocity * 2.4)) + (root.spins ? power.value * 90 - 90 : 0)
    }

    Label {
        y: 60
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        text: root.title
        color: Theme.mix(Theme.textDim, Theme.text, Math.max(0, Math.min(1, power.value)))
        font.pixelSize: root.textSize
        elide: Text.ElideRight

        Icon {
            anchors {
                right: parent.right
                rightMargin: (parent.width - parent.contentWidth) / 2 - width
                verticalCenter: parent.verticalCenter
            }
            visible: root.paged && near.value > 0.05
            opacity: near.value
            text: "chevron_right"
            font.pixelSize: 16
            color: Theme.textDim
        }
    }

    MouseArea {
        id: area

        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: event => {
            // The name of a mode with a list opens the list.
            if (root.paged && (event.button === Qt.RightButton || event.y > 58)) {
                root.opened();
                return;
            }
            if (root.momentary)
                power.kick(9);
            root.clicked();
        }
        onPressAndHold: {
            if (root.paged)
                root.opened();
        }
    }
}
