import QtQuick
import qs.components
import qs.effects
import qs.services

// The kinds of what the launcher finds, one under another. The light flows to the chosen one,
// and between two of them while the pages go with a hand.
Item {
    id: root

    // [id, name, icon]
    required property var model
    property string current
    // The page that is seen, also between two of them.
    property real place: 0
    property real step: 44

    signal picked(string name)

    Charge {
        x: 6
        y: 6 + Math.round(root.place * root.step / 2) * 2
        width: root.width - 12
        height: root.step
    }

    Column {
        x: 6
        y: 6
        width: root.width - 12

        Repeater {
            model: root.model

            Item {
                id: kind

                required property var modelData
                readonly property bool active: modelData[0] === root.current
                readonly property bool lit: active || area.containsMouse

                width: parent.width
                height: root.step

                Item {
                    id: face

                    anchors.fill: parent

                    Icon {
                        x: 10
                        width: 24
                        height: parent.height
                        visible: kind.modelData[2] !== ""
                        text: kind.modelData[2]
                        color: kind.lit ? Theme.text : Theme.dull
                    }

                    // There is no symbol for these.
                    Label {
                        x: 10
                        width: 24
                        height: parent.height
                        visible: kind.modelData[2] === ""
                        horizontalAlignment: Text.AlignHCenter
                        text: "☺"
                        color: kind.lit ? Theme.text : Theme.dull
                    }

                    Words {
                        x: 44
                        height: parent.height
                        text: kind.modelData[1]
                        color: kind.lit ? Theme.text : Theme.dull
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
                    onClicked: root.picked(kind.modelData[0])
                }
            }
        }
    }
}
