import QtQuick
import qs.components
import qs.effects

// What is inside of a popup.
Item {
    id: root

    property Waves waves: null
    property alias title: title.text

    Label {
        id: title

        x: 20
        y: 14
        height: 24
        font.pixelSize: 16
    }
}
