import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Hyprland
import Quickshell.Services.Polkit
import Quickshell.Wayland
import qs.components
import qs.services

// Asks for the password when a program needs more rights.
Scope {
    id: root

    property ShellScreen screen: null

    PolkitAgent {
        id: agent

        path: "/org/chilishell/PolkitAgent"
        onAuthenticationRequestStarted: root.screen = Quickshell.screens.find(screen => screen.name === Hyprland.focusedMonitor?.name) ?? Quickshell.screens[0]
    }

    LazyLoader {
        active: agent.isActive && !Session.locked

        PanelWindow {
            id: window

            readonly property var flow: agent.flow
            readonly property real bottomInset: Daemon.keyboardVisible ? Theme.keyboardHeight(screen) : 0

            function submit(): void {
                flow.submit(field.text);
                field.text = "";
            }

            screen: root.screen
            anchors {
                left: true
                top: true
                right: true
                bottom: true
            }
            exclusionMode: ExclusionMode.Ignore
            color: "transparent"
            mask: Region {
                width: window.width
                height: window.height - window.bottomInset
            }
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-polkit"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

            Rectangle {
                anchors.fill: parent
                color: Theme.surface
                opacity: 0.6
            }

            MouseArea {
                anchors.fill: parent
            }

            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                y: (parent.height - window.bottomInset - height) / 2
                width: Math.min(460, parent.width - 40)
                height: content.implicitHeight + 48
                radius: 32
                color: Theme.surface

                FocusScope {
                    anchors.fill: parent
                    focus: true
                    Keys.onEscapePressed: window.flow?.cancelAuthenticationRequest()

                    ColumnLayout {
                        id: content

                        anchors {
                            left: parent.left
                            right: parent.right
                            top: parent.top
                            margins: 24
                        }
                        spacing: 16

                        Icon {
                            Layout.alignment: Qt.AlignHCenter
                            text: "shield_lock"
                            filled: true
                            color: Theme.primary
                            font.pixelSize: 40
                        }

                        Label {
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignHCenter
                            text: window.flow?.message ?? ""
                            textFormat: Text.PlainText
                            font.pixelSize: 17
                            wrapMode: Text.Wrap
                        }

                        Label {
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignHCenter
                            text: `${window.flow?.selectedIdentity?.displayName ?? ""} • ${window.flow?.actionId ?? ""}`
                            textFormat: Text.PlainText
                            color: Theme.textDim
                            font.pixelSize: 12
                            font.weight: Font.Normal
                            wrapMode: Text.WrapAnywhere
                        }

                        Field {
                            id: field

                            Layout.fillWidth: true
                            icon: "key"
                            secret: !(window.flow?.responseVisible ?? false)
                            enabled: window.flow?.isResponseRequired ?? false
                            placeholder: Tr.t("Password")
                            onAccepted: window.submit()
                        }

                        Label {
                            Layout.fillWidth: true
                            visible: text !== ""
                            horizontalAlignment: Text.AlignHCenter
                            text: window.flow?.supplementaryMessage || (window.flow?.failed ? Tr.t("Wrong password") : "")
                            textFormat: Text.PlainText
                            color: window.flow?.supplementaryIsError || window.flow?.failed ? Theme.error : Theme.textDim
                            font.pixelSize: 13
                            wrapMode: Text.Wrap
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10

                            Tag {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                implicitHeight: 52
                                interactive: true
                                size: 15
                                text: Tr.t("Cancel")
                                onClicked: window.flow?.cancelAuthenticationRequest()
                            }

                            Tag {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                implicitHeight: 52
                                interactive: true
                                active: true
                                size: 15
                                text: Tr.t("Allow")
                                onClicked: window.submit()
                            }
                        }
                    }
                }
            }
        }
    }
}
