import QtQuick
import qs.services

// Where a block of the dashboard falls on the grid, as the windows on their workspaces in the
// overview. The eye is where the pointer is, and the grid lies deeper than the blocks: the
// farther from the pointer, the more the trace slides from under its block. Threads go from the
// corners of the block, as it is turned, to the corners of its trace.
Item {
    id: root

    required property Item target
    required property point eye
    // How much nearer the blocks are than the grid.
    property real depth: 0.06
    readonly property bool shown: target !== null && target.seen && target.jumps
    readonly property bool lit: shown && (target.hovered || target.taken)
    readonly property real shrink: 1 - depth * (1 + (shown ? target.lift : 0))
    // The block as it is now, swollen or shrunk around its middle.
    readonly property rect near: shown ? Qt.rect(target.x + target.width * (1 - target.scale) / 2, target.y + target.height * (1 - target.scale) / 2, target.width * target.scale, target.height * target.scale) : Qt.rect(0, 0, 0, 0)
    readonly property rect far: Qt.rect(eye.x + (near.x - eye.x) * shrink, eye.y + (near.y - eye.y) * shrink, near.width * shrink, near.height * shrink)
    readonly property color tone: lit ? Theme.accent : Theme.textDim

    visible: shown && target.lit > 0.05
    opacity: shown ? target.lit : 0

    // The cells of the grid under the trace are lit.
    Rectangle {
        x: root.far.x
        y: root.far.y
        width: root.far.width
        height: root.far.height
        radius: Theme.corner * root.shrink
        color: Qt.alpha(root.tone, root.lit ? 0.07 : 0.035)
        border.width: 1
        border.color: Qt.alpha(root.tone, 0.55)
    }

    Repeater {
        model: 4

        Item {
            required property int index
            readonly property point low: Qt.point(root.far.x + index % 2 * root.far.width, root.far.y + (index > 1 ? root.far.height : 0))
            readonly property point upper: root.shown ? root.target.corner(index, root.target.pose) : low

            Rectangle {
                x: parent.low.x
                y: parent.low.y - 0.5
                width: Math.hypot(parent.upper.x - parent.low.x, parent.upper.y - parent.low.y)
                height: 1
                transformOrigin: Item.Left
                rotation: Math.atan2(parent.upper.y - parent.low.y, parent.upper.x - parent.low.x) * 180 / Math.PI
                antialiasing: true
                color: root.tone
                opacity: 0.6
            }

            Rectangle {
                x: Math.round(parent.low.x - 2)
                y: Math.round(parent.low.y - 2)
                width: 4
                height: 4
                color: root.tone
            }
        }
    }
}
