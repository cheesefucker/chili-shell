import QtQuick
import qs.services

// Where a block of the dashboard falls on the grid, as the windows on their workspaces in the
// overview. The trace lies still on the grid, at the point of the block rounded to its cells, and
// the block floats above it and turns to the pointer on its own.
Item {
    id: root

    required property Item target
    readonly property bool shown: target !== null && target.seen && target.jumps
    readonly property bool lit: shown && (target.hovered || target.taken)
    readonly property color tone: lit ? Theme.accent : Theme.textDim
    // The grid is 16 to a cell, and a block stands on its points.
    readonly property int cell: 16
    readonly property rect far: shown ? Qt.rect(Math.round(target.x / cell) * cell, Math.round(target.y / cell) * cell, target.width, target.height) : Qt.rect(0, 0, 0, 0)

    visible: shown && target.lit > 0.05
    opacity: shown ? target.lit : 0

    // The cells of the grid under the trace are lit.
    Rectangle {
        x: root.far.x
        y: root.far.y
        width: root.far.width
        height: root.far.height
        radius: Theme.corner
        color: Qt.alpha(root.tone, root.lit ? 0.07 : 0.035)
        border.width: 1
        border.color: Qt.alpha(root.tone, 0.55)
    }
}