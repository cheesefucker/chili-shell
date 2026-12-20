import QtQuick
import qs.components
import qs.effects
import qs.services

Item {
    id: root

    property string icon
    property string title
    property string detail
    property bool active: false
    property bool busy: false
    property alias extra: extra.data

    signal clicked

    width: ListView.view?.width ?? 0
    implicitHeight: column.implicitHeight

    Rectangle {
        width: parent.width
        height: 58
        radius: Theme.radius
        color: Theme.hover
        visible: area.containsMouse && !root.active
    }

    Charge {
        width: parent.width
        height: 58
        visible: root.active
    }

    Column {
        id: column

        width: parent.width

        Item {
            width: parent.width
            height: 58

            Icon {
                x: 14
                anchors.verticalCenter: parent.verticalCenter
                text: root.icon
                color: Theme.text
            }

            Column {
                x: 50
                width: parent.width - x - 48
                anchors.verticalCenter: parent.verticalCenter

                Label {
                    width: parent.width
                    text: root.title
                    textFormat: Text.PlainText
                    color: Theme.text
                    elide: Text.ElideRight
                }

                Label {
                    width: parent.width
                    visible: text !== ""
                    text: root.detail
                    color: root.active ? Theme.text : Theme.dull
                    elide: Text.ElideRight
                }
            }

            Dots {
                anchors {
                    right: parent.right
                    rightMargin: 14
                    verticalCenter: parent.verticalCenter
                }
                visible: root.busy
                color: Theme.text
            }

            MouseArea {
                id: area

                anchors.fill: parent
                hoverEnabled: true
                onClicked: root.clicked()
            }
        }

        Column {
            id: extra

            width: parent.width
        }
    }
}
