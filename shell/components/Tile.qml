import QtQuick
import qs.effects
import qs.services

// A switch with an icon.
Rectangle {
    id: root

    property string icon
    property string title
    property bool active: false
    // Holding it, or the right button, opens its list.
    property bool paged: false
    property bool pulsing: false
    property color tone: Theme.pick
    readonly property bool large: height > 90
    readonly property color ink: active || area.containsMouse ? Theme.text : Theme.dull
    readonly property bool charged: active && !pulse.low

    signal clicked
    signal opened
    signal entered

    radius: Theme.radius
    color: area.containsMouse ? Theme.hover : "transparent"
    border.width: 1
    border.color: area.containsMouse ? Theme.text : Theme.edge

    Charge {
        anchors.fill: parent
        visible: root.charged
        fill: area.containsMouse ? Qt.lighter(root.tone, 1.2) : root.tone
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

    Column {
        id: face

        anchors.centerIn: parent
        spacing: root.large ? 8 : 4

        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            text: root.icon
            zoom: root.large ? 2 : 1
            color: root.ink
        }

        Words {
            anchors.horizontalCenter: parent.horizontalCenter
            text: root.title
            color: root.ink
        }
    }

    Press {
        target: face
        down: area.pressed
    }

    // Tells that there is more.
    Icon {
        visible: root.paged
        anchors {
            right: parent.right
            top: parent.top
            margins: 4
        }
        text: "chevron_right"
        font.pixelSize: 14
        color: Theme.dull
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onEntered: root.entered()
        onClicked: event => {
            if (event.button === Qt.LeftButton)
                root.clicked();
            else if (root.paged)
                root.opened();
        }
        onPressAndHold: {
            if (root.paged)
                root.opened();
        }
    }
}
