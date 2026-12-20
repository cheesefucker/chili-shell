import QtQuick
import qs.services

// A popup with a row of buttons that also works from the keyboard.
Surface {
    id: root

    default property alias content: holder.data
    required property int count
    property string title
    property string hint
    property int current: 0
    signal activated

    implicitWidth: holder.childrenRect.width + 32
    implicitHeight: holder.childrenRect.height + 66
    radius: 30
    focus: true
    Keys.onLeftPressed: current = (current + count - 1) % count
    Keys.onRightPressed: current = (current + 1) % count
    Keys.onTabPressed: current = (current + 1) % count
    Keys.onBacktabPressed: current = (current + count - 1) % count
    Keys.onReturnPressed: activated()
    Keys.onEnterPressed: activated()

    MouseArea {
        anchors.fill: parent
    }

    Label {
        x: 22
        y: 18
        text: root.title
    }

    Label {
        anchors.right: parent.right
        anchors.rightMargin: 22
        y: 18
        text: root.hint
        color: Theme.error
    }

    Item {
        id: holder

        x: 16
        y: 56
    }
}
