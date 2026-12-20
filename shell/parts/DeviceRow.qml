import QtQuick
import QtQuick.Layouts
import qs.components
import qs.effects
import qs.services

Rectangle {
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
    radius: 18
    color: active ? Theme.surfaceContainerHighest : area.containsMouse ? Theme.surfaceContainerHigh : "transparent"
    scale: press.value

    Spring {
        id: press

        target: area.pressed ? 0.95 : 1
        stiffness: 400
        damping: 15
    }

    // The mark of what is in use, like in the bar.
    Rectangle {
        y: 22
        width: 4
        height: 20
        radius: 2
        color: Theme.primary
        visible: root.active
    }

    Column {
        id: column

        width: parent.width

        Item {
            width: parent.width
            height: 58

            RowLayout {
                anchors {
                    fill: parent
                    leftMargin: 18
                    rightMargin: 18
                }
                spacing: 16

                Icon {
                    text: root.icon
                    filled: root.active
                    color: root.active ? Theme.primary : Theme.textDim
                    font.pixelSize: 24
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Label {
                        Layout.fillWidth: true
                        text: root.title
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                    }

                    Label {
                        Layout.fillWidth: true
                        visible: text !== ""
                        text: root.detail
                        color: Theme.textDim
                        font.pixelSize: 12
                        font.weight: Font.Normal
                    }
                }

                Dots {
                    visible: root.busy
                }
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
