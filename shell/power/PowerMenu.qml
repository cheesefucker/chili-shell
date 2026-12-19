import qs.components

ActionPanel {
    id: root

    count: row.actions.length
    onActivated: row.press(row.actions[current])

    PowerActions {
        id: row

        current: root.current
    }
}
