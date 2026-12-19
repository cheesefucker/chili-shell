import QtQuick
import qs.components
import qs.services

Row {
    id: root

    required property var toast
    // The widest it may be.
    required property real room
    readonly property bool urgent: toast?.urgent ?? false

    spacing: 12

    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: 42
        height: 42
        radius: 21
        color: root.urgent ? Theme.error : Theme.secondaryContainer

        Icon {
            anchors.centerIn: parent
            visible: !root.toast?.badge
            text: root.toast?.icon ?? ""
            filled: true
            color: root.urgent ? Theme.surface : Theme.secondaryContainerText
            font.pixelSize: 22
        }

        Label {
            anchors.centerIn: parent
            text: root.toast?.badge ?? ""
            color: Theme.secondaryContainerText
            font.weight: Font.Bold
        }
    }

    Column {
        anchors.verticalCenter: parent.verticalCenter
        rightPadding: 8

        Label {
            width: Math.min(implicitWidth, root.room - 62)
            text: root.toast?.title ?? ""
            textFormat: Text.PlainText
            elide: Text.ElideRight
        }

        Label {
            width: Math.min(implicitWidth, root.room - 62)
            visible: text !== ""
            text: root.toast?.detail ?? ""
            textFormat: Text.PlainText
            color: Theme.textDim
            font.pixelSize: 13
            font.weight: Font.Medium
            wrapMode: Text.Wrap
            maximumLineCount: 4
            elide: Text.ElideRight
        }
    }
}
