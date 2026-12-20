import QtQuick
import qs.services

Text {
    // How many times bigger than the usual text.
    property int zoom: 1

    color: Theme.text
    font.family: Theme.font
    font.pixelSize: Theme.letters * zoom
    font.features: ({
            tnum: 1
        })
    renderType: Text.NativeRendering
    verticalAlignment: Text.AlignVCenter
}
