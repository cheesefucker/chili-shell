import QtQuick
import qs.components
import qs.effects
import qs.services

// Settings of one kind on a plate, under their name.
Item {
    id: root

    required property var part
    property Waves waves: null

    // Shows where it is.
    function flash(): void {
        flashing.restart();
    }

    implicitHeight: plate.y + plate.height

    Words {
        id: title

        height: 30
        text: root.part.title
        color: flashing.running ? Theme.accent : Theme.dull
    }

    Rule {
        x: title.width + 14
        y: 15
        width: parent.width - x
        opacity: 0.6
    }

    Rectangle {
        id: plate

        y: 34
        width: parent.width
        height: rows.height
        radius: 10
        color: Qt.alpha(Qt.darker(Theme.surface, 1.5), 0.6)
        border.width: 1
        border.color: Theme.edge

        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: "transparent"
            border.width: 2
            border.color: Theme.accent
            opacity: flashing.level
            visible: opacity > 0
        }

        Column {
            id: rows

            width: parent.width

            Repeater {
                model: Pages.rows(root.part)

                Setting {
                    required property var modelData
                    required property int index

                    width: rows.width
                    row: modelData
                    waves: root.waves

                    Rectangle {
                        visible: parent.index > 0
                        x: 14
                        width: parent.width - 28
                        height: 1
                        color: Theme.edge
                        opacity: 0.5
                    }
                }
            }
        }
    }

    SequentialAnimation {
        id: flashing

        property real level: 0

        NumberAnimation {
            target: flashing
            property: "level"
            from: 1
            to: 0
            duration: 900
            easing.type: Easing.InQuad
        }
    }
}
