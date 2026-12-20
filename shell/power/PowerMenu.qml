import qs.components
import qs.services

ActionPanel {
    id: root

    title: Tr.t("Power")
    hint: row.armed !== "" ? Tr.t("Once more") : ""
    count: row.actions.length
    onActivated: row.press(row.actions[current])

    PowerActions {
        id: row

        current: root.current
        onHovered: index => root.current = index
    }
}
