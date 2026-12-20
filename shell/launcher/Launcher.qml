import QtQuick
import qs.components
import qs.services

// The laptop launcher: the best match is at the top, the search box is at the bottom.
BottomPanel {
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
    height: column.implicitHeight + 20 + 14 + Daemon.frameThickness

    Behavior on height {
        Motion {
            duration: Theme.durationShort
        }
    }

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

    // Clicks inside must not reach the area that closes the panel.
    MouseArea {
        anchors.fill: parent
    }

    Column {
        id: column

        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            margins: 20
        }
        spacing: 12

        ListView {
            id: rows

            visible: !root.grid && count > 0
            width: parent.width
            height: Math.min(count, results.limit) * 68 - 4
            spacing: 4
            clip: count > results.limit
            boundsBehavior: Flickable.StopAtBounds
            model: root.grid ? [] : results.list
            highlightMoveDuration: 0

            delegate: ResultRow {
                width: rows.width
                selected: ListView.isCurrentItem
                onHovered: rows.currentIndex = index
                onOpened: root.open(modelData, false)
            }
        }

        EmojiGrid {
            id: emoji

            visible: root.grid && count > 0
            width: parent.width
            height: Math.min(5, Math.ceil(count / columns)) * cell
            model: root.grid ? results.list : []
            onOpened: item => root.open(item, false)
        }

        Label {
            visible: results.list.length === 0
            width: parent.width
            height: 64
            horizontalAlignment: Text.AlignHCenter
            text: Tr.t("Nothing found")
            color: Theme.textDim
        }

        Row {
            spacing: 8

            Repeater {
                model: results.tabs

                Tag {
                    required property string modelData

                    text: Tr.t(root.names[modelData])
                    size: 13
                    active: results.tab === modelData
                    interactive: true
                    onClicked: {
                        Panels.tab = modelData;
                        search.input.forceActiveFocus();
                    }
                }
            }
        }

        Field {
            id: search

            width: parent.width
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
