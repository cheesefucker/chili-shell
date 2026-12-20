import QtQuick
import qs.components
import qs.effects
import qs.services

// A list with a switch in the header.
Part {
    id: root

    property bool checked: false
    property alias model: list.model
    property alias delegate: list.delegate
    property string empty
    // Goes above the list.
    property alias card: holder.data
    signal toggled

    room: 62

    Toggle {
        x: parent.width - width - 38
        y: -24
        checked: root.checked
        onClicked: {
            root.waves?.spawn(x + width / 2, 14, 0.8, null);
            root.waves?.tear(0.4);
            root.toggled();
        }
    }

    Column {
        id: holder

        x: 14
        y: 12
        width: parent.width - 28
        spacing: 8
    }

    ListView {
        id: list

        anchors {
            fill: parent
            topMargin: holder.height > 0 ? holder.y + holder.height + 12 : 2
            leftMargin: 2
            rightMargin: 2
            bottomMargin: 2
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
