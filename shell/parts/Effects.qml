import QtQuick
import qs.components
import qs.effects
import qs.services

// What the picture is made of. Without some of it the computer works less.
Part {
    id: root

    wanted: rows.y + rows.height + 10

    Words {
        x: 18
        height: 46
        text: "Effects"
        color: Look.effects ? Theme.text : Theme.textDim
    }

    Toggle {
        x: parent.width - width - 18
        y: 14
        checked: Look.effects
        onClicked: {
            root.waves?.tear(0.6);
            Look.toggle("effects");
        }
    }

    Rule {
        y: 46
        width: parent.width
    }

    Column {
        id: rows

        y: 52
        width: parent.width

        Repeater {
            model: [
                {
                    name: "glow",
                    title: "Light",
                    detail: "Around what shines"
                },
                {
                    name: "motion",
                    title: "Motion",
                    detail: "Grain, waves and streams. Costs the most"
                },
                {
                    name: "trails",
                    title: "Trails",
                    detail: "The hand bends the colours, panels leave a trail"
                },
                {
                    name: "crt",
                    title: "CRT",
                    detail: "Lines and colours of an old screen"
                },
                {
                    name: "glitches",
                    title: "Glitch",
                    detail: "A fault now and then"
                },
                {
                    name: "vision",
                    title: "Vision",
                    detail: "Frames around the things on the wallpaper"
                }
            ]

            Rectangle {
                id: row

                required property var modelData

                x: 6
                width: rows.width - 12
                height: 58
                radius: Theme.radius
                color: area.containsMouse ? Theme.hover : "transparent"
                opacity: Look.effects ? 1 : 0.45

                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: Look.effects
                    onClicked: Look.toggle(row.modelData.name)
                }

                Words {
                    x: 12
                    y: 8
                    text: row.modelData.title
                }

                Label {
                    x: 12
                    y: 31
                    text: row.modelData.detail
                    font.pixelSize: 14
                    color: Theme.textDim
                }

                Toggle {
                    x: parent.width - width - 12
                    anchors.verticalCenter: parent.verticalCenter
                    enabled: Look.effects
                    checked: Look.chosen[row.modelData.name]
                    onClicked: Look.toggle(row.modelData.name)
                }
            }
        }
    }
}
