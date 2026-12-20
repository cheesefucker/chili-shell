import QtQuick
import qs.components
import qs.effects
import qs.services

// Some of several.
Flow {
    id: root

    required property var options
    property var now: []
    property int least: 0
    signal picked(var next)

    spacing: 6

    Repeater {
        model: root.options

        Rectangle {
            id: option

            required property var modelData
            readonly property bool active: root.now.includes(modelData[0])

            width: face.width + 24
            height: 34
            radius: Theme.radius
            color: area.containsMouse ? Theme.hover : "transparent"
            border.width: 1
            border.color: active || area.containsMouse ? Theme.text : Theme.edge

            Charge {
                anchors.fill: parent
                visible: option.active
            }

            Row {
                id: face

                x: 12
                height: parent.height
                spacing: 8

                Icon {
                    height: parent.height
                    text: option.active ? "check_box" : "check_box_outline_blank"
                    font.pixelSize: 18
                    color: option.active ? Theme.text : Theme.dull
                }

                Words {
                    height: parent.height
                    text: option.modelData[1]
                    color: option.active ? Theme.text : Theme.dull
                }
            }

            Press {
                target: face
                down: area.pressed
            }

            MouseArea {
                id: area

                anchors.fill: parent
                hoverEnabled: true
                // In the order of the options.
                onClicked: {
                    const name = option.modelData[0];
                    const next = option.active ? root.now.filter(other => other !== name) : [...root.now, name];
                    if (next.length >= root.least)
                        root.picked([...root.options.map(other => other[0]).filter(other => next.includes(other)), ...next.filter(other => !root.options.some(known => known[0] === other))]);
                }
            }
        }
    }
}
