import QtQuick
import qs.effects
import qs.services

// A field with a name and a value, filled as far as the value goes.
Rectangle {
    id: root

    property string title
    property string text
    property real level: 0
    property bool bright: false
    property color fill: Theme.pick

    implicitHeight: 26
    radius: Theme.radius
    color: bright ? Theme.hover : Theme.field

    Rectangle {
        width: parent.width * Math.max(0, Math.min(1, root.level))
        height: parent.height
        radius: parent.radius
        color: root.bright ? Qt.lighter(root.fill, 1.15) : root.fill
    }

    // Its end is hot.
    Rectangle {
        x: Math.round((parent.width - width) * Math.max(0, Math.min(1, root.level)))
        width: 2
        height: parent.height
        color: Theme.accent
        visible: root.level > 0
    }

    Flare {
        x: parent.width * Math.max(0, Math.min(1, root.level)) - width / 2
        anchors.verticalCenter: parent.verticalCenter
        tone: Theme.accent
        power: root.bright ? 1 : 0
    }

    Label {
        x: 10
        width: parent.width - detail.width - 30
        height: parent.height
        text: root.title
        elide: Text.ElideRight
    }

    Label {
        id: detail

        x: parent.width - width - 10
        height: parent.height
        text: root.text
    }

    Brackets {
        model: root.bright ? 8 : 0
        out: 1
        length: 8
    }
}
