import QtQuick
import qs.services

// A big round button with a caption.
Column {
    id: root

    property string icon
    property string title
    property real size: 96
    property bool current: false
    property bool warning: false
    signal clicked

    width: size
    spacing: 8

    Rectangle {
        width: root.size
        height: root.size
        radius: root.warning || area.pressed ? width / 2 : 28
        color: root.warning ? Theme.error : root.current ? Theme.secondaryContainer : Theme.surfaceContainerHigh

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

        Icon {
            anchors.centerIn: parent
            text: root.icon
            filled: root.warning
            color: root.warning ? Theme.surface : Theme.primary
            font.pixelSize: root.size * 0.36
        }

        MouseArea {
            id: area

            anchors.fill: parent
            onClicked: root.clicked()
        }
    }

    Label {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        text: root.title
        color: root.warning ? Theme.error : Theme.textDim
        font.pixelSize: 12
        font.weight: Font.Medium
        elide: Text.ElideRight
    }
}
