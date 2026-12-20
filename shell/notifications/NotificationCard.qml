import QtQuick
import QtQuick.Layouts
import Quickshell.Services.Notifications
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.gestures
import qs.services

// Throw it aside, or tap for its default action and its program.
Flyer {
    id: root

    required property var notification
    property bool expanded: false
    // A row of a list, without a plate of its own.
    property bool plain: false
    property bool divided: false
    readonly property alias hovered: hover.hovered

    readonly property bool urgent: notification?.urgency === NotificationUrgency.Critical
    readonly property date time: Notifications.arrived[notification?.id] ?? new Date()
    readonly property var buttons: (notification?.actions ?? []).filter(action => action.identifier !== "default" && action.text)

    implicitHeight: card.height
    height: implicitHeight
    faulty: !plain
    held: swipe.active || fingers.going

    // Far enough it is gone.
    function letGo(speed: real): void {
        const far = pushed + speed * 0.16;
        if (Math.abs(far) > card.width * 0.35) {
            thrown = true;
            pushed = Math.sign(far) * Math.max(Math.abs(pushed), card.width * 1.2);
            notification.dismiss();
        } else {
            pushed = 0;
        }
    }

    // It stays in place while the card goes away.
    Fingers {
        id: fingers

        enabled: !root.leaving
        onMoved: root.pushed = far * 1.6
        onDropped: root.letGo(speed * 1.6)
    }

    Surface {
        id: card

        width: parent.width
        height: Math.max(72, content.implicitHeight + 26)
        visible: !root.plain
        bright: hover.hovered
    }

    Item {
        width: card.width
        height: card.height

        HoverHandler {
            id: hover
        }

        TapHandler {
            acceptedButtons: Qt.LeftButton
            onTapped: Notifications.activate(root.notification)
        }

        TapHandler {
            // A finger has no buttons, and every tap of it would count.
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            acceptedButtons: Qt.MiddleButton
            onTapped: root.notification.dismiss()
        }

        DragHandler {
            id: swipe

            // How far the hand was when the card began to follow it.
            property real start: 0

            enabled: !root.leaving
            target: null
            yAxis.enabled: false
            dragThreshold: Daemon.tablet ? 10 : 5
            onActiveTranslationChanged: {
                if (active)
                    root.pushed = activeTranslation.x - start;
            }
            onActiveChanged: {
                if (active)
                    start = centroid.scenePosition.x - centroid.scenePressPosition.x;
                else
                    root.letGo(centroid.velocity.x);
            }
        }

        Rectangle {
            width: parent.width
            height: 1
            color: Theme.edge
            visible: root.divided
        }

        Item {
            x: 14
            y: 14
            width: 44
            height: 44

            ClippingRectangle {
                anchors.fill: parent
                radius: Theme.radius
                color: root.urgent ? Theme.error : Theme.field

                Image {
                    id: picture

                    anchors.fill: parent
                    source: root.notification ? Notifications.icon(root.notification) : ""
                    sourceSize: Qt.size(88, 88)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    visible: status === Image.Ready
                }
            }

            Icon {
                anchors.centerIn: parent
                visible: !picture.visible
                text: root.urgent ? "priority_high" : "notifications"
                color: root.urgent ? Theme.surface : Theme.text
            }
        }

        ColumnLayout {
            id: content

            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
                leftMargin: 72
                rightMargin: 14
                topMargin: 12
            }
            spacing: 2

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: root.notification?.summary || root.notification?.appName || ""
                    textFormat: Text.PlainText
                    color: root.urgent ? Theme.error : Theme.accent
                    elide: Text.ElideRight
                }

                Label {
                    visible: !hover.hovered
                    text: Time.clock(root.time)
                    color: Theme.textDim
                }

                Label {
                    visible: hover.hovered
                    Layout.preferredWidth: 22
                    horizontalAlignment: Text.AlignRight
                    text: "×"
                    color: cross.containsMouse ? Theme.error : Theme.text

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
                linkColor: Theme.accent
                wrapMode: Text.Wrap
                maximumLineCount: root.expanded ? 12 : 3
                elide: Text.ElideRight
                onLinkActivated: link => Qt.openUrlExternally(link)
            }

            Flow {
                Layout.fillWidth: true
                Layout.topMargin: 6
                Layout.bottomMargin: 4
                visible: root.buttons.length > 0
                spacing: 12

                Repeater {
                    model: root.buttons

                    Button {
                        required property var modelData

                        text: modelData.text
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
                    input.focus: false
                    placeholder: root.notification?.inlineReplyPlaceholder || "Reply"
                    onAccepted: {
                        if (text !== "")
                            root.notification.sendInlineReply(text);
                    }
                }

                IconButton {
                    icon: "send"
                    enabled: reply.text !== ""
                    onClicked: reply.accepted()
                }
            }
        }
    }
}
