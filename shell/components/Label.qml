import QtQuick
import qs.services

// Letters on the grid of dots. Their size is a multiple of 8. Long texts keep their case.
Text {
    property bool prose: false
    // Pixels of the grid in one dot of a letter.
    property int zoom: 1

    color: Theme.text
    font.family: Theme.font
    font.pixelSize: 8 * Theme.dot * zoom
    font.capitalization: prose ? Font.MixedCase : Font.AllUppercase
    font.hintingPreference: Font.PreferNoHinting
    renderType: Text.NativeRendering
    verticalAlignment: Text.AlignVCenter
}
