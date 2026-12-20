import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.services

// The time, and the light of the day.
Part {
    id: root

    title: "Clock"

    SystemClock {
        id: ticking

        precision: SystemClock.Seconds
    }

    Digits {
        x: 15
        height: 115
        text: `${Time.hours}:${Time.minutes}`
    }

    Rule {
        x: 348
        height: 116
    }

    Column {
        x: parent.width - width - 18
        y: 16

        Repeater {
            model: [Time.format("dddd"), Time.format("d MMM"), `${ticking.seconds}`.padStart(2, "0")]

            Words {
                required property string modelData
                required property int index

                anchors.right: parent.right
                height: 28
                text: modelData
                color: [Theme.text, Theme.textDim, Theme.accent][index]
            }
        }
    }

    Rule {
        y: 115
        width: parent.width
    }

    Marks {
        readonly property real time: root.time
        readonly property real now: (Time.today.getHours() * 60 + Time.today.getMinutes()) / 1440
        property real grown: 0

        x: 18
        y: 128
        width: parent.width - 35
        height: 68
        shader: "day"

        NumberAnimation on grown {
            to: 1
            duration: 700
            easing.type: Easing.OutExpo
        }
    }

    Repeater {
        model: 5

        Words {
            required property int index

            x: Math.round(18 + index * (root.width - 35) / 4 - (index === 0 ? 0 : index === 4 ? width : width / 2))
            y: 199
            text: `${index * 6}`.padStart(2, "0")
            font.pixelSize: 14
            color: Theme.textDim
        }
    }
}
