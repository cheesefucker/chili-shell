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
        // The days come one after another when the page is made: milliseconds since then. One clock
        // for all of them, not a spring for each.
        property real wave: 0

        NumberAnimation on wave {
            from: 0
            to: 1100
            duration: 1100
        }

        // Days of this month that are over.
        readonly property int passed: {
            const shift = (Time.today.getFullYear() - year) * 12 + Time.today.getMonth() - month;
            return shift > 0 ? 99 : shift < 0 ? 0 : Time.today.getDate() - 1;
        }
        // The day under the pointer, as a cell, or -1.
        readonly property int under: {
            if (!hover.hovered)
                return -1;
            const at = hover.point.position;
            const column = Math.floor((at.x - 15) / 50), row = Math.floor((at.y - 7) / 38);
            if (column < 0 || column > 6 || row < 0 || row > 5 || at.x - cellX(column) > 45 || at.y - cellY(row * 7) > 35)
                return -1;
            const day = row * 7 + column - before + 1;
            return day > 0 && day <= length ? row * 7 + column : -1;
        }
        readonly property int today: current ? before + passed : -1

        width: root.width
        height: parent.height

        // The place of a cell of the page.
        function cellX(index: int): real {
            return 15 + index % 7 * 50;
        }

        function cellY(index: int): real {
            return 7 + Math.floor(index / 7) * 38;
        }

        // How far a cell has come out, as on a spring that does not swing over.
        function pop(index: int): real {
            const t = (wave - 1 - index * 10) / 1000;
            return t <= 0 ? 0 : wave >= 1100 ? 1 : 1 - (1 + 16 * t) * Math.exp(-16 * t);
        }

        // One hand for the whole page, and one light for the day under it: a page is made anew
        // every time the dashboard opens, and 42 of each would be made with it.
        HoverHandler {
            id: hover
        }

        Rectangle {
            readonly property real pop: days.pop(days.today)

            x: days.cellX(days.today) + Math.round(22.5 - width / 2)
            y: days.cellY(days.today) + Math.round(17.5 - height / 2)
            width: Math.round(23 * pop) * 2
            height: Math.round(16 * pop) * 2
            radius: 7
            color: Theme.accent
            visible: days.today >= 0
        }

        Tone {
            x: days.cellX(days.under)
            y: days.cellY(days.under)
            width: 45
            height: 35
            radius: 7
            fill: Theme.textDim
            level: 0.5
            visible: days.under >= 0 && days.under !== days.today
        }

        Repeater {
            model: 42

            Words {
                id: cell

                required property int index
                readonly property int day: index - days.before + 1
                readonly property bool past: day <= days.passed
                readonly property bool today: index === days.today
                readonly property bool late: {
                    const day = (index + root.firstDay) % 7;
                    return day === 0 || day === 6;
                }
                readonly property bool near: days.under === index

                x: days.cellX(index)
                y: days.cellY(index)
                width: 45
                height: 35
                horizontalAlignment: Text.AlignHCenter
                visible: day > 0 && day <= days.length && days.pop(index) > 0.5
                text: past && !near ? "//" : day
                color: today ? Theme.surface : past && !near ? Theme.low : late && !near ? Theme.textDim : Theme.text
            }
        }
    }
}
