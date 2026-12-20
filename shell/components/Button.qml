import QtQuick
import qs.effects
import qs.services

// A plate with a text that gives way under the finger.
Rectangle {
    id: root

    property alias text: label.text
    property alias font: label.font
    property alias ink: label.color
    property bool active: false
    readonly property alias pressed: area.pressed
    signal clicked

    implicitWidth: label.implicitWidth + 32
    implicitHeight: 40
    radius: 16
    color: active ? Theme.primary : Theme.surfaceContainerHigh
    opacity: enabled ? 1 : 0.4
    scale: press.value

    Spring {
        id: press

        target: area.pressed ? 0.84 : 1
        stiffness: 420
        damping: 15
    }

    Label {
        id: label

        anchors.centerIn: parent
        width: Math.min(implicitWidth, root.width - 16)
        color: root.active ? Theme.surface : Theme.text
        font.weight: Font.Bold
        elide: Text.ElideRight
    }

    MouseArea {
        id: area

        anchors.fill: parent
        onClicked: root.clicked()
    }
}
