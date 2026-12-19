import QtQuick
import QtQuick.Layouts
import Quickshell.Services.SystemTray
import Quickshell.Widgets

IconImage {
    id: root

    required property SystemTrayItem modelData
    required property var window

    Layout.alignment: Qt.AlignHCenter
    implicitSize: 20
    source: modelData.icon

    function openMenu(): void {
        const point = mapToItem(null, width + 12, 0);
        modelData.display(window, point.x, point.y);
    }

    MouseArea {
        anchors.fill: parent
        anchors.margins: -6
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
        onClicked: event => {
            if (event.button === Qt.MiddleButton)
                root.modelData.secondaryActivate();
            else if (root.modelData.hasMenu && (event.button === Qt.RightButton || root.modelData.onlyMenu))
                root.openMenu();
            else
                root.modelData.activate();
        }
    }
}
