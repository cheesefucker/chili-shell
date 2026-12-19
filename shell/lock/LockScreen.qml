import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.control
import qs.frame
import qs.keyboard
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

    focus: true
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

    Border {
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

        Icon {
            visible: SystemStatus.hasBattery
            text: SystemStatus.batteryIcon
            filled: true
            color: SystemStatus.batteryLow ? Theme.error : Theme.text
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
        spacing: 12

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: `${Time.hours}:${Time.minutes}`
            font.pixelSize: clock.size
            font.weight: Font.Bold
            lineHeight: 0.85
        }

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: Time.fullDate
            color: Theme.primary
            font.pixelSize: Math.max(18, clock.size * 0.15)
        }

        Item {
            width: 1
            height: 12
            visible: media.visible
        }

        MediaCard {
            id: media

            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.min(420, root.width - 60)
            visible: Players.active !== null && clock.room > 520
        }
    }

    BottomPanel {
        id: panel

        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height - Math.max(root.boardHeight - Daemon.frameThickness, 0) - height
        width: Math.min(root.width - 80, Math.max(560, content.implicitWidth + 48))
        height: content.implicitHeight + 24 + 20 + Daemon.frameThickness

        Behavior on height {
            Motion {}
        }

        MouseArea {
            anchors.fill: parent
        }

        Column {
            id: content

            x: 24
            y: 24
            width: parent.width - 48
            spacing: 14

            PowerActions {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: root.powerOpen
                actions: ["sleep", "reboot", "poweroff"]
                size: 84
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

                property real shift: 0

                width: parent.width
                spacing: 10
                transform: Translate {
                    x: row.shift
                }

                SequentialAnimation {
                    id: shake

                    loops: 3

                    NumberAnimation {
                        target: row
                        property: "shift"
                        to: 10
                        duration: 45
                    }
                    NumberAnimation {
                        target: row
                        property: "shift"
                        to: -10
                        duration: 90
                    }
                    NumberAnimation {
                        target: row
                        property: "shift"
                        to: 0
                        duration: 45
                    }
                }

                IconButton {
                    icon: "power_settings_new"
                    size: 58
                    onClicked: root.powerOpen = !root.powerOpen
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 58
                    radius: 29
                    color: Theme.surfaceContainerHigh
                    clip: true

                    Label {
                        anchors.centerIn: parent
                        visible: root.auth.buffer === ""
                        text: Tr.t("Password")
                        color: Theme.textDim
                        font.pixelSize: 18
                        font.weight: Font.Normal
                    }

                    Row {
                        anchors.centerIn: parent
                        spacing: 8
                        opacity: root.auth.busy ? 0.5 : 1

                        Repeater {
                            model: Math.min(root.auth.buffer.length, 24)

                            Rectangle {
                                width: 11
                                height: 11
                                radius: 6
                                color: Theme.primary

                                NumberAnimation on scale {
                                    from: 0
                                    to: 1
                                    duration: 150
                                }
                            }
                        }
                    }
                }

                IconButton {
                    icon: "keyboard"
                    size: 58
                    filled: root.keyboard
                    onClicked: root.keyboard = !root.keyboard
                }

                IconButton {
                    icon: root.auth.busy ? "hourglass_top" : "arrow_forward"
                    size: 58
                    color: Theme.primary
                    ink: Theme.primaryText
                    enabled: root.auth.buffer !== "" && !root.auth.busy
                    onClicked: root.auth.submit()
                }
            }
        }
    }

    Connections {
        target: root.auth

        function onFailed(): void {
            shake.restart();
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
