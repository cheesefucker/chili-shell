import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.effects
import qs.frame
import qs.keyboard
import qs.parts
import qs.power
import qs.services
import qs.wallpaper

FocusScope {
    id: root

    required property var auth
    required property ShellScreen screen
    property bool keyboard: Daemon.tablet
    property bool powerOpen: false
    readonly property real boardHeight: keyboard && screen ? Theme.keyboardHeight(screen) : 0

    readonly property string entered: auth.buffer

    focus: true
    onEnteredChanged: {
        // Every key sends a wave from its bar through the clock.
        tube.waves.spawn(width / 2 + (entered.length - 12) * 14, panel.y + 40, 0.5, null);
        border.hit("bottom", width / 2 + (entered.length - 12) * 14, 260);
    }
    Keys.onPressed: event => {
        event.accepted = true;
        powerOpen = false;
        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
            auth.submit();
        else if (event.key === Qt.Key_Escape)
            auth.erase(true);
        else if (event.key === Qt.Key_Backspace)
            auth.erase(event.modifiers & Qt.ControlModifier);
        else if (/^[^\x00-\x1f\x7f-\x9f]+$/.test(event.text))
            auth.type(event.text);
    }

    Tube {
        id: tube

        anchors.fill: parent
        margin: 0

        Backdrop {
            id: backdrop

            anchors.fill: parent
            alive: Session.locked && !SystemStatus.onBattery
        }

        Border {
            id: border

            anchors.fill: parent
            leftInset: Daemon.frameThickness
            topInset: Theme.statusHeight
            bottomInset: Math.max(root.boardHeight, Daemon.frameThickness)
        }

        MouseArea {
            anchors.fill: parent
            onClicked: root.powerOpen = false
        }

        RowLayout {
            anchors {
                left: parent.left
                right: parent.right
                leftMargin: 24
                rightMargin: 24
            }
            height: Theme.statusHeight
            spacing: 16

            Icon {
                text: "lock"
                color: Theme.accent
            }

            Label {
                Layout.fillWidth: true
                text: Quickshell.env("USER") ?? ""
                color: Theme.textDim
            }

            Icon {
                visible: Notifications.count > 0
                text: "notifications"
            }

            Label {
                visible: Notifications.count > 0
                text: Notifications.count
            }

            Icon {
                visible: Daemon.capsLock
                text: "keyboard_capslock"
                color: Theme.error
            }

            Label {
                text: KeyboardLayout.layout
            }

            Icon {
                text: SystemStatus.networkIcon
            }

            Meter {
                visible: SystemStatus.hasBattery
                Layout.preferredWidth: 60
                Layout.preferredHeight: 16
                part: SystemStatus.batteryPercent / 100
                fill: SystemStatus.batteryLow ? Theme.error : Theme.text
            }

            Label {
                visible: SystemStatus.hasBattery
                text: `${SystemStatus.batteryPercent}%`
            }
        }

        Surface {
            id: clock

            readonly property real room: panel.y - Theme.statusHeight
            readonly property bool wide: root.width > 1100

            x: Math.round((wide ? root.width * 0.07 : (root.width - width) / 2) / 2) * 2
            y: Theme.statusHeight + Math.round((wide ? (room - height) / 2 : room * 0.07) / 2) * 2
            width: digits.width + 48
            height: digits.height + 84

            Digits {
                id: digits

                x: 24
                y: 24
                cell: Math.max(4, Math.min(8, Math.floor((clock.wide ? root.width * 0.28 : root.width * 0.7) / 48)))
                text: `${Time.hours}:${Time.minutes}`
            }

            Label {
                x: 24
                y: parent.height - 44
                text: Time.fullDate
            }
        }

        Surface {
            id: media

            x: clock.wide ? root.width - width - clock.x : Math.round((root.width - width) / 4) * 2
            y: clock.wide ? Theme.statusHeight + Math.round((clock.room - height) / 4) * 2 : clock.y + clock.height + 24
            width: 424
            height: 272
            visible: Players.active !== null && y + height < panel.y && root.width > 480

            Player {
                anchors.fill: parent
                active: media.visible
                waves: Waves {}
            }
        }

        Surface {
            id: panel

            x: Math.round((parent.width - width) / 4) * 2 + Math.round(shake.value / 2) * 2
            y: Math.round((parent.height - Math.max(root.boardHeight, Daemon.frameThickness) - 24 - tall.value) / 2) * 2
            width: Math.min(root.width - 48, 520)
            height: Math.round(tall.value / 2) * 2
            lit: true

            Spring {
                id: tall

                target: content.implicitHeight + 20
                stiffness: 210
                damping: 18
                precision: 0.05
            }

            MouseArea {
                anchors.fill: parent
            }

            Column {
                id: content

                x: 12
                y: 10
                width: parent.width - 24
                spacing: 10

                PowerActions {
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: root.powerOpen
                    actions: ["sleep", "reboot", "poweroff"]
                }

                Label {
                    width: parent.width
                    visible: text !== ""
                    horizontalAlignment: Text.AlignHCenter
                    text: root.auth.message || (Daemon.capsLock ? "Caps Lock is on" : "")
                    textFormat: Text.PlainText
                    color: Theme.error
                    wrapMode: Text.Wrap
                }

                RowLayout {
                    id: row

                    width: parent.width
                    spacing: 12

                    Spring {
                        id: shake

                        stiffness: 900
                        damping: 12
                        precision: 0.05
                    }

                    IconButton {
                        icon: "power_settings_new"
                        size: 40
                        onClicked: root.powerOpen = !root.powerOpen
                    }

                    Item {
                        Layout.fillWidth: true
                        implicitHeight: 40

                        Meter {
                            anchors.centerIn: parent
                            width: Math.floor(parent.width / 8) * 8
                            height: 20
                            part: Math.min(1, root.auth.buffer.length * 8 / width)
                            opacity: root.auth.busy ? 0.5 : 1
                            dim: Theme.low
                            fill: root.auth.message !== "" ? Theme.error : Theme.text
                        }
                    }

                    IconButton {
                        icon: "keyboard"
                        size: 40
                        active: root.keyboard
                        onClicked: root.keyboard = !root.keyboard
                    }

                    IconButton {
                        icon: root.auth.busy ? "hourglass_top" : "arrow_forward"
                        size: 40
                        enabled: root.auth.buffer !== "" && !root.auth.busy
                        onClicked: root.auth.submit()
                    }
                }
            }
        }

        // Typing here does not go through chili-d, so a password stays inside the shell.
        Loader {
            active: root.keyboard
            anchors {
                left: parent.left
                right: parent.right
                bottom: parent.bottom
                leftMargin: 20
                rightMargin: 20
                bottomMargin: 16
            }
            height: root.boardHeight - 30

            sourceComponent: Keyboard {
                local: true
                onHideRequested: root.keyboard = false
                onTyped: (key, action) => {
                    if (key === "BackSpace") {
                        repeat.running = action === "press";
                        if (action !== "release")
                            root.auth.erase(false);
                    } else if (key === "Return") {
                        root.auth.submit();
                    } else if (key === "space") {
                        root.auth.type(" ");
                    } else if (Array.from(key).length === 1) {
                        root.auth.type(key);
                    }
                }
            }
        }
    }

    Connections {
        target: root.auth

        function onFailed(): void {
            shake.kick(900);
            tube.waves.tear(1);
            for (const edge of ["left", "right"])
                border.hit(edge, root.height / 2, -1400);
        }
    }

    Timer {
        id: repeat

        property bool fast: false

        interval: fast ? 60 : 400
        repeat: true
        onRunningChanged: fast = false
        onTriggered: {
            fast = true;
            root.auth.erase(false);
        }
    }
}
