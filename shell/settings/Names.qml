import QtQuick
import qs.components
import qs.services

// Several lines. One more can be added below.
Column {
    id: root

    property var now: []
    property string hint
    signal picked(var next)

    spacing: 6

    Repeater {
        model: root.now

        Rectangle {
            id: line

            required property string modelData
            required property int index

            width: root.width
            height: 34
            radius: Theme.radius
            color: "transparent"
            border.width: 1
            border.color: Theme.edge

            Label {
                x: 12
                width: parent.width - 50
                height: parent.height
                text: line.modelData
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
            }

            IconButton {
                x: parent.width - width - 2
                y: 2
                icon: "close"
                onClicked: root.picked(root.now.filter((name, i) => i !== line.index))
            }
        }
    }

    Entry {
        width: root.width
        once: true
        hint: root.hint
        onPicked: next => {
            if (!root.now.includes(next))
                root.picked([...root.now, next]);
        }
    }
}
