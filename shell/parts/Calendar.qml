import QtQuick
import qs.components
import qs.effects
import qs.gestures
import qs.services

// A month. What has passed is crossed out.
Part {
    id: root

    property int year: Time.today.getFullYear()
    property int month: Time.today.getMonth()
    readonly property int firstDay: Time.locale.firstDayOfWeek % 7
    readonly property bool current: Time.today.getFullYear() === year && Time.today.getMonth() === month
    function turn(step: int): void {
        const next = new Date(year, month + step, 1);
        year = next.getFullYear();
        month = next.getMonth();
    }

    WheelHandler {
        property real rolled: 0

        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        // Two fingers are not a wheel, and go to the pages.
        blocking: false
        onWheel: event => {
            if (event.phase !== Qt.NoScrollPhase)
                return;
            rolled += event.angleDelta.y;
            if (Math.abs(rolled) < 120)
                return;
            root.turn(rolled > 0 ? -1 : 1);
            rolled = 0;
        }
    }

    // The months are pages.
    Leaf {
        id: leaf

        current: root.year * 12 + root.month
        pitch: 260
        upright: true
        onChosen: index => root.turn(index - current)
        Component.onCompleted: jump()
    }

    // Back to today.
    Words {
        x: 18
        y: 13
        height: 33
        text: `${Time.locale.standaloneMonthName(root.month)} ${root.year}`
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

            x: root.width - 103 + index * 45
            y: 13
            width: 35
            height: 30
            text: modelData
            onClicked: root.turn(index === 0 ? -1 : 1)
        }
    }

    Repeater {
        model: 7

        Words {
            required property int index
            readonly property int day: (index + root.firstDay) % 7

            x: 15 + index * 50
            y: 50
            width: 45
            horizontalAlignment: Text.AlignHCenter
            text: Time.locale.standaloneDayName(day, Locale.ShortFormat)[0]
            color: day === 0 || day === 6 ? Theme.accent : Theme.textDim
        }
    }

    Rule {
        y: 80
        width: parent.width
    }

    Item {
        y: 81
        width: parent.width
        height: parent.height - y - 2
        clip: leaf.busy

        // Each of the two shows every other month, so that none changes while it is seen.
        Repeater {
            model: 2

            Days {
                required property int index
                readonly property int low: Math.floor(leaf.value)

                at: (low % 2 + 2) % 2 === index ? low : low + 1
                x: (at - leaf.value) * root.width
                visible: Math.abs(at - leaf.value) < 1
            }
        }
    }

    component Days: Item {
        id: days

        // Months since the year zero.
        property int at: 0
        readonly property int year: Math.floor(at / 12)
        readonly property int month: at - year * 12
        // Days of the previous month in the first week.
        readonly property int before: (new Date(year, month, 1).getDay() - root.firstDay + 7) % 7
        readonly property int length: new Date(year, month + 1, 0).getDate()
        readonly property bool current: Time.today.getFullYear() === year && Time.today.getMonth() === month
        // Days of this month that are over.
        readonly property int passed: {
            const shift = (Time.today.getFullYear() - year) * 12 + Time.today.getMonth() - month;
            return shift > 0 ? 99 : shift < 0 ? 0 : Time.today.getDate() - 1;
        }

        width: root.width
        height: parent.height

        Repeater {
            model: 42

            Item {
                id: cell

                required property int index
                readonly property int day: index - days.before + 1
                readonly property bool past: day <= days.passed
                readonly property bool today: days.current && day === days.passed + 1
                readonly property bool late: {
                    const day = (index + root.firstDay) % 7;
                    return day === 0 || day === 6;
                }
                readonly property bool near: hover.hovered

                x: 15 + index % 7 * 50
                y: 7 + Math.floor(index / 7) * 38
                width: 45
                height: 35
                visible: day > 0 && day <= days.length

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

                HoverHandler {
                    id: hover
                }

                Rectangle {
                    anchors.centerIn: parent
                    width: Math.round(23 * pop.value) * 2
                    height: Math.round(16 * pop.value) * 2
                    radius: 7
                    color: Theme.accent
                    visible: cell.today
                }

                Tone {
                    anchors.fill: parent
                    radius: 7
                    fill: Theme.textDim
                    level: 0.5
                    visible: !cell.today && cell.near
                }

                Words {
                    anchors.centerIn: parent
                    visible: pop.value > 0.5
                    text: cell.past && !cell.near ? "//" : cell.day
                    color: cell.today ? Theme.surface : cell.past && !cell.near ? Theme.low : cell.late && !cell.near ? Theme.textDim : Theme.text
                }
            }
        }
    }
}
