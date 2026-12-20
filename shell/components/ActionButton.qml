import QtQuick
import qs.effects
import qs.services

// A big round button with a halo around the chosen one.
Item {
    id: root

    property string icon
    property string title
    property real zoom: 1.4
    property bool current: false
    property bool warning: false
    signal clicked
    signal hovered

    implicitWidth: 92 * zoom
    implicitHeight: 84 * zoom

    onWarningChanged: {
        if (warning)
            waves.spawn(button.width / 2, 34, 1.6, Theme.error);
    }

    Waves {
        id: waves
    }

    ModeButton {
        id: button

        width: 92
        transformOrigin: Item.TopLeft
        scale: root.zoom
        icon: root.icon
        title: root.title
        textSize: 11
        active: root.current || root.warning
        pulsing: root.warning
        tone: root.warning ? Theme.error : Theme.primary
        waves: waves
        onClicked: root.clicked()
    }

    HoverHandler {
        onHoveredChanged: {
            if (hovered)
                root.hovered();
        }
    }
}
