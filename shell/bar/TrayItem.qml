import QtQuick
import qs.effects
import Quickshell.Services.SystemTray
import Quickshell.Widgets

BarItem {
    id: root

    required property SystemTrayItem modelData
    required property TrayMenu menu

    function openMenu(): void {
        menu.show(modelData, middle);
    }

    tip: modelData.hasMenu ? "" : modelData.tooltipTitle || modelData.title
    onClicked: button => {
        if (button === Qt.MiddleButton)
            modelData.secondaryActivate();
        else if (modelData.hasMenu && (button === Qt.RightButton || modelData.onlyMenu))
            openMenu();
        else
            modelData.activate();
    }

    HoverHandler {
        onHoveredChanged: {
            if (hovered)
                root.openMenu();
        }
    }

    IconImage {
        id: picture

        anchors.centerIn: parent
        anchors.horizontalCenterOffset: root.lean
        implicitSize: 22
        source: root.modelData.icon
    }

    Cover {
        anchors.fill: picture
        picture: picture
        tone: 0.3
    }
}
