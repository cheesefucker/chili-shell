import QtQuick
import qs.components
import qs.effects
import qs.services

// The time, and how much of the day is left.
Part {
    id: root

    readonly property real now: (Time.today.getHours() * 60 + Time.today.getMinutes()) / 1440

    Digits {
        x: 22
        y: 24
        cell: 13
        hatched: true
        waves: root.waves
        text: `${Time.hours}:${Time.minutes}`
    }

    Column {
        x: parent.width - 22 - width
        y: 26

        Repeater {
            model: [Time.weekday, Time.dayMonth]

            Label {
                required property string modelData
                required property int index

                anchors.right: parent.right
                text: modelData
                color: index === 0 ? Theme.text : Theme.textDim
            }
        }
    }

    Spring {
        id: rise

        property bool born: false

        target: born ? 1 : 0
        stiffness: 120
        damping: 12
        Component.onCompleted: born = true
    }

    Marks {
        id: field

        readonly property real now: root.now
        readonly property color sky: Theme.sun

        x: 20
        y: 112
        width: 400
        height: 104
        shown: rise.value
        shader: "day"
        waves: root.waves
    }

    Repeater {
        model: 5

        Label {
            required property int index

            x: Math.max(20, Math.min(420 - width, 20 + index * 100 - width / 2))
            y: 220
            text: index * 6
            color: Theme.textDim
            font.pixelSize: 13
        }
    }
}
