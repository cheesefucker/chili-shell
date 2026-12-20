import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// A bar with captions above it. A second value goes after the first one.
ColumnLayout {
    id: root

    property string title
    property string detail
    property real part: 0
    property real second: 0
    property bool warning: part + second > 0.9
    property real thickness: 8

    Layout.fillWidth: true
    spacing: 6

    RowLayout {
        Layout.fillWidth: true
        visible: root.title !== "" || root.detail !== ""

        Label {
            Layout.fillWidth: true
            text: root.title
            color: Theme.textDim
            font.pixelSize: 13
            font.weight: Font.Medium
            elide: Text.ElideRight
        }

        Label {
            text: root.detail
            font.pixelSize: 13
            font.weight: Font.Medium
        }
    }

    Rectangle {
        id: track

        Layout.fillWidth: true
        implicitHeight: root.thickness
        radius: height / 2
        color: Theme.surfaceContainerHighest

        Rectangle {
            width: track.width * Math.max(0, Math.min(1, root.part + root.second))
            height: parent.height
            radius: height / 2
            color: Theme.textDim
            visible: root.second > 0
        }

        Rectangle {
            width: track.width * Math.max(0, Math.min(1, root.part))
            height: parent.height
            radius: height / 2
            color: root.warning ? Theme.error : Theme.primary

            Behavior on width {
                Motion {}
            }
        }
    }
}
