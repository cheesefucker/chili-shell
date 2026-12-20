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
    readonly property color plate: bright ? Theme.text : Theme.surface
    readonly property color ink: bright ? Theme.surface : kind === "letter" ? Theme.text : Theme.textDim

    readonly property real sunk: Math.round(Math.max(0, press.value) * 2) * 2

    color: press.value > 0.4 ? Theme.accent : plate
    radius: Theme.radius
    border.width: 1
    border.color: bright ? Theme.text : kind === "letter" ? Theme.textDim : Theme.low

    Spring {
        id: press

        target: root.down ? 1 : 0
        stiffness: root.down ? 1400 : 320
        damping: root.down ? 50 : 15
        precision: 0.01
    }

    Label {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: root.sunk
        visible: !root.spec.icon
        text: root.label
        color: press.value > 0.4 ? Theme.surface : root.ink
        zoom: root.kind === "letter" ? Math.max(1, Math.min(3, Math.floor(Math.min(root.height * 0.5, root.width * 0.7) / 16))) : 1
    }

    Icon {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: root.sunk
        visible: !!root.spec.icon
        text: root.locked ? "shift_lock" : root.spec.icon ?? ""
        color: press.value > 0.4 ? Theme.surface : root.ink
        zoom: Math.min(root.height, root.width) > 90 ? 2 : 1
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
    }
}
