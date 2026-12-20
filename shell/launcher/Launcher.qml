import QtQuick
import qs.components
import qs.effects
import qs.services

// The laptop launcher: what was found in one popup, and the search box in another one below.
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

    implicitWidth: Theme.launcherWidth
    implicitHeight: box.height + 14 + list.wanted

    function open(item: var, alternative: bool): void {
        if (!item)
            return;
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

    Surface {
        id: list

        readonly property real wanted: results.list.length === 0 ? 44 : (root.grid ? emoji.height : rows.height) + 4

        anchors {
            bottom: box.top
            bottomMargin: 14
        }
        width: parent.width
        height: Math.round(tall.value / 2) * 2
        clip: tall.running

        Spring {
            id: tall

            target: list.wanted
            stiffness: 320
            damping: 26
            precision: 0.05
        }

        // Clicks inside must not reach the area that closes the panel.
        MouseArea {
            anchors.fill: parent
        }

        Found {
            id: rows

            x: 2
            y: 2
            visible: !root.grid && count > 0
            width: parent.width - 4
            height: Math.min(count, results.limit) * 50
            clip: count > results.limit
            model: root.grid ? [] : results.list
            onOpened: (item, alternative) => root.open(item, alternative)
        }

        EmojiGrid {
            id: emoji

            x: 2
            y: 2
            visible: root.grid && count > 0
            width: parent.width - 4
            height: Math.min(5, Math.ceil(count / columns)) * cell
            model: root.grid ? results.list : []
            onOpened: item => root.open(item, false)
        }

        Label {
            x: 16
            height: 44
            visible: results.list.length === 0
            text: "Nothing found"
            color: Theme.textDim
        }
    }

    Surface {
        id: box

        anchors.bottom: parent.bottom
        width: parent.width
        height: 88
        lit: true

        MouseArea {
            anchors.fill: parent
        }

        Tabs {
            x: 2
            y: 2
            model: results.tabs.map(name => [name, root.names[name]])
            current: results.tab
            padding: 9
            onPicked: name => {
                Panels.tab = name;
                search.input.forceActiveFocus();
            }
        }

        Rectangle {
            x: 2
            y: 28
            width: parent.width - 4
            height: 2
            color: Theme.textDim
        }

        Label {
            anchors {
                right: parent.right
                rightMargin: 12
            }
            y: 2
            height: 26
            text: results.list.length
            color: Theme.accent
        }

        Field {
            id: search

            x: 14
            y: 32
            width: parent.width - 28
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
