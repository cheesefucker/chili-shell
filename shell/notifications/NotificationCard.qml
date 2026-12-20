import QtQuick
import QtQuick.Layouts
import Quickshell.Services.Notifications
import Quickshell.Widgets
import qs.components
import qs.services

// Swipe it away, or tap for its default action.
Item {
    id: root

    required property var notification
    property bool expanded: false
    // Part of a block that has a background and moves by itself.
    property bool attached: false
    property real swipe: 0
    readonly property alias hovered: hover.hovered
    readonly property bool urgent: notification?.urgency === NotificationUrgency.Critical
    readonly property date time: Notifications.arrived[notification?.id] ?? new Date()
    readonly property var buttons: (notification?.actions ?? []).filter(action => action.identifier !== "default" && action.text)

    implicitHeight: card.implicitHeight

    Rectangle {
        id: card

        x: root.attached ? 0 : root.swipe
        width: parent.width
        implicitHeight: content.implicitHeight + 28
        radius: 22
        color: root.attached ? "transparent" : root.urgent ? Theme.primaryContainer : Theme.surfaceContainer
        opacity: 1 - Math.min(1, Math.abs(x) / width)

        HoverHandler {
            id: hover
        }

        TapHandler {
            acceptedButtons: Qt.LeftButton
            onTapped: Notifications.activate(root.notification)
        }

        TapHandler {
            acceptedButtons: Qt.MiddleButton
            onTapped: root.notification.dismiss()
        }

        DragHandler {
            target: null
            yAxis.enabled: false
            onActiveTranslationChanged: {
                if (active)
                    root.swipe = root.attached ? Math.max(0, activeTranslation.x) : activeTranslation.x;
            }
            onActiveChanged: {
                if (active)
                    return;
                if (Math.abs(root.swipe) > card.width * 0.3)
                    root.notification.dismiss();
                else
                    back.restart();
            }
        }

        NumberAnimation {
            id: back

            target: root
            property: "swipe"
            to: 0
            duration: Theme.durationShort
        }

        RowLayout {
            id: content

            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
                margins: 14
            }
            spacing: 14

            Rectangle {
                Layout.alignment: Qt.AlignTop
                implicitWidth: 44
                implicitHeight: 44
                radius: 14
                color: root.urgent ? Theme.error : Theme.surfaceContainerHighest

                Icon {
                    anchors.centerIn: parent
                    visible: picture.status !== Image.Ready
                    text: root.urgent ? "priority_high" : "notifications"
                    color: root.urgent ? Theme.surface : Theme.primary
                    font.pixelSize: 24
                }

                ClippingRectangle {
                    readonly property bool photo: !!root.notification?.image

                    anchors.centerIn: parent
                    width: photo ? 44 : 30
                    height: width
                    radius: photo ? 14 : 0
                    color: "transparent"

                    Image {
                        id: picture

                        anchors.fill: parent
                        source: root.notification ? Notifications.icon(root.notification) : ""
                        sourceSize: Qt.size(88, 88)
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Label {
                        Layout.fillWidth: true
                        text: root.notification?.summary || root.notification?.appName || ""
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                    }

                    Label {
                        text: Time.clock(root.time)
                        color: Theme.textDim
                        font.pixelSize: 12
                        font.weight: Font.Normal
                    }
                }

                Label {
                    Layout.fillWidth: true
                    visible: text !== ""
                    // Pictures inside the text could be loaded from the network.
                    text: (root.notification?.body ?? "").replace(/<img[^>]*>/gi, "")
                    textFormat: Text.StyledText
                    color: Theme.textDim
                    linkColor: Theme.primary
                    font.pixelSize: 13
                    font.weight: Font.Normal
                    wrapMode: Text.Wrap
                    maximumLineCount: root.expanded ? 12 : 3
                    elide: Text.ElideRight
                    onLinkActivated: link => Qt.openUrlExternally(link)
                }

                Flow {
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    visible: root.buttons.length > 0
                    spacing: 8

                    Repeater {
                        model: root.buttons

                        Tag {
                            required property var modelData

                            interactive: true
                            implicitHeight: 40
                            text: modelData.text
                            size: 13
                            onClicked: modelData.invoke()
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    visible: root.notification?.hasInlineReply ?? false
                    spacing: 8

                    Field {
                        id: reply

                        Layout.fillWidth: true
                        implicitHeight: 44
                        size: 14
                        input.focus: false
                        placeholder: root.notification?.inlineReplyPlaceholder || Tr.t("Reply")
                        onAccepted: {
                            if (text !== "")
                                root.notification.sendInlineReply(text);
                        }
                    }

                    IconButton {
                        icon: "send"
                        size: 44
                        enabled: reply.text !== ""
                        onClicked: reply.accepted()
                    }
                }
            }
        }
    }
}
