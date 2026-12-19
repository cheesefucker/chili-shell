import QtQuick
import qs.components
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

    radius: down ? Math.min(height / 2, 30) : 14
    color: {
        if (down)
            return Theme.primaryContainer;
        if (engaged || kind === "primary")
            return Theme.primary;
        return kind === "special" ? Theme.secondaryContainer : Theme.surfaceContainerHigh;
    }
    readonly property color ink: {
        if (down)
            return Theme.primaryContainerText;
        if (engaged || kind === "primary")
            return Theme.primaryText;
        return kind === "special" ? Theme.secondaryContainerText : Theme.text;
    }

    Behavior on radius {
        NumberAnimation {
            duration: 90
        }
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
