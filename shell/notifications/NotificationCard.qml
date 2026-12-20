import QtQuick
import QtQuick.Layouts
import Quickshell.Services.Notifications
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.services

// A card of its own. Throw it aside, or tap for its default action.
Flyer {
    id: root

    required property var notification
    property bool expanded: false
    readonly property alias hovered: hover.hovered
    readonly property bool urgent: notification?.urgency === NotificationUrgency.Critical
    readonly property date time: Notifications.arrived[notification?.id] ?? new Date()
    readonly property var buttons: (notification?.actions ?? []).filter(action => action.identifier !== "default" && action.text)

    implicitHeight: card.implicitHeight
    height: implicitHeight

    Surface {
        id: card

        width: parent.width
        implicitHeight: content.implicitHeight + 26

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
                    root.pushed = activeTranslation.x;
            }
            onActiveChanged: {
                if (active)
                    return;
                const far = root.pushed + centroid.velocity.x * 0.16;
                if (Math.abs(far) > card.width * 0.35) {
                    root.pushed = Math.sign(far) * card.width * 1.2;
                    root.notification.dismiss();
                } else {
                    root.pushed = 0;
                }
            }
        }

        RowLayout {
            id: content

            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
                margins: 13
            }
            spacing: 12

            Rectangle {
                Layout.alignment: Qt.AlignTop
                implicitWidth: 40
                implicitHeight: 40
                radius: 14
                color: root.urgent ? Theme.error : Theme.surfaceContainerHigh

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
                    width: photo ? 40 : 26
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
                    }

                    Label {
                        Layout.preferredWidth: 26
                        horizontalAlignment: Text.AlignHCenter
                        text: "×"
                        color: cross.containsMouse ? Theme.error : Theme.textDim
                        font.pixelSize: 20

                        MouseArea {
                            id: cross

                            anchors.fill: parent
                            anchors.margins: -8
                            hoverEnabled: true
                            onClicked: root.notification.dismiss()
                        }
                    }
                }

                Label {
                    Layout.fillWidth: true
                    visible: text !== ""
                    // Pictures inside the text could be loaded from the network.
                    text: (root.notification?.body ?? "").replace(/<img[^>]*>/gi, "")
                    textFormat: Text.StyledText
                    prose: true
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

                        Button {
                            required property var modelData

                            text: modelData.text
                            font.pixelSize: 13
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
