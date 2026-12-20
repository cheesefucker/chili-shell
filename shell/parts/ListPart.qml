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

    Toggle {
        x: parent.width - 20 - width
        y: 14
        checked: root.checked
        onClicked: {
            root.waves?.spawn(x + width / 2, 28, 1, null);
            root.toggled();
        }
    }

    Column {
        id: holder

        x: 20
        y: 56
        width: parent.width - 40
        spacing: 8
    }

    ListView {
        id: list

        anchors {
            fill: parent
            topMargin: holder.y + (holder.height > 0 ? holder.height + 12 : 0)
            leftMargin: 12
            rightMargin: 12
            bottomMargin: 12
        }
        spacing: 4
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
            text: `// ${root.checked ? root.empty : Tr.t("Off")}`
            color: Theme.textDim
        }
    }
}
