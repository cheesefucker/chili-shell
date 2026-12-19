import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// A quick setting. Holding it, or the arrow, opens its page.
Rectangle {
    id: root

    property string icon
    property string title
    property string detail
    property bool active: false
    property bool paged: false
    signal clicked
    signal opened

    readonly property color ink: active ? Theme.primaryText : Theme.text

    Layout.fillWidth: true
    Layout.preferredWidth: 1
    implicitHeight: 66
    radius: active ? 28 : 20
    color: active ? Theme.primary : Theme.surfaceContainerHigh

    Behavior on radius {
        NumberAnimation {
            duration: Theme.durationShort
        }
    }
    Behavior on color {
        ColorAnimation {
            duration: Theme.durationShort
        }
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: event => {
            if (root.paged && event.button === Qt.RightButton)
                root.opened();
            else
                root.clicked();
        }
        onPressAndHold: {
            if (root.paged)
                root.opened();
        }
    }

    RowLayout {
        anchors {
            fill: parent
            leftMargin: 16
            rightMargin: root.paged ? 4 : 12
        }
        spacing: 12

        Icon {
            text: root.icon
            filled: root.active
            color: root.ink
            font.pixelSize: 22
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            Label {
                Layout.fillWidth: true
                text: root.title
                color: root.ink
                font.pixelSize: 14
                elide: Text.ElideRight
            }

            Label {
                Layout.fillWidth: true
                text: root.detail
                color: root.ink
                opacity: 0.8
                font.pixelSize: 12
                font.weight: Font.Normal
                elide: Text.ElideRight
            }
        }

        Icon {
            Layout.fillHeight: true
            Layout.preferredWidth: 34
            visible: root.paged
            text: "chevron_right"
            color: root.ink

            MouseArea {
                anchors.fill: parent
                onClicked: root.opened()
            }
        }
    }
}
