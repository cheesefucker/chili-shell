import QtQuick
import QtQuick.Layouts
import Quickshell.Widgets
import qs.components
import qs.services

// The tablet launcher: a page of apps and projects over the whole screen.
Rectangle {
    id: root

    readonly property bool portrait: height > width
    readonly property real margin: portrait ? 56 : 96
    readonly property bool searching: search.text.trim() !== "" || results.tab !== "all"

    color: Qt.alpha(Theme.surface, 0.94)
    radius: Daemon.frameRounding

    function open(item: var): void {
        Panels.close();
        item.open();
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

    Column {
        id: head

        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            topMargin: root.portrait ? 56 : 32
            leftMargin: root.margin
            rightMargin: root.margin
        }
        spacing: 20

        Field {
            id: search

            width: parent.width
            implicitHeight: 72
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

        Row {
            spacing: 10

            Repeater {
                model: [["all", "All"], ["projects", "Projects"], ...(Tools.nia ? [["music", "Music"]] : []), ["clipboard", "Clipboard"], ["emoji", "Emoji"]]

                Tag {
                    required property var modelData

                    text: Tr.t(modelData[1])
                    size: 17
                    implicitHeight: 48
                    active: results.tab === modelData[0]
                    interactive: true
                    onClicked: Panels.tab = modelData[0]
                }
            }
        }
    }

    Flickable {
        id: page

        anchors {
            left: parent.left
            right: parent.right
            top: head.bottom
            bottom: parent.bottom
            topMargin: 28
            leftMargin: root.margin
            rightMargin: root.margin
        }
        visible: !root.searching
        contentHeight: content.height + 40
        clip: true

        Column {
            id: content

            width: parent.width
            spacing: 32

            Grid {
                id: projects

                readonly property var items: results.projects().slice(0, root.portrait ? 4 : 3)

                visible: items.length > 0
                width: parent.width
                columns: root.portrait ? 2 : 3
                spacing: 16

                Repeater {
                    model: projects.items

                    Rectangle {
                        id: card

                        required property var modelData
                        required property int index
                        readonly property color ink: index === 0 ? Theme.primaryContainerText : Theme.text

                        width: (projects.width - (projects.columns - 1) * projects.spacing) / projects.columns
                        height: 92
                        radius: 32
                        color: index === 0 ? Theme.primaryContainer : Theme.surfaceContainer

                        RowLayout {
                            anchors {
                                fill: parent
                                leftMargin: 22
                                rightMargin: 22
                            }
                            spacing: 18

                            Icon {
                                text: card.modelData.icon
                                filled: true
                                color: card.ink
                                font.pixelSize: 34
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 4

                                Label {
                                    Layout.fillWidth: true
                                    text: card.modelData.title
                                    color: card.ink
                                    font.pixelSize: 18
                                    elide: Text.ElideRight
                                }

                                Label {
                                    Layout.fillWidth: true
                                    text: card.modelData.detail
                                    color: card.ink
                                    opacity: 0.75
                                    font.pixelSize: 14
                                    font.weight: Font.Normal
                                    elide: Text.ElideMiddle
                                }
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            onClicked: root.open(card.modelData)
                        }
                    }
                }
            }

            Grid {
                id: apps

                width: parent.width
                columns: Math.max(3, Math.floor(width / 180))
                rowSpacing: 28

                Repeater {
                    model: results.apps()

                    Item {
                        id: app

                        required property var modelData

                        width: apps.width / apps.columns
                        height: 148
                        scale: press.pressed ? 0.94 : 1

                        Behavior on scale {
                            NumberAnimation {
                                duration: 100
                            }
                        }

                        Rectangle {
                            id: plate

                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 104
                            height: 104
                            radius: 34
                            color: Theme.surfaceContainerHigh

                            IconImage {
                                anchors.centerIn: parent
                                implicitSize: 64
                                source: app.modelData.image
                                asynchronous: true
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
                            font.pixelSize: 16
                            font.weight: Font.Medium
                            elide: Text.ElideRight
                        }

                        MouseArea {
                            id: press

                            anchors.fill: parent
                            onClicked: root.open(app.modelData)
                        }
                    }
                }
            }
        }
    }

    ListView {
        id: found

        anchors.fill: page
        visible: root.searching && results.tab !== "emoji"
        model: visible ? results.list : []
        spacing: 6
        clip: true

        delegate: ResultRow {
            width: found.width
            implicitHeight: 76
            selected: index === 0
            onOpened: root.open(modelData)
        }
    }

    EmojiGrid {
        anchors.fill: page
        visible: results.tab === "emoji"
        cell: 84
        model: visible ? results.list : []
        onOpened: item => root.open(item)
    }

    Label {
        anchors.horizontalCenter: parent.horizontalCenter
        y: page.y + 40
        visible: root.searching && results.list.length === 0
        text: Tr.t("Nothing found")
        color: Theme.textDim
        font.pixelSize: 18
    }
}
