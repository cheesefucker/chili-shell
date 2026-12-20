import QtQuick
import qs.components
import qs.effects
import qs.services

// A month. What has passed is dark.
Part {
    id: root

    title: "Calendar"

    property int year: Time.today.getFullYear()
    property int month: Time.today.getMonth()
    readonly property int firstDay: Time.locale.firstDayOfWeek % 7
    // Days of the previous month in the first week.
    readonly property int before: (new Date(year, month, 1).getDay() - firstDay + 7) % 7
    readonly property int length: new Date(year, month + 1, 0).getDate()
    // Days of this month that are over.
    readonly property int passed: {
        const shift = (Time.today.getFullYear() - year) * 12 + Time.today.getMonth() - month;
        return shift > 0 ? 99 : shift < 0 ? 0 : Time.today.getDate() - 1;
    }
    readonly property bool current: Time.today.getFullYear() === year && Time.today.getMonth() === month
    signal turned

    function turn(step: int): void {
        const next = new Date(year, month + step, 1);
        year = next.getFullYear();
        month = next.getMonth();
        turned();
        waves?.tear(0.5);
    }

    WheelHandler {
        property real rolled: 0

        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            rolled += event.angleDelta.y;
            if (Math.abs(rolled) < 120)
                return;
            root.turn(rolled > 0 ? -1 : 1);
            rolled = 0;
        }
    }

    // Back to today.
    Label {
        x: 14
        y: 10
        height: 26
        text: `${root.year}-${`${root.month + 1}`.padStart(2, "0")} ${Time.locale.standaloneMonthName(root.month, Locale.ShortFormat)}`
        color: root.current ? Theme.text : Theme.accent

        MouseArea {
            anchors.fill: parent
            onClicked: {
                const step = (Time.today.getFullYear() - root.year) * 12 + Time.today.getMonth() - root.month;
                if (step !== 0)
                    root.turn(step);
            }
        }
    }

    Repeater {
        model: ["<", ">"]

        Button {
            required property string modelData
            required property int index

            x: root.width - 82 + index * 36
            y: 10
            width: 28
            implicitHeight: 24
            text: modelData
            onClicked: root.turn(index === 0 ? -1 : 1)
        }
    }

    Repeater {
        model: 7

        Label {
            required property int index
            readonly property int day: (index + root.firstDay) % 7

            x: 12 + index * 40
            y: 44
            width: 36
            horizontalAlignment: Text.AlignHCenter
            text: Time.locale.standaloneDayName(day, Locale.ShortFormat)[0]
            color: day === 0 || day === 6 ? Theme.accent : Theme.dull
        }
    }

    Repeater {
        model: 42

        Item {
            id: cell

            required property int index
            readonly property int day: index - root.before + 1
            readonly property bool past: day <= root.passed
            readonly property bool today: root.current && day === root.passed + 1
            readonly property bool late: {
                const day = (index + root.firstDay) % 7;
                return day === 0 || day === 6;
            }
            readonly property bool near: hover.hovered

            x: 12 + index % 7 * 40
            y: 68 + Math.floor(index / 7) * 33
            width: 36
            height: 30
            visible: day > 0 && day <= root.length

            Spring {
                id: pop

                property bool born: false

                target: born ? 1 : 0
                stiffness: 260
                damping: 32
            }

            // One after another.
            Timer {
                id: later

                interval: 1 + cell.index * 10
                running: true
                onTriggered: pop.born = true
            }

            Connections {
                target: root

                function onTurned(): void {
                    pop.born = false;
                    pop.jump(0);
                    later.restart();
                }
            }

            HoverHandler {
                id: hover
            }

            Rectangle {
                anchors.centerIn: parent
                width: Math.round(18 * pop.value) * 2
                height: Math.round(15 * pop.value) * 2
                radius: Theme.radius
                color: Theme.accent
                visible: cell.today
            }

            Tone {
                anchors.fill: parent
                fill: Theme.textDim
                level: 0.5
                visible: !cell.today && cell.near
            }

            Label {
                anchors.centerIn: parent
                visible: pop.value > 0.5
                text: cell.day
                color: cell.today ? Theme.surface : cell.past && !cell.near ? Theme.edge : cell.late && !cell.near ? Theme.dull : Theme.text
            }
        }
    }
}
