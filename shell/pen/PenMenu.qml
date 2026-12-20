import QtQuick
import Quickshell
import qs.components
import qs.services

// What a pen is good for: notes and drawing on the screen.
ActionPanel {
    id: root

    readonly property var actions: [
        {
            icon: "stylus_note",
            title: "Note",
            run: () => Apps.start(["sh", "-c", Daemon.pen.notes], "")
        },
        {
            icon: "draw",
            title: "Draw",
            run: () => Screenshot.take("screen")
        },
        {
            icon: "ink_selection",
            title: "Region",
            run: () => Screenshot.take("region")
        }
    ]

    function press(index: int): void {
        Panels.close();
        actions[index].run();
    }

    count: actions.length
    onActivated: press(current)

    Row {
        spacing: 2

        Repeater {
            model: root.actions

            Tile {
                required property var modelData
                required property int index

                width: 112
                height: 112
                icon: modelData.icon
                title: modelData.title
                active: index === root.current
                onClicked: root.press(index)
                onEntered: root.current = index
            }
        }
    }
}
