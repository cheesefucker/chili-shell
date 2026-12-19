import QtQuick
import qs.components
import qs.services

BottomPanel {
    id: root

    implicitWidth: row.implicitWidth + 48
    implicitHeight: row.implicitHeight + 44 + Daemon.frameThickness
    focus: true
    Keys.onLeftPressed: row.current = (Math.max(row.current, 0) + row.actions.length - 1) % row.actions.length
    Keys.onRightPressed: row.current = (row.current + 1) % row.actions.length
    Keys.onTabPressed: row.current = (row.current + 1) % row.actions.length
    Keys.onReturnPressed: activate()
    Keys.onEnterPressed: activate()

    function activate(): void {
        if (row.current >= 0)
            row.press(row.actions[row.current]);
    }

    MouseArea {
        anchors.fill: parent
    }

    PowerActions {
        id: row

        x: 24
        y: 24
        current: 0
    }
}
