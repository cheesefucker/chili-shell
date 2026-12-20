import QtQuick
import qs.effects
import qs.services

// What is inside of a popup, under its head.
Item {
    property Waves waves: null
    // What the head shows.
    property string title
    // The height that it needs, if that changes.
    property real wanted: 0
    readonly property real time: Look.time
    // Space for its buttons in the head.
    property real actions: 0
}
