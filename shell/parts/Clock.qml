import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.services

// The time.
Part {
    id: root

    title: "Clock"

    SystemClock {
        id: ticking

        precision: SystemClock.Seconds
    }

    Digits {
        x: 12
        y: 6
        text: `${Time.hours}:${Time.minutes}`
    }

    Column {
        x: parent.width - width - 14
        y: 10

        Repeater {
            model: [Time.format("dddd"), Time.format("d MMMM"), `${`${ticking.seconds}`.padStart(2, "0")}`]

            Label {
                required property string modelData
                required property int index

                anchors.right: parent.right
                height: 22
                text: modelData
                color: index === 0 ? Theme.text : Theme.dull
            }
        }
    }
}
