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
            title: Tr.t("Note"),
            run: () => Apps.start(["sh", "-c", Daemon.pen.notes], "")
        },
        {
            icon: "draw",
            title: Tr.t("Draw on screen"),
            run: () => Screenshot.take("screen")
        },
        {
            icon: "ink_selection",
            title: Tr.t("Part of screen"),
            run: () => Screenshot.take("region")
        }
    ]

    function press(index: int): void {
        Panels.close();
        actions[index].run();
    }

    title: Tr.t("Pen")
    count: actions.length
    onActivated: press(current)

    Row {
        Repeater {
            model: root.actions

            ActionButton {
                required property var modelData
                required property int index

                icon: modelData.icon
                title: modelData.title
                current: index === root.current
                onClicked: root.press(index)
                onHovered: root.current = index
            }
        }
    }
}
