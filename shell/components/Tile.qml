import QtQuick
import qs.effects
import qs.services

// A switch with a big icon. The light soaks into it from the place that was touched.
Item {
    id: root

    property string icon
    property string title
    property bool active: false
    // Holding it, or the right button, opens its list.
    property bool paged: false
    // It does something once and has no state.
    property bool momentary: false
    property bool pulsing: false
    property color tone: Theme.text
    readonly property color ink: soak.value > 0.5 ? Theme.surface : Theme.text

    signal clicked(real x, real y)
    signal opened
    signal entered

    Spring {
        id: soak

        target: root.active ? 1 : 0
        stiffness: 120
        damping: 14
    }

    Spring {
        id: press

        target: area.pressed ? 1 : 0
        stiffness: 500
        damping: 13
    }

    Marks {
        id: light
        property point from: Qt.point(width / 2, height / 2)
        readonly property real level: Math.max(0, Math.min(1, soak.value)) * (pulse.low ? 0.8 : 1)

        anchors.fill: parent
        shader: "soak"
        fill: root.tone
        visible: level > 0
    }

    Tone {
        anchors.fill: parent
        fill: Theme.textDim
        level: 0.3
        visible: area.containsMouse && soak.value < 0.3
    }

    Timer {
        id: pulse

        property bool low: false

        interval: 600
        repeat: true
        running: root.pulsing && root.visible
        onTriggered: low = !low
        onRunningChanged: low = false
    }

    // The picture shakes while it changes.
    Repeater {
        model: [Theme.accent, Theme.textDim]

        Icon {
            required property color modelData
            required property int index

            x: picture.x + (index === 0 ? 1 : -1) * Math.round(soak.velocity) * 2
            y: picture.y
            visible: Math.abs(soak.velocity) > 0.6
            text: root.icon
            zoom: 2
            color: modelData
        }
    }

    Icon {
        id: picture

        x: Math.round((parent.width - width) / 4) * 2 + Math.round(press.value * 2) * 2
        y: Math.round((parent.height - 72) / 4) * 2 + Math.round(press.value * 2) * 2
        text: root.icon
        zoom: 2
        color: root.ink
    }

    Label {
        x: Math.round((parent.width - width) / 4) * 2
        y: parent.height - Math.round((parent.height - 72) / 4) * 2 - height
        text: root.title
        color: root.ink
    }

    // A corner tells that there is more.
    Rectangle {
        visible: root.paged
        anchors {
            right: parent.right
            top: parent.top
            margins: 6
        }
        width: 6
        height: 6
        color: root.ink
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onEntered: root.entered()
        onClicked: event => {
            if (event.button === Qt.RightButton) {
                if (root.paged)
                    root.opened();
                return;
            }
            light.from = Qt.point(event.x, event.y);
            press.kick(12);
            if (root.momentary)
                soak.kick(10);
            root.clicked(event.x, event.y);
        }
        onPressAndHold: {
            if (root.paged)
                root.opened();
        }
    }
}
