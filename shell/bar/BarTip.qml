import QtQuick
import qs.components
import qs.effects
import qs.services

// Tells what is under the pointer on the bar.
Surface {
    id: root

    required property Bar bar
    property string shown

    x: 34 + 64 * out.value + (bar.x + bar.parent.x)
    y: Math.round(bar.at - height / 2)
    width: label.implicitWidth + 32
    height: 40
    radius: 20
    color: Theme.surfaceContainerHighest
    opacity: Math.max(0, Math.min(1, out.value * 1.4 - 0.2))
    visible: opacity > 0
    scale: 0.6 + 0.4 * out.value
    transformOrigin: Item.Left

    Spring {
        id: out

        target: root.bar.pointed !== null && root.bar.pointed.tip !== "" ? 1 : 0
        stiffness: 260
        damping: 20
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

        anchors.centerIn: parent
        width: Math.min(implicitWidth, 420)
        text: root.shown
        textFormat: Text.PlainText
        elide: Text.ElideRight
    }
}
