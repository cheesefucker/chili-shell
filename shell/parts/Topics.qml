import QtQuick
import qs.components
import qs.effects
import qs.services


// The themes of the dashboard. The wheel and the arrows go through them.
Part {
    id: root

    readonly property var shown: Panels.themes
    readonly property real cell: (width - 12) / shown.length

    WheelHandler {
        property real rolled: 0

        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            rolled += event.angleDelta.y;
            if (Math.abs(rolled) < 120)
                return;
            Panels.turn(rolled > 0 ? -1 : 1);
            rolled = 0;
        }
    }

    Spring {
        id: at

        target: Math.max(0, root.shown.findIndex(theme => theme.name === Panels.theme)) * root.cell
        stiffness: 420
        damping: 36
        precision: 0.05
    }

    Charge {
        x: 6 + Math.round(at.value / 2) * 2
        y: 6
        width: root.cell
        height: parent.height - 12
        corner: 10
    }

    Repeater {
        model: root.shown

        Item {
            id: tab

            required property var modelData
            required property int index
            readonly property bool active: modelData.name === Panels.theme

            x: 6 + index * root.cell
            y: 6
            width: root.cell
            height: root.height - 12

            Rectangle {
                anchors.fill: parent
                radius: 10
                color: Theme.hover
                visible: area.containsMouse && !tab.active
            }

            Row {
                anchors.centerIn: parent
                spacing: 10

                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    text: tab.modelData.icon
                    color: tab.active || area.containsMouse ? Theme.text : Theme.dull
                }

                Words {
                    anchors.verticalCenter: parent.verticalCenter
                    text: tab.modelData.name
                    color: tab.active || area.containsMouse ? Theme.text : Theme.dull
                }
            }

            MouseArea {
                id: area

                anchors.fill: parent
                hoverEnabled: true
                onClicked: Panels.choose(tab.modelData.name)
            }
        }
    }
}
