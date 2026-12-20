import QtQuick
import qs.components
import qs.effects
import qs.services


// How much of the day, the week, the month and the year is over.
Part {
    id: root

    readonly property date now: Time.today
    readonly property real day: (now.getHours() * 60 + now.getMinutes()) / 1440
    readonly property int number: Math.round((Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) - Date.UTC(now.getFullYear(), 0, 1)) / 86400000) + 1
    readonly property int length: new Date(now.getFullYear(), 1, 29).getMonth() === 1 ? 366 : 365
    // Weeks by ISO 8601: the first one has the first Thursday.
    readonly property int week: {
        const thursday = new Date(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()));
        thursday.setUTCDate(thursday.getUTCDate() + 4 - (thursday.getUTCDay() || 7));
        return Math.ceil(((thursday - Date.UTC(thursday.getUTCFullYear(), 0, 1)) / 86400000 + 1) / 7);
    }

    Column {
        x: 18
        y: 12
        width: parent.width - 36

        Repeater {
            model: [["Day", root.day], ["Week", ((root.now.getDay() + 6) % 7 + root.day) / 7], ["Month", (root.now.getDate() - 1 + root.day) / new Date(root.now.getFullYear(), root.now.getMonth() + 1, 0).getDate()], ["Year", (root.number - 1 + root.day) / root.length]]

            Item {
                id: row

                required property var modelData

                width: parent.width
                height: 36

                Words {
                    height: parent.height
                    text: row.modelData[0]
                    color: Theme.dull
                }

                Meter {
                    x: 72
                    y: 12
                    width: parent.width - 144
                    height: 12
                    part: row.modelData[1]
                }

                Words {
                    anchors.right: parent.right
                    height: parent.height
                    font.pixelSize: 19
                    text: `${Math.floor(row.modelData[1] * 100)}%`
                }
            }
        }
    }

    Rule {
        y: 164
        width: parent.width
    }

    Words {
        x: 18
        y: 165
        height: 42
        text: `Week ${root.week}`
    }

    Words {
        x: parent.width - width - 18
        y: 165
        height: 42
        text: `Day ${root.number} of ${root.length}`
        color: Theme.textDim
    }
}
