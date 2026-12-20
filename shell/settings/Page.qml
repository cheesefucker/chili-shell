import QtQuick
import qs.components
import qs.effects
import qs.services

// One page: its name, its parts in a row, and the settings below. Or what was found.
Item {
    id: root

    property string name
    property string query
    property Waves waves: null
    readonly property bool searching: query.trim() !== ""
    readonly property var page: Pages.pages[name]
    readonly property bool whole: !searching && page.source !== undefined
    readonly property var parts: searching ? Pages.find(query) : Pages.parts(name)

    // The part at the top of the view. At the end it is the last one that was asked for.
    property int asked: -1
    readonly property int current: {
        if (asked >= 0)
            return asked;
        let last = 0;
        for (let i = 0; i < sections.count; i++) {
            if ((sections.itemAt(i)?.y ?? 0) <= view.contentY + 40)
                last = i;
        }
        return last;
    }

    function go(index: int): void {
        const section = sections.itemAt(index);
        if (!section)
            return;
        asked = index;
        moving.to = Math.max(0, Math.min(view.contentHeight - view.height, section.y - 4));
        moving.restart();
        section.flash();
    }

    onNameChanged: rewind()
    onQueryChanged: rewind()

    function rewind(): void {
        moving.stop();
        asked = -1;
        view.contentY = 0;
    }

    Icon {
        x: 22
        y: 16
        height: 44
        text: root.searching ? "search" : root.page.icon
        zoom: 2
        color: Theme.accent
    }

    Words {
        x: 78
        y: 16
        width: parent.width - x - 60
        height: 44
        text: root.searching ? `${root.parts.reduce((sum, part) => sum + part.rows.length, 0)} found` : root.page.title
        zoom: 2
        elide: Text.ElideRight
    }

    Tabs {
        id: tabs

        x: 18
        y: 70
        visible: !root.searching && !root.whole && root.parts.length > 1
        model: visible ? root.parts.map((part, index) => [String(index), part.title]) : []
        current: String(root.current)
        onPicked: index => root.go(Number(index))
    }

    Rule {
        id: line

        x: 14
        y: tabs.visible ? 108 : 72
        width: parent.width - 28
    }

    // Something went wrong with the file.
    Label {
        id: trouble

        x: 22
        y: line.y + 8
        width: parent.width - 44
        visible: text !== ""
        text: Prefs.trouble
        textFormat: Text.PlainText
        color: Theme.error
        wrapMode: Text.Wrap
    }

    Loader {
        anchors {
            fill: parent
            topMargin: line.y + 6
            margins: 12
        }
        active: root.whole
        source: root.whole ? Qt.resolvedUrl(`../parts/${root.page.source}.qml`) : ""
        onLoaded: item.waves = root.waves
    }

    Flickable {
        id: view

        anchors {
            fill: parent
            topMargin: line.y + (trouble.visible ? trouble.height + 16 : 8)
            leftMargin: 18
            rightMargin: 18
            bottomMargin: 10
        }
        visible: !root.whole
        clip: true
        contentHeight: list.height + 20
        boundsBehavior: Flickable.DragOverBounds
        onMovementStarted: root.asked = -1

        NumberAnimation on contentY {
            id: moving

            running: false
            duration: 260
            easing.type: Easing.OutCubic
        }

        // Takes the focus from a field.
        MouseArea {
            width: view.width
            height: Math.max(view.height, view.contentHeight)
            onPressed: event => {
                root.forceActiveFocus();
                event.accepted = false;
            }
        }

        Column {
            id: list

            width: view.width - 8
            spacing: 18

            Repeater {
                id: sections

                model: root.whole ? [] : root.parts

                Section {
                    required property var modelData

                    width: list.width
                    part: modelData
                    waves: root.waves
                }
            }
        }
    }

    // How far it is.
    Rectangle {
        x: parent.width - 11
        y: view.y + view.visibleArea.yPosition * view.height
        width: 3
        height: view.visibleArea.heightRatio * view.height
        radius: 1.5
        color: view.moving ? Theme.accent : Theme.textDim
        visible: view.visible && view.visibleArea.heightRatio < 0.999
    }

    Words {
        anchors.horizontalCenter: parent.horizontalCenter
        y: view.y + 60
        visible: root.searching && root.parts.length === 0
        text: "Nothing found"
        color: Theme.textDim
    }
}
