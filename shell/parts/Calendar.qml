import QtQuick
import qs.components
import qs.effects
import qs.services

// A month. What has passed is hatched, and shows its number under the pointer.
Part {
    id: root

    property int year: Time.today.getFullYear()
    property int month: Time.today.getMonth()
    readonly property int firstDay: Tr.locale.firstDayOfWeek % 7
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

    title: {
        const name = Tr.locale.standaloneMonthName(month);
        return `${name[0].toUpperCase()}${name.slice(1)} ${year}`;
    }

    function turn(step: int): void {
        const next = new Date(year, month + step, 1);
        year = next.getFullYear();
        month = next.getMonth();
        turned();
        waves?.spawn(step > 0 ? width : 0, 160, 0.8, null);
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
    MouseArea {
        width: 190
        height: 46
        onClicked: {
            const step = (Time.today.getFullYear() - root.year) * 12 + Time.today.getMonth() - root.month;
            if (step !== 0)
                root.turn(step);
        }
    }

    Repeater {
        model: ["<", ">"]

        Label {
            id: arrow

            required property string modelData
            required property int index

            x: root.width - 104 + index * 46
            y: 4
            width: 46
            height: 44
            horizontalAlignment: Text.AlignHCenter
            text: modelData
            font.pixelSize: 18
            font.weight: Font.Bold
            scale: knock.value

            Spring {
                id: knock

                target: push.pressed ? 0.7 : 1
                stiffness: 400
                damping: 14
            }

            MouseArea {
                id: push

                anchors.fill: parent
                onClicked: root.turn(arrow.index === 0 ? -1 : 1)
            }
        }
    }

    Repeater {
        model: 7

        Label {
            required property int index

            x: 20 + index * 37
            y: 52
            width: 37
            horizontalAlignment: Text.AlignHCenter
            text: Tr.locale.standaloneDayName((index + root.firstDay) % 7, Locale.ShortFormat).toLowerCase()
            color: Theme.textDim
            font.pixelSize: 13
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

            x: 20 + index % 7 * 37
            y: 82 + Math.floor(index / 7) * 36
            width: 37
            height: 36
            visible: day > 0 && day <= root.length

            Spring {
                id: pop

                property bool born: false

                target: born ? 1 : 0
                stiffness: 240
                damping: 15
            }

            Spring {
                id: over

                target: hover.hovered ? 1 : 0
                stiffness: 320
                damping: 20
            }

            // One after another.
            Timer {
                id: later

                interval: 1 + cell.index * 12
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
                width: 34 * (cell.today ? pop.value : over.value)
                height: 32 * (cell.today ? pop.value : over.value)
                radius: 12
                color: cell.today ? Theme.error : Theme.surfaceContainerHighest
            }

            Label {
                anchors.centerIn: parent
                visible: cell.past
                text: "//"
                color: cell.late ? Theme.hatch : Theme.primary
                font.weight: Font.Bold
                opacity: 1 - over.value
                scale: pop.value
            }

            Label {
                anchors.centerIn: parent
                text: cell.day
                color: cell.today ? Theme.surface : cell.late && !cell.past ? Theme.textDim : Theme.text
                font.weight: cell.today ? Font.Bold : Font.Medium
                opacity: cell.past ? over.value : 1
                scale: pop.value * (1 + over.value * 0.2)
            }
        }
    }
}
