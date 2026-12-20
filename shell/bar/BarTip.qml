import QtQuick
import qs.components
import qs.effects
import qs.services

// Tells what is under the pointer on the bar.
Rectangle {
    id: root

    required property Bar bar
    // Where the bar ends.
    required property real edge
    property string shown

    x: Math.round((edge - 10 + 20 * out.value) / 2) * 2
    y: Math.round((bar.at - height / 2) / 2) * 2
    width: Math.round(label.width / 2 * Math.max(0, Math.min(1, out.value))) * 2 + 16
    height: 28
    radius: Theme.radius
    color: Theme.text
    visible: out.value > 0.05
    clip: true

    Spring {
        id: out

        target: root.bar.pointed !== null && root.bar.pointed.tip !== "" ? 1 : 0
        stiffness: 600
        damping: 48
    }

    // The text stays while the plate goes away.
    Binding {
        target: root
        property: "shown"
        value: root.bar.pointed?.tip ?? ""
        when: (root.bar.pointed?.tip ?? "") !== ""
        restoreMode: Binding.RestoreNone
    }

    Label {
        id: label

        x: 8
        height: parent.height
        width: Math.min(implicitWidth, 420)
        text: root.shown
        textFormat: Text.PlainText
        color: Theme.surface
        elide: Text.ElideRight
    }
}
