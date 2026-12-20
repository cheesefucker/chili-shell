import QtQuick
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.services

// The tablet launcher: popups with the search, the projects and the apps over the dimmed screen.
Rectangle {
    id: root

    readonly property bool portrait: height > width
    readonly property real margin: portrait ? 32 : 64
    readonly property bool searching: search.text.trim() !== "" || results.tab !== "all"

    color: Qt.alpha(Theme.surface, 0.6)
    radius: Daemon.frameRounding

    function open(item: var): void {
        Panels.close();
        item.open();
    }

    focus: true
    Keys.onEscapePressed: Panels.close()
    // A real keyboard searches at once.
    Keys.onPressed: event => {
        if (search.input.activeFocus || !/^[^\x00-\x20\x7f-\x9f]+$/.test(event.text))
            return;
        event.accepted = true;
        search.input.forceActiveFocus();
        search.input.insert(search.input.length, event.text);
    }

    MouseArea {
        anchors.fill: parent
        onClicked: Panels.close()
    }

    Results {
        id: results

        query: search.text
        limit: 12
    }

    Surface {
        id: head

        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            topMargin: root.portrait ? 40 : 24
            leftMargin: root.margin
            rightMargin: root.margin
        }
        height: 152
        radius: 32

        MouseArea {
            anchors.fill: parent
        }

        Field {
            id: search

            x: 12
            y: 12
            width: parent.width - 24
            implicitHeight: 68
            size: 21
            icon: "search"
            placeholder: Tr.t("Apps, projects, commands")
            // The keyboard must not cover the apps until it is asked for.
            input.focus: false
            onAccepted: {
                if (results.list.length > 0)
                    root.open(results.list[0]);
            }
            Keys.onEscapePressed: Panels.close()
        }

        Tabs {
            x: 12
            y: 92
            size: 17
            tall: 48
            model: [["all", "All"], ["projects", "Projects"], ...(Tools.nia ? [["music", "Music"]] : []), ["clipboard", "Clipboard"], ["emoji", "Emoji"]].map(([name, title]) => [name, Tr.t(title)])
            current: results.tab
            onPicked: name => Panels.tab = name
        }

        Digits {
            anchors {
                right: parent.right
                rightMargin: 24
            }
            y: 102
            visible: root.searching && parent.width > 620
            cell: 5
            text: results.list.length
        }
    }

    Grid {
        id: projects

        readonly property var items: results.projects().slice(0, root.portrait ? 4 : 3)

        anchors {
            left: head.left
            right: head.right
            top: head.bottom
            topMargin: 16
        }
        visible: !root.searching && items.length > 0
        height: visible ? implicitHeight : 0
        columns: root.portrait ? 2 : 3
        spacing: 16

        Repeater {
            model: projects.items

            Surface {
                id: card

                required property var modelData

                width: (projects.width - (projects.columns - 1) * projects.spacing) / projects.columns
                height: 88
                scale: give.value

                Spring {
                    id: give

                    target: hold.pressed ? 0.9 : 1
                    stiffness: 420
                    damping: 14
                }

                Rectangle {
                    id: round

                    x: 18
                    anchors.verticalCenter: parent.verticalCenter
                    width: 52
                    height: 52
                    radius: 26
                    color: Theme.primary

                    Icon {
                        anchors.centerIn: parent
                        text: card.modelData.icon
                        filled: true
                        color: Theme.surface
                        font.pixelSize: 28
                    }
                }

                Column {
                    anchors {
                        left: round.right
                        leftMargin: 16
                        right: parent.right
                        rightMargin: 18
                        verticalCenter: parent.verticalCenter
                    }
                    spacing: 4

                    Label {
                        width: parent.width
                        text: card.modelData.title
                        font.pixelSize: 18
                        elide: Text.ElideRight
                    }

                    Label {
                        width: parent.width
                        text: card.modelData.detail
                        color: Theme.textDim
                        font.pixelSize: 14
                        elide: Text.ElideMiddle
                    }
                }

                MouseArea {
                    id: hold

                    anchors.fill: parent
                    onClicked: root.open(card.modelData)
                }
            }
        }
    }

    Surface {
        id: page

        anchors {
            left: head.left
            right: head.right
            top: projects.visible ? projects.bottom : head.bottom
            bottom: parent.bottom
            topMargin: 16
            bottomMargin: 24
        }
        radius: 32

        MouseArea {
            anchors.fill: parent
        }

        GridView {
            id: apps

            readonly property int columns: Math.max(3, Math.floor(width / 170))

            anchors {
                fill: parent
                margins: 12
            }
            visible: !root.searching
            topMargin: 14
            clip: true
            cellWidth: width / columns
            cellHeight: 156
            model: visible ? results.apps() : []

            delegate: Item {
                id: app

                required property var modelData

                width: apps.cellWidth
                height: apps.cellHeight

                Spring {
                    id: size

                    target: press.pressed ? 0.8 : 1
                    stiffness: 400
                    damping: 13
                }

                Rectangle {
                    id: plate

                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 92
                    height: 92
                    radius: 30
                    color: Theme.surfaceContainerHigh
                    scale: size.value

                    IconImage {
                        anchors.centerIn: parent
                        implicitSize: 60
                        source: app.modelData.image
                        asynchronous: true
                        rotation: size.velocity * 3
                    }
                }

                Label {
                    anchors {
                        top: plate.bottom
                        topMargin: 12
                    }
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    leftPadding: 6
                    rightPadding: 6
                    text: app.modelData.title
                    elide: Text.ElideRight
                }

                MouseArea {
                    id: press

                    anchors.fill: parent
                    onClicked: root.open(app.modelData)
                }
            }
        }

        Found {
            id: found

            anchors {
                fill: parent
                margins: 12
            }
            visible: root.searching && results.tab !== "emoji"
            model: visible ? results.list : []
            clip: true
            onOpened: item => root.open(item)
        }

        EmojiGrid {
            anchors {
                fill: parent
                margins: 12
            }
            visible: results.tab === "emoji"
            cell: 84
            model: visible ? results.list : []
            onOpened: item => root.open(item)
        }

        Label {
            x: 28
            y: 24
            visible: root.searching && results.list.length === 0
            text: `// ${Tr.t("Nothing found")}`
            color: Theme.textDim
            font.pixelSize: 18
        }
    }
}
