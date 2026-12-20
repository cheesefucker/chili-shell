import QtQuick
import qs.services

// A number that should be seen from afar, under its name.
Item {
    id: root

    property string title
    property string text
    property bool bad: false
    property color tone: Theme.text

    implicitHeight: 52

    Words {
        width: parent.width
        height: 20
        text: root.title
        font.pixelSize: 14
        color: Theme.dull
        elide: Text.ElideRight
    }

    Words {
        y: 20
        width: parent.width
        height: 30
        text: root.text
        font.pixelSize: 23
        color: root.bad ? Theme.error : root.tone
        elide: Text.ElideRight
    }
}
