import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// A block of the dashboard with an optional header.
Rectangle {
    id: root

    default property alias content: column.data
    property alias spacing: column.spacing
    property string icon
    property string title
    property string detail

    Layout.fillWidth: true
    Layout.fillHeight: true
    implicitWidth: 100
    implicitHeight: column.implicitHeight + 36
    radius: 24
    color: Theme.surfaceContainer

    ColumnLayout {
        id: column

        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            margins: 18
        }
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            visible: root.title !== ""
            spacing: 10

            Icon {
                text: root.icon
                color: Theme.primary
                font.pixelSize: 22
            }

            Label {
                text: root.title
            }

            Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignRight
                text: root.detail
                color: Theme.textDim
                font.pixelSize: 13
                font.weight: Font.Medium
                elide: Text.ElideRight
            }
        }
    }
}
