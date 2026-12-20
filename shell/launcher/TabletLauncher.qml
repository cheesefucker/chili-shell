import QtQuick
import Quickshell
import qs.components
import qs.effects
import qs.gestures
import qs.services

// The menu of apps of a tablet, pulled up from the bottom: the search, the projects, the apps
// that were chosen to be first, and all of them.
Rectangle {
    id: root

    readonly property bool portrait: height > width
    readonly property real margin: portrait ? 32 : 64
    readonly property bool searching: search.text.trim() !== "" || results.tab !== "all"

    color: Qt.alpha(Theme.surface, 0.94)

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

    Closer {
        panel: "launcher"
        way: 1
        reach: root.height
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
        height: 124

        MouseArea {
            anchors.fill: parent
        }

        Field {
            id: search

            x: 16
            y: 2
            width: parent.width - 32
            implicitHeight: 66
            zoom: 2
            placeholder: "Search"
            // The keyboard must not cover the apps until it is asked for.
            input.focus: false
            onAccepted: {
                if (results.list.length > 0)
                    root.open(results.list[0]);
            }
            Keys.onEscapePressed: Panels.close()
        }

        Rectangle {
            x: 2
            y: 68
            width: parent.width - 4
            height: 1
            color: Theme.edge
        }

        Tabs {
            x: 8
            y: 70
            tall: 48
            padding: 18
            model: [["all", "All"], ["projects", "Projects"], ...(Tools.nia ? [["music", "Music"]] : []), ["clipboard", "Clips"], ["emoji", "Emoji"]]
            current: results.tab
            onPicked: name => Panels.tab = name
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
                readonly property real sunk: Math.round(give.value * 2) * 2

                width: Math.floor((projects.width - (projects.columns - 1) * projects.spacing) / projects.columns / 2) * 2
                height: 72
                bright: hold.pressed

                Spring {
                    id: give

                    target: hold.pressed ? 1 : 0
                    stiffness: 500
                    damping: 14
                }

                Rectangle {
                    x: 14 + card.sunk
                    y: 14 + card.sunk
                    width: 44
                    height: 44
                    radius: Theme.radius
                    color: Theme.text

                    Icon {
                        anchors.centerIn: parent
                        text: card.modelData.icon
                        color: Theme.surface
                    }
                }

                Column {
                    x: 72 + card.sunk
                    width: parent.width - x - 14
                    anchors.verticalCenter: parent.verticalCenter

                    Label {
                        width: parent.width
                        text: card.modelData.title
                        elide: Text.ElideRight
                    }

                    Label {
                        width: parent.width
                        text: card.modelData.detail
                        color: Theme.textDim
                        elide: Text.ElideRight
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
        id: favourites

        readonly property var items: {
            // Looking an entry up does not subscribe to the list, which loads later.
            DesktopEntries.applications.values;
            return Daemon.dockApps.map(id => DesktopEntries.heuristicLookup(id)).filter(Boolean).slice(0, apps.columns).map(entry => ({
                        title: entry.name,
                        image: Apps.icon(entry, entry.id),
                        open: () => Apps.launch(entry)
                    }));
        }

        anchors {
            left: head.left
            right: head.right
            top: projects.visible ? projects.bottom : head.bottom
            topMargin: 16
        }
        visible: !root.searching && items.length > 0
        height: visible ? 138 : 0

        MouseArea {
            anchors.fill: parent
        }

        Row {
            x: 6
            y: 3

            Repeater {
                model: favourites.items

                App {
                    width: apps.cellWidth
                    height: apps.cellHeight
                }
            }
        }
    }

    Surface {
        id: page

        anchors {
            left: head.left
            right: head.right
            top: favourites.visible ? favourites.bottom : projects.visible ? projects.bottom : head.bottom
            bottom: parent.bottom
            topMargin: 16
            bottomMargin: 24
        }

        MouseArea {
            anchors.fill: parent
        }

        GridView {
            id: apps

            readonly property int columns: Math.max(3, Math.floor(width / 160))

            anchors {
                fill: parent
                margins: 6
            }
            visible: !root.searching
            topMargin: 14
            clip: true
            cellWidth: width / columns
            cellHeight: 132
            model: visible ? results.apps() : []

            // Pulled down from its beginning, it goes away.
            onDragEnded: {
                if (contentY < originY - topMargin - 90)
                    Panels.close();
            }
            delegate: App {
                width: apps.cellWidth
                height: apps.cellHeight
            }
        }

        Found {
            id: found

            anchors {
                fill: parent
                margins: 6
            }
            visible: root.searching && results.tab !== "emoji"
            items: visible ? results.list : []
            clip: true
            onOpened: item => root.open(item)
        }

        EmojiGrid {
            anchors {
                fill: parent
                margins: 6
            }
            visible: results.tab === "emoji"
            cell: 84
            model: visible ? results.list : []
            onOpened: item => root.open(item)
        }

        Label {
            x: 18
            y: 16
            visible: root.searching && results.list.length === 0
            text: "Nothing found"
            color: Theme.textDim
        }
    }

    component App: Item {
        id: app

        required property var modelData

        Spring {
            id: give

            target: press.pressed ? 1 : 0
            stiffness: 500
            damping: 12
        }

        Tone {
            anchors.fill: parent
            anchors.margins: 4
            fill: Theme.low
            level: Math.max(0, give.value)
            visible: level > 0.02
        }

        Emblem {
            x: Math.round((parent.width - 64) / 2)
            y: 14 + Math.round(give.value * 3) * 2
            size: 64
            image: app.modelData.image
        }

        Label {
            y: 92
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
