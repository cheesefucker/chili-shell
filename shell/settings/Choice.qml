import QtQuick
import qs.components
import qs.effects
import qs.services

// One of a few. The light flows to it.
Rectangle {
    id: root

    required property var options
    property string current
    readonly property int chosen: options.findIndex(option => option[0] === current)
    readonly property real cell: (width - 4) / options.length
    signal picked(string name)

    implicitHeight: 34
    radius: Theme.radius
    color: Theme.field
    border.width: 1
    border.color: Theme.edge

    Spring {
        id: place

        target: Math.max(0, root.chosen)
        stiffness: 560
        damping: 36
        precision: 0.002
    }

    Charge {
        x: 2 + Math.round(place.value * root.cell)
        y: 2
        width: Math.round(root.cell)
        height: parent.height - 4
        visible: root.chosen >= 0
    }

    Repeater {
        model: root.options

        Item {
            id: option

            required property var modelData
            required property int index

            x: 2 + index * root.cell
            width: root.cell
            height: root.height

            Words {
                id: label

                anchors.centerIn: parent
                width: Math.min(implicitWidth, parent.width - 4)
                text: option.modelData[1]
                font.pixelSize: root.cell < 78 ? 12 : root.cell < 96 ? 14 : Theme.letters
                color: option.index === root.chosen || area.containsMouse ? Theme.text : Theme.dull
                elide: Text.ElideRight
            }

            Press {
                target: label
                down: area.pressed
            }

            MouseArea {
                id: area

                anchors.fill: parent
                hoverEnabled: true
                onClicked: root.picked(option.modelData[0])
            }
        }
    }
}
