import QtQuick
import qs.components
import qs.effects
import qs.services

// The laptop launcher: what was found in one popup, and the search box in another one below.
// The box comes from under the screen, and the list opens out of it.
Item {
    id: root

    readonly property var names: ({
            all: "All",
            apps: "Apps",
            projects: "Projects",
            music: "Music",
            clipboard: "Clips",
            emoji: "Emoji",
            commands: "Run"
        })
    readonly property bool grid: results.tab === "emoji"
    readonly property Item view: grid ? emoji : rows

    // How far the box and the list have come, from 0 to 1.
    property real rise: 1
    property real unfold: 1
    // To the edge of the screen.
    property real room: 0
    property bool held: false
    readonly property bool opening: unfold > 0

    onOpeningChanged: {
        if (opening && !held)
            list.waves.tear(0.9);
    }
    Component.onCompleted: {
        if (!held)
            box.waves.tear(0.9);
    }

    implicitWidth: Theme.launcherWidth
    implicitHeight: box.height + 16 + list.wanted

    function open(item: var, alternative: bool): void {
        if (!item)
            return;
        if (!grid)
            rows.currentItem?.hit();
        Panels.close();
        if (alternative && item.alternative)
            item.alternative();
        else
            item.open();
    }

    function move(step: int): void {
        const count = results.list.length;
        if (count > 0)
            view.currentIndex = (view.currentIndex + step + count) % count;
    }

    function switchTab(step: int): void {
        const tabs = results.tabs;
        Panels.tab = tabs[(tabs.indexOf(results.tab) + step + tabs.length) % tabs.length];
    }

    Results {
        id: results

        query: search.text
        onListChanged: {
            rows.currentIndex = 0;
            emoji.currentIndex = 0;
        }
    }

    Tube {
        id: list

        readonly property real wanted: results.list.length === 0 ? 52 : (root.grid ? emoji.height : rows.height) + 12

        // Out of the box and back into it: the last line of the picture is on its edge.
        y: Math.round((box.y - 16 - height + (1 - root.unfold) * (height / 2 + 20)) / 2) * 2
        width: parent.width
        height: Math.round(tall.value / 2) * 2
        warm: Math.max(0, Math.min(1, (root.unfold - 0.1) * 1.2))
        fault: 1.1
        place: Qt.point(0, y)
        held: root.held
        moving: root.unfold !== 1

        Surface {
            anchors.fill: parent
        }

        Spring {
            id: tall

            target: list.wanted
            stiffness: 500
            damping: 45
            precision: 0.05
        }

        // Clicks inside must not reach the area that closes the panel.
        MouseArea {
            anchors.fill: parent
        }

        Item {
            anchors.fill: parent
            clip: tall.running

            Found {
                id: rows

                x: 6
                y: 6
                visible: !root.grid && count > 0
                width: parent.width - 12
                height: Math.min(count, results.limit) * 58
                clip: count > results.limit
                items: root.grid ? [] : results.list
                come: root.unfold
                onOpened: (item, alternative) => root.open(item, alternative)
            }

            EmojiGrid {
                id: emoji

                x: 6
                y: 6
                visible: root.grid && count > 0
                width: parent.width - 12
                height: Math.min(5, Math.ceil(count / columns)) * cell
                model: root.grid ? results.list : []
                onOpened: item => root.open(item, false)
            }

            Label {
                x: 16
                height: 52
                visible: results.list.length === 0
                text: "Nothing found"
                color: Theme.textDim
            }
        }
    }

    Tube {
        id: box

        y: Math.round((parent.height - height + (1 - root.rise) * (height + root.room)) / 2) * 2
        width: parent.width
        height: 108
        warm: Math.max(0, Math.min(1, root.rise * 1.08))
        fault: 1.1
        place: Qt.point(0, y)
        held: root.held
        moving: root.rise !== 1

        Surface {
            anchors.fill: parent
            bright: true
        }

        MouseArea {
            anchors.fill: parent
        }

        Tabs {
            x: 12
            y: 12
            model: results.tabs.map(name => [name, root.names[name]])
            current: results.tab
            padding: 12
            onPicked: name => {
                Panels.tab = name;
                search.input.forceActiveFocus();
            }
        }

        Field {
            id: search

            x: 16
            y: 48
            width: parent.width - 32
            implicitHeight: 54
            zoom: 2
            placeholder: "Search"
            onAccepted: root.open(results.list[root.view.currentIndex], false)
            Component.onCompleted: input.forceActiveFocus()

            Keys.onPressed: event => {
                const ctrl = event.modifiers & Qt.ControlModifier;
                event.accepted = true;
                if (event.key === Qt.Key_Escape)
                    Panels.close();
                else if (event.key === Qt.Key_Up || ctrl && event.key === Qt.Key_P)
                    root.move(root.grid ? -emoji.columns : -1);
                else if (event.key === Qt.Key_Down || ctrl && event.key === Qt.Key_N)
                    root.move(root.grid ? emoji.columns : 1);
                else if (root.grid && event.key === Qt.Key_Left)
                    root.move(-1);
                else if (root.grid && event.key === Qt.Key_Right)
                    root.move(1);
                else if (event.key === Qt.Key_Tab)
                    root.switchTab(1);
                else if (event.key === Qt.Key_Backtab)
                    root.switchTab(-1);
                else if (ctrl && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter))
                    root.open(results.list[root.view.currentIndex], true);
                else if (event.key === Qt.Key_Delete && results.list[root.view.currentIndex]?.remove)
                    results.list[root.view.currentIndex].remove();
                else
                    event.accepted = false;
            }
        }
    }
}
