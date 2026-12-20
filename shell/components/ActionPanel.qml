import QtQuick
import qs.services

// A popup with a row of tiles that also works from the keyboard.
Surface {
    id: root

    default property alias content: holder.data
    required property int count
    property int current: 0

    signal activated

    implicitWidth: holder.childrenRect.width + 24
    implicitHeight: holder.childrenRect.height + 24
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

    Item {
        id: holder

        x: 12
        y: 12
        width: childrenRect.width
        height: childrenRect.height
    }
}
