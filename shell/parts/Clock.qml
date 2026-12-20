import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.services

// The time, and the light of the day.
Part {
    id: root

    icon: "schedule"

    SystemClock {
        id: ticking

        precision: SystemClock.Seconds
    }

    Digits {
        x: 16
        y: 16
        cell: 5
        text: `${Time.hours}:${Time.minutes}`
        colon_: ticking.seconds % 2 === 0
    }

    Column {
        x: parent.width - width - 16
        y: 16

        Repeater {
            model: [Time.format("dddd"), Time.format("d MMMM"), `${`${ticking.seconds}`.padStart(2, "0")}`]

            Label {
                required property string modelData
                required property int index

                anchors.right: parent.right
                height: 28
                verticalAlignment: Text.AlignTop
                text: index === 0 && implicitWidth > 150 ? modelData.slice(0, 3) : modelData
                color: [Theme.text, Theme.textDim, Theme.accent][index]
            }
        }
    }

    Spring {
        id: rise

        property bool born: false

        target: born ? 1 : 0
        stiffness: 60
        damping: 12
        Component.onCompleted: born = true
    }

    Spring {
        id: touch

        target: hover.hovered ? hover.point.position.x : -60
        stiffness: 200
        damping: 20
        precision: 0.5
    }

    Marks {
        readonly property real now: (Time.today.getHours() * 60 + Time.today.getMinutes()) / 1440
        readonly property real grown: Math.max(0, rise.value)
        readonly property real touch: touch.value

        x: 16
        y: 108
        width: 392
        height: 72
        shader: "day"

        HoverHandler {
            id: hover
        }
    }

    Repeater {
        model: 5

        Label {
            required property int index

            x: Math.round((16 + index * 98 - (index === 0 ? 0 : index === 4 ? width : width / 2)) / 2) * 2
            y: 182
            text: `${index * 6}`.padStart(2, "0")
            color: Theme.textDim
        }
    }
}
