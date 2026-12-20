import QtQuick
import qs.effects
import qs.services

// Names in a row. The light flows to the chosen one.
Item {
    id: root

    // [id, name]
    required property var model
    property string current
    property real padding: 10
    property real tall: 32

    readonly property Item chosen: {
        names.count;
        return names.itemAt(model.findIndex(tab => tab[0] === current));
    }
    readonly property real from: chosen?.x ?? 0
    readonly property real to: from + (chosen?.width ?? 0)
    property real last: 0

    signal picked(string name)

    implicitWidth: row.width
    implicitHeight: tall
    onFromChanged: {
        const right = from > last;
        last = from;
        head.stiffness = right ? 400 : 700;
        head.damping = right ? 40 : 52;
        tail.stiffness = right ? 700 : 400;
        tail.damping = right ? 52 : 40;
    }

    Spring {
        id: head

        target: root.from
        precision: 0.05
    }

    Spring {
        id: tail

        target: root.to
        precision: 0.05
    }

    Charge {
        x: Math.round(Math.min(head.value, tail.value - 10) / 2) * 2
        width: Math.round(Math.max(10, tail.value - head.value) / 2) * 2
        height: root.tall
    }

    Row {
        id: row

        Repeater {
            id: names

            model: root.model

            Item {
                id: tab

                required property var modelData
                readonly property bool active: modelData[0] === root.current

                width: label.implicitWidth + 2 * root.padding
                height: root.tall

                Words {
                    id: label

                    anchors.centerIn: parent
                    text: tab.modelData[1]
                    color: tab.active || area.containsMouse ? Theme.text : Theme.dull
                }

                Press {
                    target: label
                    down: area.pressed
                }

                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: root.picked(tab.modelData[0])
                }
            }
        }
    }
}
