import QtQuick
import qs.effects

// What is inside of a popup, under its head.
Item {
    property Waves waves: null
    // What the head shows, and how much of it the part takes for itself.
    property string icon
    property string title
    property real room: 0
    // The height that it needs, if that changes.
    property real wanted: 0
}
