import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Hyprland
import Quickshell.Services.Polkit
import Quickshell.Wayland
import qs.components
import qs.effects
import qs.services

// Asks for the password when a program needs more rights.
Scope {
    id: root

    property ShellScreen screen: null

    PolkitAgent {
        id: agent

        path: "/org/chilishell/PolkitAgent"
        onIsRegisteredChanged: Session.asksPasswords = isRegistered
        Component.onCompleted: Session.asksPasswords = isRegistered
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
                opacity: 0.6 * Math.min(1, Math.max(0, grow.value))
            }

            MouseArea {
                anchors.fill: parent
            }

            Connections {
                target: window.flow

                function onFailedChanged(): void {
                    if (window.flow.failed)
                        shake.kick(1000);
                }
            }

            Spring {
                id: shake

                stiffness: 900
                damping: 12
                precision: 0.05
            }

            Spring {
                id: grow

                property bool born: false

                target: born ? 1 : 0
                damping: 15
                Component.onCompleted: born = true
            }

            Tube {
                x: Math.round(((parent.width - width) / 2 + shake.value) / 2) * 2
                y: Math.round((parent.height - window.bottomInset - height) / 4) * 2
                width: Math.round(Math.min(460, parent.width - 40) / 2) * 2
                height: Math.ceil(content.implicitHeight / 2) * 2 + 34
                warm: Math.max(0, Math.min(1, grow.value))
                place: Qt.point(x, y)
                moving: shake.running

                Surface {
                    anchors.fill: parent
                    bright: true
                }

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
                            margins: 16
                            topMargin: 18
                        }
                        spacing: 12

                        Label {
                            Layout.fillWidth: true
                            text: window.flow?.message ?? ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                        }

                        Label {
                            Layout.fillWidth: true
                            text: `${window.flow?.selectedIdentity?.displayName ?? ""}\n${window.flow?.actionId ?? ""}`
                            textFormat: Text.PlainText
                            color: Theme.textDim
                            wrapMode: Text.WrapAnywhere
                        }

                        Field {
                            id: field

                            Layout.fillWidth: true
                            failed: window.flow?.failed ?? false
                            secret: !(window.flow?.responseVisible ?? false)
                            enabled: window.flow?.isResponseRequired ?? false
                            onAccepted: window.submit()
                        }

                        // What the keys type now.
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            Icon {
                                visible: Daemon.capsLock
                                text: "keyboard_capslock"
                                color: Theme.error
                            }

                            Label {
                                Layout.fillWidth: true
                                text: Daemon.capsLock ? "Caps Lock is on" : ""
                                textFormat: Text.PlainText
                                color: Theme.error
                            }

                            Label {
                                text: KeyboardLayout.layout
                                textFormat: Text.PlainText
                                color: layoutArea.containsMouse && KeyboardLayout.several ? Theme.text : Theme.textDim

                                MouseArea {
                                    id: layoutArea

                                    anchors.fill: parent
                                    anchors.margins: -6
                                    enabled: KeyboardLayout.several
                                    hoverEnabled: true
                                    onClicked: KeyboardLayout.next()
                                }
                            }
                        }

                        Label {
                            Layout.fillWidth: true
                            visible: text !== ""
                            text: window.flow?.supplementaryMessage || (window.flow?.failed ? "Wrong password" : "")
                            textFormat: Text.PlainText
                            color: window.flow?.supplementaryIsError || window.flow?.failed ? Theme.error : Theme.textDim
                            wrapMode: Text.Wrap
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            Layout.bottomMargin: 4
                            spacing: 16

                            Button {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                implicitHeight: 36
                                text: "Cancel"
                                onClicked: window.flow?.cancelAuthenticationRequest()
                            }

                            Button {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                implicitHeight: 36
                                active: true
                                text: "Allow"
                                onClicked: window.submit()
                            }
                        }
                    }
                }
            }
        }
    }
}
