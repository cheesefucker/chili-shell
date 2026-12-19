import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// A page of the quick settings with a switch in the header.
ColumnLayout {
    id: root

    property string title
    property bool checked: false
    property alias model: list.model
    property alias delegate: list.delegate
    property string empty
    // Goes above the list.
    property alias card: holder.data
    signal back
    signal toggled

    spacing: 14

    RowLayout {
        Layout.fillWidth: true
        spacing: 12

        IconButton {
            icon: "arrow_back"
            size: 48
            onClicked: root.back()
        }

        Label {
            Layout.fillWidth: true
            text: root.title
            font.pixelSize: 22
        }

        Rectangle {
            implicitWidth: 60
            implicitHeight: 34
            radius: 17
            color: root.checked ? Theme.primary : Theme.surfaceContainerHighest

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                x: root.checked ? parent.width - width - 4 : 6
                width: root.checked ? 26 : 20
                height: width
                radius: width / 2
                color: root.checked ? Theme.primaryText : Theme.textDim

                Behavior on x {
                    Motion {
                        duration: Theme.durationShort
                    }
                }
            }

            MouseArea {
                anchors.fill: parent
                anchors.margins: -8
                onClicked: root.toggled()
            }
        }
    }

    ColumnLayout {
        id: holder

        Layout.fillWidth: true
        visible: children.length > 0
    }

    ListView {
        id: list

        Layout.fillWidth: true
        Layout.fillHeight: true
        spacing: 6
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 40
            visible: list.count === 0
            text: root.checked ? root.empty : Tr.t("Off")
            color: Theme.textDim
        }
    }
}
