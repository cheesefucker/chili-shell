import QtQuick
import qs.effects
import Quickshell.Services.SystemTray
import qs.services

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

    Stamp {
        anchors.centerIn: parent
        anchors.horizontalCenterOffset: root.lean
        size: 22
        ink: root.hovered ? Theme.text : Theme.dull
        source: root.modelData.icon
    }
}
