import QtQuick
import qs.services

// An icon of 11 by 11 dots.
Text {
    property int zoom: 1

    color: Theme.text
    font.family: Theme.icons
    font.pixelSize: 11 * Theme.dot * zoom
    font.hintingPreference: Font.PreferNoHinting
    renderType: Text.NativeRendering
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
}
