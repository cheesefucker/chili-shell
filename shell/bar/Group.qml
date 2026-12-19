import QtQuick
import QtQuick.Layouts
import qs.services

Rectangle {
    id: root

    default property alias content: column.data
    property alias spacing: column.spacing
    property int padding: 12
    property bool interactive: false
    signal clicked

    implicitWidth: 44
    implicitHeight: column.implicitHeight + 2 * padding
    radius: 22
    color: Theme.surfaceContainer

    MouseArea {
        anchors.fill: parent
        enabled: root.interactive
        onClicked: root.clicked()
    }

    ColumnLayout {
        id: column

        anchors.centerIn: parent
        spacing: 12
    }
}
