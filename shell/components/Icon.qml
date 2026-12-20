import QtQuick
import qs.services

Text {
    property int zoom: 1

    color: Theme.text
    font.family: Theme.icons
    font.pixelSize: 20 * zoom
    horizontalAlignment: Text.AlignHCenter
    // The other renderer spoils outlines that cross.
    renderType: Text.NativeRendering
    verticalAlignment: Text.AlignVCenter
}
