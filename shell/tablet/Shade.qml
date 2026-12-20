import QtQuick
import qs.components
import qs.effects
import qs.gestures
import qs.parts
import qs.services

// Everything about the system, pulled down from the top edge: switches and levels, and beside
// them the notifications, a list that was opened from a switch, or the themes of the dashboard.
Rectangle {
    id: root

    readonly property real margin: 24
    readonly property real gap: 16
    readonly property real inside: width - 2 * margin
    // Side by side, or one under another.
    readonly property bool two: width > height && inside > 530 + gap + 500
    readonly property real tall: height - 2 * margin
    property string tab: "news"
    // A list of one of the switches.
    property string page: ""
    readonly property var theme: Panels.themes.find(theme => theme.name === tab) ?? null

    color: Qt.alpha(Theme.surface, 0.94)
    focus: true
    Keys.onEscapePressed: Panels.close()

    MouseArea {
        anchors.fill: parent
    }

    Closer {
        panel: "shade"
        way: -1
        reach: root.height
    }

    Column {
        id: quick

        x: root.margin
        y: root.margin
        width: root.two ? 530 : root.inside
        spacing: root.gap

        Surface {
            width: parent.width
            height: 92

            Words {
                id: clock

                x: 20
                height: parent.height
                text: `${Time.hours}:${Time.minutes}`
                font.pixelSize: 52
            }

            Column {
                x: clock.x + clock.width + 20
                anchors.verticalCenter: parent.verticalCenter

                Words {
                    height: 26
                    text: Time.format("dddd")
                }

                Words {
                    height: 26
                    text: Time.format("d MMM")
                    color: Theme.textDim
                }
            }

            Row {
                x: parent.width - width - 14
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8

                Repeater {
                    model: [["settings", () => Panels.show("settings")], ["lock", () => Session.lock()], ["power_settings_new", () => Panels.show("power")]]

                    Button {
                        required property var modelData

                        width: 56
                        height: 56
                        icon: modelData[0]
                        onClicked: modelData[1]()
                    }
                }
            }
        }

        Surface {
            width: parent.width
            height: modes.needed

            Modes {
                id: modes

                anchors.fill: parent
                footer: false
                shown: root.page
                opener: name => root.page = root.page === name ? "" : name
            }
        }

        Surface {
            width: parent.width
            height: levels.height + 24

            Column {
                id: levels

                x: 14
                y: 12
                width: parent.width - 28
                spacing: 6

                Level {
                    visible: Daemon.brightness >= 0
                    level: Daemon.brightness / 100
                    icon: NightLight.active ? "bedtime" : "light_mode"
                    onMoved: part => {
                        sending.percent = Math.max(1, Math.round(part * 100));
                        sending.start();
                    }
                    onPicked: {
                        if (Tools.nightLight)
                            NightLight.active = !NightLight.active;
                    }
                }

                Level {
                    visible: SystemStatus.sink !== null
                    level: SystemStatus.volume
                    off: SystemStatus.muted
                    icon: SystemStatus.volumeIcon
                    onMoved: part => SystemStatus.setVolume(part)
                    onPicked: SystemStatus.mute()
                }
            }
        }

        Surface {
            readonly property real place: 92 + modes.needed + levels.height + 24 + 3 * root.gap

            width: 530
            height: Panels.sizes.player.height
            // Otherwise it has a tab of its own.
            visible: root.two && Players.active !== null && place + height <= root.tall

            Player {
                anchors.fill: parent
            }
        }
    }

    // The screen is slower than the hand.
    Timer {
        id: sending

        property int percent: 100

        interval: 40
        onTriggered: Daemon.send({
            cmd: "brightness",
            percent: percent
        })
    }

    Item {
        id: rest

        x: root.two ? quick.x + quick.width + root.gap : root.margin
        y: root.two ? root.margin : quick.y + quick.height + root.gap
        width: root.width - root.margin - x
        height: root.height - root.margin - y

        Surface {
            id: names

            width: parent.width
            height: 60

            Tabs {
                x: 6
                y: 6
                tall: 48
                padding: Math.min(26, rest.width / 30)
                model: [["news", Notifications.count > 0 ? `News ${Notifications.count}` : "News"], ...Panels.themes.map(theme => [theme.name, theme.name])]
                current: root.page === "" ? root.tab : ""
                onPicked: name => {
                    root.page = "";
                    root.tab = name;
                }
            }
        }

        Surface {
            y: names.height + root.gap
            width: parent.width
            height: parent.height - y
            visible: root.page !== "" || root.theme === null

            Loader {
                anchors.fill: parent
                active: parent.visible
                source: Qt.resolvedUrl(`../parts/${root.page === "" ? "News" : root.page[0].toUpperCase() + root.page.slice(1)}.qml`)
            }
        }

        // The blocks of the dashboard, as large as there.
        Flickable {
            id: board

            readonly property real share: Math.min(1, width / 929)

            y: names.height + root.gap
            width: parent.width
            height: parent.height - y
            visible: root.page === "" && root.theme !== null
            clip: true
            contentHeight: blocks.height * share
            boundsBehavior: Flickable.StopAtBounds
            // What fits leaves the swipe to the shade.
            interactive: contentHeight > height

            Column {
                id: blocks

                x: Math.max(0, (board.width - 929) / 2)
                width: 929
                scale: board.share
                transformOrigin: Item.TopLeft
                spacing: 24

                Row {
                    spacing: 24

                    Repeater {
                        model: [root.theme?.left ?? [], root.theme?.right ?? []]

                        Column {
                            required property var modelData

                            spacing: 24

                            Repeater {
                                model: parent.modelData.filter(Panels.exists)

                                Block {}
                            }
                        }
                    }
                }

                Repeater {
                    model: (root.theme?.wide ?? []).filter(Panels.exists)

                    Block {}
                }
            }
        }
    }

    component Block: Surface {
        id: block

        required property string modelData
        readonly property size usual: Panels.sizes[modelData]

        width: usual.width
        height: part.item?.wanted > 0 ? part.item.wanted + 2 : usual.height

        Loader {
            id: part

            anchors.fill: parent
            source: Qt.resolvedUrl(`../parts/${block.modelData[0].toUpperCase()}${block.modelData.slice(1)}.qml`)
        }
    }

    component Level: Item {
        id: row

        property real level: 0
        property bool off: false
        property string icon
        // What was asked for, until it is so.
        property real asked: -1
        signal moved(real part)
        signal picked

        width: levels.width
        height: 56
        onLevelChanged: {
            if (!slider.pressed)
                asked = -1;
        }

        // It may be refused, or be the same as before.
        Timer {
            id: waiting

            interval: 800
            onTriggered: {
                if (!slider.pressed)
                    row.asked = -1;
            }
        }

        IconButton {
            size: 56
            icon: row.icon
            ink: row.off ? Theme.error : Theme.text
            onClicked: row.picked()
        }

        Slider {
            id: slider

            x: 68
            y: 6
            width: parent.width - x - 62
            height: 44
            level: row.asked >= 0 ? row.asked : row.level
            fill: row.off ? Theme.textDim : Theme.text
            onMoved: part => {
                row.asked = Math.max(0, Math.min(1, part));
                row.moved(row.asked);
                waiting.restart();
            }
            onDropped: waiting.restart()
        }

        Words {
            x: parent.width - width - 6
            height: parent.height
            text: Math.round(Math.max(0, Math.min(1, slider.level)) * 100)
            font.pixelSize: 22
        }
    }
}
