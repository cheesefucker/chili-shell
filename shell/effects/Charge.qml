import QtQuick
import qs.services

// The plane of what is chosen or works now. Contours run through it.
Marks {
    property real corner: Theme.radius
    property real time: visible ? Look.drift : 0

    fill: Theme.pick
    ink: Theme.text
    shader: "charge"
}
