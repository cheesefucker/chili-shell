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
    readonly property color ink: active ? Theme.surface : Theme.text

    signal clicked

    width: ListView.view?.width ?? 0
    implicitHeight: column.implicitHeight

    Spring {
        id: press

        target: area.pressed ? 1 : area.containsMouse ? 0.5 : 0
        stiffness: 400
        damping: 15
    }

    Rectangle {
        width: parent.width
        height: 52
        color: Theme.text
        visible: root.active
    }

    Tone {
        width: parent.width
        height: 52
        fill: root.active ? Theme.textDim : Theme.low
        level: 0.7
        visible: area.containsMouse
    }

    Column {
        id: column

        width: parent.width

        Item {
            width: parent.width
            height: 52

            Icon {
                x: 14 + Math.round(press.value * 3) * 2
                anchors.verticalCenter: parent.verticalCenter
                text: root.icon
                color: root.ink
            }

            Column {
                x: 50 + Math.round(press.value * 3) * 2
                width: parent.width - x - 48
                anchors.verticalCenter: parent.verticalCenter

                Label {
                    width: parent.width
                    text: root.title
                    textFormat: Text.PlainText
                    color: root.ink
                    elide: Text.ElideRight
                }

                Label {
                    width: parent.width
                    visible: text !== ""
                    text: root.detail
                    color: root.active ? Theme.low : Theme.textDim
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
                color: root.active ? Theme.surface : Theme.accent
            }

            MouseArea {
                id: area

                anchors.fill: parent
                hoverEnabled: true
                onClicked: {
                    press.kick(8);
                    root.clicked();
                }
            }
        }

        Column {
            id: extra

            width: parent.width
        }
    }
}
