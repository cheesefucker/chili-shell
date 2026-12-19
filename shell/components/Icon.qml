import QtQuick
import qs.services

Text {
    property bool filled: false

    color: Theme.text
    font.family: "Material Symbols Rounded"
    font.pixelSize: 20
    font.variableAxes: ({
            FILL: filled ? 1 : 0
        })
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
}
