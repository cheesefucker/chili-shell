import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Services.SystemTray
import Quickshell.Widgets
import qs.components
import qs.services

// The menu of a tray icon. It comes from behind the bar while the pointer is on the icon.
Item {
    id: root

    // Where the bar ends, and the space the menu may take.
    required property real edge
    required property real upper
    required property real lower

    property SystemTrayItem item: null
    property bool shown: false
    property bool trayHovered: false
    property real center: 0
    readonly property real room: lower - upper - 2 * Daemon.frameRounding
    readonly property bool ready: shown && (pages.currentItem?.filled ?? false)
    property real progress: ready ? 1 : 0

    function show(next: SystemTrayItem, at: real): void {
        if (!next.hasMenu) {
            shown = false;
            return;
        }
        item = next;
        center = at;
        shown = true;
    }

    x: edge - width * (1 - progress)
    y: Math.max(upper + Daemon.frameRounding, Math.min(lower - Daemon.frameRounding - height, center - height / 2))
    width: pages.implicitWidth + 16
    height: pages.implicitHeight + 16
    visible: progress > 0

    onItemChanged: {
        if (item === null)
            shown = false;
    }

    Behavior on progress {
        Motion {
            duration: root.ready ? Theme.durationLong : Theme.durationShort
        }
    }
    Behavior on y {
        enabled: root.progress === 1

        Motion {
            duration: Theme.durationShort
        }
    }

    Timer {
        interval: 300
        running: root.shown && !root.trayHovered && !hover.hovered
        onTriggered: root.shown = false
    }

    HoverHandler {
        id: hover
    }

    Rectangle {
        anchors.fill: parent
        topRightRadius: 24
        bottomRightRadius: 24
        color: Theme.surface

        Fillet {
            y: -height
            rotation: 90
        }

        Fillet {
            y: parent.height
            rotation: 180
        }
    }

    StackView {
        id: pages

        readonly property var menu: root.item?.menu ?? null

        x: 8
        y: 8
        implicitWidth: currentItem?.implicitWidth ?? 0
        implicitHeight: currentItem?.implicitHeight ?? 0
        pushEnter: null
        pushExit: null
        popEnter: null
        popExit: null

        function reset(): void {
            clear();
            if (menu !== null)
                push(page, {
                    handle: menu
                });
        }

        onMenuChanged: reset()
        Component.onCompleted: reset()
    }

    // The next time it starts from the first page.
    Connections {
        target: root

        function onVisibleChanged(): void {
            if (!root.visible && pages.depth > 1)
                pages.pop(null);
        }
    }

    Component {
        id: page

        Flickable {
            id: list

            required property QsMenuHandle handle
            readonly property bool filled: opener.children.values.length > 0

            implicitWidth: 248
            implicitHeight: Math.min(column.implicitHeight, root.room - 16)
            contentHeight: column.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            clip: contentHeight > height

            QsMenuOpener {
                id: opener

                menu: list.handle
            }

            Column {
                id: column

                width: parent.width

                Entry {
                    visible: list.StackView.index > 0
                    width: column.width
                    symbol: "chevron_left"
                    text: Tr.t("Back")
                    onClicked: pages.pop()
                }

                Repeater {
                    model: opener.children

                    Item {
                        id: slot

                        required property QsMenuEntry modelData

                        width: column.width
                        height: modelData.isSeparator ? 9 : entry.height

                        Rectangle {
                            visible: slot.modelData.isSeparator
                            anchors.centerIn: parent
                            width: parent.width - 24
                            height: 1
                            color: Theme.surfaceContainerHighest
                        }

                        Entry {
                            id: entry

                            visible: !slot.modelData.isSeparator
                            width: parent.width
                            enabled: slot.modelData.enabled
                            text: slot.modelData.text
                            image: slot.modelData.icon
                            nested: slot.modelData.hasChildren
                            symbol: {
                                const checked = slot.modelData.checkState === Qt.Checked;
                                if (slot.modelData.buttonType === QsMenuButtonType.CheckBox)
                                    return checked ? "check_box" : "check_box_outline_blank";
                                if (slot.modelData.buttonType === QsMenuButtonType.RadioButton)
                                    return checked ? "radio_button_checked" : "radio_button_unchecked";
                                return "";
                            }
                            onClicked: {
                                if (nested) {
                                    pages.push(page, {
                                        handle: slot.modelData
                                    });
                                } else {
                                    slot.modelData.triggered();
                                    root.shown = false;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    component Entry: Rectangle {
        id: entry

        property string text
        property string symbol
        property string image
        property bool nested: false
        signal clicked

        height: 38
        radius: 16
        color: area.containsMouse ? Theme.surfaceContainerHigh : "transparent"
        opacity: enabled ? 1 : 0.45

        Row {
            id: lead

            x: 12
            height: parent.height
            spacing: 10
            rightPadding: entry.symbol !== "" || entry.image !== "" ? 10 : 0

            Icon {
                visible: text !== ""
                height: parent.height
                text: entry.symbol
                color: Theme.primary
            }

            IconImage {
                visible: entry.image !== ""
                anchors.verticalCenter: parent.verticalCenter
                implicitSize: 18
                source: entry.image
            }
        }

        Label {
            x: lead.x + lead.width
            width: parent.width - x - (entry.nested ? 36 : 12)
            height: parent.height
            text: entry.text
            textFormat: Text.PlainText
            font.pixelSize: 14
            font.weight: Font.Medium
            elide: Text.ElideRight
        }

        Icon {
            visible: entry.nested
            x: parent.width - width - 10
            height: parent.height
            text: "chevron_right"
            color: Theme.textDim
        }

        MouseArea {
            id: area

            anchors.fill: parent
            hoverEnabled: true
            onClicked: entry.clicked()
        }
    }
}
