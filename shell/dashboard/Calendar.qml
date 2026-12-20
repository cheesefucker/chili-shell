import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// A month. The wheel and the arrows turn the pages, a click on the name returns to today.
Card {
    id: root

    property int year: Time.today.getFullYear()
    property int month: Time.today.getMonth()
    readonly property int firstDay: Tr.locale.firstDayOfWeek % 7
    // Days of the previous month in the first week.
    readonly property int before: (new Date(year, month, 1).getDay() - firstDay + 7) % 7

    function turn(step: int): void {
        const next = new Date(year, month + step, 1);
        year = next.getFullYear();
        month = next.getMonth();
    }

    function reset(): void {
        year = Time.today.getFullYear();
        month = Time.today.getMonth();
    }

    spacing: 6

    WheelHandler {
        property real turned: 0

        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            turned += event.angleDelta.y;
            if (Math.abs(turned) >= 120) {
                root.turn(turned > 0 ? -1 : 1);
                turned = 0;
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true

        IconButton {
            icon: "chevron_left"
            onClicked: root.turn(-1)
        }

        Label {
            Layout.fillWidth: true
            Layout.fillHeight: true
            horizontalAlignment: Text.AlignHCenter
            text: {
                const name = Tr.locale.standaloneMonthName(root.month);
                return `${name[0].toUpperCase()}${name.slice(1)} ${root.year}`;
            }
            color: Theme.primary
            font.pixelSize: 17

            MouseArea {
                anchors.fill: parent
                onClicked: root.reset()
            }
        }

        IconButton {
            icon: "chevron_right"
            onClicked: root.turn(1)
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 7
        columnSpacing: 0
        rowSpacing: 2
        uniformCellWidths: true

        Repeater {
            model: 7

            Label {
                required property int index
                readonly property int day: (index + root.firstDay) % 7

                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: Tr.locale.standaloneDayName(day, Locale.ShortFormat)
                color: day === 0 || day === 6 ? Theme.primary : Theme.textDim
                font.pixelSize: 12
                font.weight: Font.Medium
            }
        }

        Repeater {
            // Always six weeks, so that the panel keeps its height.
            model: 42

            Item {
                id: cell

                required property int index
                readonly property date date: new Date(root.year, root.month, index - root.before + 1)
                readonly property bool today: date.toDateString() === Time.today.toDateString()
                readonly property bool weekend: date.getDay() === 0 || date.getDay() === 6

                Layout.fillWidth: true
                implicitHeight: 34

                Rectangle {
                    anchors.centerIn: parent
                    width: 34
                    height: 34
                    radius: 17
                    visible: cell.today
                    color: Theme.primary
                }

                Label {
                    anchors.centerIn: parent
                    text: cell.date.getDate()
                    color: cell.today ? Theme.primaryText : cell.weekend ? Theme.primary : Theme.text
                    opacity: cell.today || cell.date.getMonth() === root.month ? 1 : 0.35
                    font.pixelSize: 14
                    font.weight: cell.today ? Font.Bold : Font.Medium
                }
            }
        }
    }
}
