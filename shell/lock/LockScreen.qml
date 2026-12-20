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
        waves.spawn(digits.width * Math.min(1, entered.length / 24), digits.height + 60, 1, null);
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

    Picture {
        anchors.fill: parent
        path: Daemon.wallpaper
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.surface
        opacity: 0.45
    }

    Waves {
        id: waves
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
            filled: true
            color: Theme.primary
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
            Layout.preferredHeight: 18
            part: SystemStatus.batteryPercent / 100
            fill: SystemStatus.batteryLow ? Theme.error : Theme.primary
        }

        Label {
            visible: SystemStatus.hasBattery
            text: `${SystemStatus.batteryPercent}%`
        }
    }

    Column {
        id: clock

        readonly property real room: panel.y - Theme.statusHeight
        readonly property real size: Math.min(200, room * 0.42, root.width * 0.2)

        anchors.horizontalCenter: parent.horizontalCenter
        y: Theme.statusHeight + (room - height) / 2
        spacing: 18

        Digits {
            id: digits

            anchors.horizontalCenter: parent.horizontalCenter
            cell: Math.max(8, Math.round(clock.size / 5.6))
            hatched: true
            dim: Qt.alpha(Theme.text, 1)
            text: `${Time.hours}:${Time.minutes}`
            waves: waves
            origin: Qt.point(0, 0)
        }

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: Time.fullDate
            color: Theme.primary
            font.pixelSize: Math.max(18, clock.size * 0.14)
        }

        Item {
            width: 1
            height: 12
            visible: media.visible
        }

        Surface {
            id: media

            anchors.horizontalCenter: parent.horizontalCenter
            width: 440
            height: 310
            visible: Players.active !== null && clock.room > 720 && root.width > 480

            Player {
                anchors.fill: parent
                active: media.visible
                waves: Waves {}
            }
        }
    }

    Surface {
        id: panel

        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height - Math.max(root.boardHeight, Daemon.frameThickness) - 24 - tall.value
        width: Math.min(root.width - 48, 520)
        height: tall.value
        radius: 30

        Spring {
            id: tall

            target: content.implicitHeight + 32
            stiffness: 210
            damping: 18
            precision: 0.05
        }

        MouseArea {
            anchors.fill: parent
        }

        Column {
            id: content

            x: 16
            y: 16
            width: parent.width - 32
            spacing: 14

            PowerActions {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: root.powerOpen
                actions: ["sleep", "reboot", "poweroff"]
            }

            Label {
                width: parent.width
                visible: text !== ""
                horizontalAlignment: Text.AlignHCenter
                text: root.auth.message || (Daemon.capsLock ? Tr.t("Caps Lock is on") : "")
                textFormat: Text.PlainText
                color: Theme.error
                font.pixelSize: 14
                wrapMode: Text.Wrap
            }

            RowLayout {
                id: row

                width: parent.width
                spacing: 12
                transform: Translate {
                    x: shake.value
                }

                Spring {
                    id: shake

                    stiffness: 900
                    damping: 12
                    precision: 0.05
                }

                IconButton {
                    icon: "power_settings_new"
                    size: 52
                    onClicked: root.powerOpen = !root.powerOpen
                }

                Item {
                    Layout.fillWidth: true
                    implicitHeight: 52

                    Meter {
                        id: meter

                        anchors.centerIn: parent
                        width: Math.floor(parent.width / 10) * 10
                        height: 30
                        part: Math.min(1, root.auth.buffer.length * 10 / width)
                        opacity: root.auth.busy ? 0.5 : 1
                        fill: root.auth.message !== "" ? Theme.error : Theme.primary
                    }

                    Rectangle {
                        anchors.centerIn: parent
                        width: hint.width + 24
                        height: 30
                        color: Theme.surface
                        visible: root.auth.buffer === ""

                        Label {
                            id: hint

                            anchors.centerIn: parent
                            text: Tr.t("Password")
                            color: Theme.textDim
                            font.pixelSize: 17
                        }
                    }
                }

                IconButton {
                    icon: "keyboard"
                    size: 52
                    filled: root.keyboard
                    onClicked: root.keyboard = !root.keyboard
                }

                IconButton {
                    icon: root.auth.busy ? "hourglass_top" : "arrow_forward"
                    size: 52
                    color: Theme.primary
                    ink: Theme.surface
                    enabled: root.auth.buffer !== "" && !root.auth.busy
                    onClicked: root.auth.submit()
                }
            }
        }
    }

    Connections {
        target: root.auth

        function onFailed(): void {
            shake.kick(900);
            for (const edge of ["left", "right"])
                border.hit(edge, root.height / 2, -1400);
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
