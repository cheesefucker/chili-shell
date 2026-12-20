import QtQuick
import qs.effects
import qs.services

// What is inside of a popup, under its head.
Item {
    property Waves waves: null
    // The height that it needs, if that changes.
    property real wanted: 0
    readonly property real time: Look.drift
    // For what has to move evenly.
    readonly property real quick: Look.time
}
