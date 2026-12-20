import QtQuick
import qs.services

// Big digits for the time.
Text {
    property real size: 56

    color: Theme.text
    font.family: Theme.font
    font.pixelSize: size
    font.features: ({
            tnum: 1
        })
    font.letterSpacing: -size * 0.03
}
