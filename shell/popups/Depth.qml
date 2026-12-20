import QtQuick
import qs.effects
import qs.services

// The place of a block of the dashboard on the far plane, and the threads that hold the block
// over it, as the windows over their workspaces in the overview. The eye is in the middle of the
// screen: the farther a block is from it, the more of its depth is seen. In the hand it rises.
Item {
    id: root

    required property Item target
    required property point eye
    readonly property bool shown: target !== null && target.seen
    readonly property bool lit: shown && (target.hovered || target.dragging)
    readonly property real shrink: 1 - rise.value
    readonly property rect near: shown ? Qt.rect(target.x, target.y, target.width, target.height) : Qt.rect(0, 0, 0, 0)
    readonly property rect far: Qt.rect(eye.x + (near.x - eye.x) * shrink, eye.y + (near.y - eye.y) * shrink, near.width * shrink, near.height * shrink)
    readonly property color tone: lit ? Theme.accent : Theme.textDim

    visible: shown && target.lit > 0
    opacity: shown ? target.lit : 0

    Spring {
        id: rise

        target: root.shown ? 0.035 + 0.045 * root.target.lift : 0.035
        value: 0.035
        stiffness: 260
        damping: 24
        precision: 0.0005
    }

    Rectangle {
        x: root.far.x
        y: root.far.y
        width: root.far.width
        height: root.far.height
        radius: Theme.corner * root.shrink
        color: Qt.alpha(Theme.surface, 0.5)
        border.width: 2
        border.color: root.tone
    }

    Repeater {
        model: 4

        Rectangle {
            required property int index
            readonly property real side: index % 2
            readonly property real edge: index > 1 ? 1 : 0
            readonly property point low: Qt.point(root.far.x + side * root.far.width, root.far.y + edge * root.far.height)
            readonly property point upper: Qt.point(root.near.x + side * root.near.width, root.near.y + edge * root.near.height)

            x: low.x
            y: low.y - 0.75
            width: Math.hypot(upper.x - low.x, upper.y - low.y)
            height: 1.5
            transformOrigin: Item.Left
            rotation: Math.atan2(upper.y - low.y, upper.x - low.x) * 180 / Math.PI
            antialiasing: true
            color: root.tone
            opacity: 0.8
        }
    }
}
