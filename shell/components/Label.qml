import QtQuick
import qs.services

// Monospace like everything around it. Long texts are easier to read in the other font.
Text {
    property bool prose: false

    color: Theme.text
    font.family: prose ? Daemon.font : Daemon.monoFont
    font.pixelSize: 15
    font.weight: Font.Medium
    verticalAlignment: Text.AlignVCenter
}
