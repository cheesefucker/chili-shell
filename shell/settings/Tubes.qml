import QtQuick
import qs.components
import qs.effects
import qs.services

// The palettes as small screens.
Grid {
    id: root

    columns: width < 480 ? 2 : 3
    spacing: 8

    Repeater {
        model: Look.tubes

        Rectangle {
            id: tube

            required property var modelData
            required property int index
            readonly property bool active: modelData.name === Look.tube.name

            width: Math.floor((root.width - (root.columns - 1) * root.spacing) / root.columns)
            height: 92
            radius: Theme.radius
            color: modelData.colors[0]
            border.width: active ? 2 : 1
            border.color: active ? Theme.accent : area.containsMouse ? Theme.text : Theme.edge

            Item {
                id: face

                anchors.fill: parent

                // A beam in its own colours.
                Row {
                    x: 12
                    y: 12
                    spacing: 3
                    height: 38

                    Repeater {
                        model: Math.max(0, Math.floor((tube.width - 24) / 7))

                        Rectangle {
                            required property int index
                            readonly property real wave: Math.abs(Math.sin(index * 0.42 + tube.index * 1.3) * Math.cos(index * 0.17))

                            anchors.bottom: parent.bottom
                            width: 4
                            height: 4 + Math.round(wave * 17) * 2
                            color: tube.modelData.colors[wave > 0.82 ? 4 : wave > 0.5 ? 3 : wave > 0.22 ? 2 : 1]
                        }
                    }
                }

                Words {
                    x: 12
                    y: parent.height - 30
                    text: tube.modelData.name
                    color: tube.modelData.colors[3]
                }

                Row {
                    x: parent.width - width - 12
                    y: parent.height - 24
                    spacing: 4

                    Repeater {
                        model: [2, 3, 4, 5]

                        Rectangle {
                            required property int modelData

                            width: 8
                            height: 8
                            radius: 4
                            color: tube.modelData.colors[modelData]
                        }
                    }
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
                onClicked: Look.pick(tube.index)
            }
        }
    }
}
