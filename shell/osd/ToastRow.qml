import QtQuick
import qs.components
import qs.effects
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
        width: 38
        height: 38
        radius: Theme.radius
        color: root.urgent ? Theme.error : Theme.pick

        Icon {
            anchors.centerIn: parent
            visible: !root.toast?.badge
            text: root.toast?.icon ?? ""
            color: Theme.text
        }

        Label {
            anchors.centerIn: parent
            text: root.toast?.badge ?? ""
            color: Theme.text
        }
    }

    Column {
        anchors.verticalCenter: parent.verticalCenter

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
            color: root.urgent ? Theme.error : Theme.textDim
            wrapMode: Text.Wrap
            maximumLineCount: 4
            elide: Text.ElideRight
        }
    }
}
