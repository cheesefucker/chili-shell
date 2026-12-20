import QtQuick
import qs.components
import qs.effects
import qs.services

Rectangle {
    id: root

    required property var spec
    property bool down: false
    property bool engaged: false
    property bool locked: false
    property bool upper: false
    readonly property string kind: spec.kind ?? "letter"
    readonly property string label: upper && spec.key?.length === 1 ? spec.label.toUpperCase() : spec.label ?? ""

    readonly property bool bright: engaged || kind === "primary"
    readonly property color plate: bright ? Theme.primary : kind === "letter" ? Theme.surfaceContainerHigh : Theme.surfaceContainer
    readonly property color ink: bright ? Theme.surface : kind === "letter" ? Theme.text : Theme.textDim

    radius: Math.min(height / 2, 14 + 16 * Math.max(0, press.value))
    color: Theme.mix(plate, bright ? Theme.text : Theme.primary, Math.max(0, Math.min(1, press.value)) * 0.55)
    scale: 1 - 0.12 * press.value

    Spring {
        id: press

        target: root.down ? 1 : 0
        stiffness: root.down ? 1400 : 320
        damping: root.down ? 50 : 15
        precision: 0.01
    }

    Label {
        anchors.centerIn: parent
        visible: !root.spec.icon
        text: root.label
        color: root.ink
        font.weight: Font.Medium
        font.pixelSize: {
            const size = root.kind === "letter" ? 0.34 : 0.23;
            return Math.max(11, Math.min(root.height * size, root.width * (root.kind === "letter" ? 0.6 : 0.3)));
        }
    }

    Icon {
        anchors.centerIn: parent
        visible: !!root.spec.icon
        text: root.locked ? "shift_lock" : root.spec.icon ?? ""
        filled: root.engaged
        color: root.ink
        font.pixelSize: Math.min(root.height * 0.36, root.width * 0.6)
    }

    Label {
        anchors {
            top: parent.top
            right: parent.right
            topMargin: 5
            rightMargin: 8
        }
        visible: root.spec.hint !== undefined
        text: root.spec.hint ?? ""
        color: Theme.textDim
        font.pixelSize: Math.max(9, root.height * 0.16)
        font.weight: Font.Normal
    }
}
