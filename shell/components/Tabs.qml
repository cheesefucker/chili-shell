import QtQuick
import qs.effects
import qs.services

// Names in a row. The light flows to the chosen one.
Item {
    id: root

    // [id, name]
    required property var model
    property string current
    property real size: 14
    property real tall: 34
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
        head.stiffness = right ? 190 : 420;
        head.damping = right ? 20 : 30;
        tail.stiffness = right ? 420 : 190;
        tail.damping = right ? 30 : 20;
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

    Rectangle {
        x: Math.min(head.value, tail.value - 10)
        width: Math.max(10, tail.value - head.value)
        // Thin while it runs.
        height: root.tall - Math.min(14, Math.abs(head.velocity) * 0.01)
        anchors.verticalCenter: parent.verticalCenter
        radius: 14
        color: Theme.primary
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

                width: label.implicitWidth + 2 * root.size
                height: root.tall

                Label {
                    id: label

                    anchors.centerIn: parent
                    text: tab.modelData[1]
                    font.pixelSize: root.size
                    font.weight: Font.Bold
                    color: tab.active ? Theme.surface : area.containsMouse ? Theme.text : Theme.textDim
                    scale: press.value

                    Behavior on color {
                        ColorAnimation {
                            duration: Theme.durationShort
                        }
                    }
                }

                Spring {
                    id: press

                    target: area.pressed ? 0.86 : 1
                    stiffness: 420
                    damping: 14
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
