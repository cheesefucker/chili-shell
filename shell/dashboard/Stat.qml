import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// A line with a name and a value.
RowLayout {
    id: root

    property string icon
    property string title
    property string text
    property color accent: Theme.textDim

    Layout.fillWidth: true
    spacing: 10

    Icon {
        text: root.icon
        color: root.accent
    }

    Label {
        Layout.fillWidth: true
        text: root.title
        color: Theme.textDim
        font.pixelSize: 13
        font.weight: Font.Medium
        elide: Text.ElideRight
    }

    Label {
        text: root.text
        font.pixelSize: 13
    }
}
