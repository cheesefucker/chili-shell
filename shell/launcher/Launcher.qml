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
            clipboard: "Clipboard",
            emoji: "Emoji",
            commands: "Commands"
        })
    readonly property bool grid: results.tab === "emoji"
    readonly property Item view: grid ? emoji : rows

    width: Theme.launcherWidth
    height: box.height + 14 + list.wanted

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

        readonly property real wanted: results.list.length === 0 ? 56 : (root.grid ? emoji.height : rows.height) + 20

        anchors {
            bottom: box.top
            bottomMargin: 14
        }
        width: parent.width
        height: tall.value
        radius: 28
        clip: tall.running

        Spring {
            id: tall

            target: list.wanted
            stiffness: 260
            damping: 21
            precision: 0.05
        }

        // Clicks inside must not reach the area that closes the panel.
        MouseArea {
            anchors.fill: parent
        }

        Found {
            id: rows

            x: 10
            y: 10
            visible: !root.grid && count > 0
            width: parent.width - 20
            height: Math.min(count, results.limit) * 64 - 4
            clip: count > results.limit
            model: root.grid ? [] : results.list
            onOpened: (item, alternative) => root.open(item, alternative)
        }

        EmojiGrid {
            id: emoji

            x: 10
            y: 10
            visible: root.grid && count > 0
            width: parent.width - 20
            height: Math.min(5, Math.ceil(count / columns)) * cell
            model: root.grid ? results.list : []
            onOpened: item => root.open(item, false)
        }

        Label {
            x: 22
            height: 56
            visible: results.list.length === 0
            text: `// ${Tr.t("Nothing found")}`
            color: Theme.textDim
        }
    }

    Surface {
        id: box

        anchors.bottom: parent.bottom
        width: parent.width
        height: 122
        radius: 28

        MouseArea {
            anchors.fill: parent
        }

        Tabs {
            x: 12
            y: 12
            model: results.tabs.map(name => [name, Tr.t(root.names[name])])
            current: results.tab
            onPicked: name => {
                Panels.tab = name;
                search.input.forceActiveFocus();
            }
        }

        Digits {
            anchors {
                right: parent.right
                rightMargin: 20
            }
            y: 19
            cell: 4
            text: results.list.length
        }

        Field {
            id: search

            x: 10
            y: 54
            width: parent.width - 20
            icon: "search"
            placeholder: Tr.t("Search")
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
