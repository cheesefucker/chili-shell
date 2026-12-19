import QtQuick
import qs.services

// A bottom panel with a row of buttons that also works from the keyboard.
BottomPanel {
    id: root

    default property alias content: holder.data
    required property int count
    property int current: 0
    signal activated

    implicitWidth: holder.childrenRect.width + 48
    implicitHeight: holder.childrenRect.height + 44 + Daemon.frameThickness
    focus: true
    Keys.onLeftPressed: current = (current + count - 1) % count
    Keys.onRightPressed: current = (current + 1) % count
    Keys.onTabPressed: current = (current + 1) % count
    Keys.onReturnPressed: activated()
    Keys.onEnterPressed: activated()

    MouseArea {
        anchors.fill: parent
    }

    Item {
        id: holder

        x: 24
        y: 24
    }
}
