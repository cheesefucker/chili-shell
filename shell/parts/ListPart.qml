import QtQuick
import qs.components
import qs.effects
import qs.services

// A list of something that can be switched off.
Part {
    id: root

    property string title
    property bool checked: false
    property alias model: list.model
    property alias delegate: list.delegate
    property string empty
    // Goes above the list.
    property alias card: holder.data
    signal toggled

    Words {
        x: 18
        height: 46
        text: root.title
        color: root.checked ? Theme.text : Theme.textDim
    }

    Toggle {
        x: parent.width - width - 18
        y: 14
        checked: root.checked
        onClicked: {
            root.waves?.tear(0.6);
            root.toggled();
        }
    }

    Column {
        id: holder

        x: 14
        y: 52
        width: parent.width - 28
        spacing: 8
    }

    ListView {
        id: list

        anchors {
            fill: parent
            topMargin: holder.height > 0 ? holder.y + holder.height + 12 : 46
            leftMargin: 6
            rightMargin: 6
            bottomMargin: 6
        }
        clip: true
        boundsBehavior: Flickable.DragOverBounds

        displaced: Transition {
            Motion {
                property: "y"
            }
        }

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 60
            visible: list.count === 0
            text: `${root.checked ? root.empty : "Off"}`
            color: Theme.textDim
        }
    }
}
