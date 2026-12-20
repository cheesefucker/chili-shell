import QtQuick
import qs.services

// A name and what it is now.
Item {
    id: root

    property string title
    property string text
    property bool bad: false
    property color tone: Theme.text

    implicitHeight: 30

    Words {
        id: name

        height: parent.height
        text: root.title
        color: Theme.dull
    }

    Words {
        anchors.right: parent.right
        width: Math.min(implicitWidth, parent.width - name.width - 10)
        height: parent.height
        text: root.text
        font.pixelSize: 19
        color: root.bad ? Theme.error : root.tone
        elide: Text.ElideRight
    }
}
