import QtQuick
import qs.effects
import qs.services

// Text field. The rest of the line is hatched and shivers while something is typed, and a
// password is shown as bars.
Rectangle {
    id: root

    property alias text: input.text
    property alias placeholder: hint.text
    property alias icon: symbol.text
    property alias input: input
    property real size: 18
    property bool secret: false
    property bool failed: false
    readonly property real indent: symbol.visible ? symbol.x + symbol.width + 14 : root.height * 0.34
    signal accepted

    implicitHeight: 58
    radius: Math.min(20, height / 2)
    color: Theme.surfaceContainerHigh

    Waves {
        id: waves
    }

    Icon {
        id: symbol

        x: root.height * 0.32
        anchors.verticalCenter: parent.verticalCenter
        visible: text !== ""
        color: Theme.primary
        font.pixelSize: root.size + 6
        scale: 1 + Math.min(0.3, Math.abs(nudge.value))
        rotation: nudge.value * 40

        Spring {
            id: nudge

            stiffness: 420
            damping: 12
        }
    }

    Meter {
        readonly property real taken: root.secret && input.text !== "" ? 0 : input.text === "" ? hint.implicitWidth + 22 : Math.min(input.contentWidth, input.width) + 20
        readonly property real skipped: Math.ceil(taken / 10) * 10

        x: root.indent + skipped
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, Math.floor((root.width - root.height * 0.32 - x) / 10) * 10)
        height: Math.min(22, root.height * 0.46)
        visible: width > 0
        opacity: root.secret && input.text !== "" ? 1 : 0.6
        part: root.secret && width > 0 ? Math.min(1, input.text.length * 10 / width) : 0
        fill: root.failed ? Theme.error : Theme.primary
        waves: waves
        origin: Qt.point(x, 0)
    }

    TextInput {
        id: input

        anchors {
            fill: parent
            leftMargin: root.indent
            rightMargin: root.height * 0.32
        }
        focus: true
        clip: true
        color: root.secret ? "transparent" : Theme.text
        selectionColor: root.secret ? "transparent" : Theme.primary
        selectedTextColor: root.secret ? "transparent" : Theme.surface
        font.family: Daemon.monoFont
        font.pixelSize: root.size
        font.weight: Font.Medium
        verticalAlignment: TextInput.AlignVCenter
        echoMode: root.secret ? TextInput.Password : TextInput.Normal
        inputMethodHints: root.secret ? Qt.ImhHiddenText | Qt.ImhSensitiveData | Qt.ImhNoPredictiveText : Qt.ImhNoPredictiveText
        onAccepted: root.accepted()
        onTextChanged: {
            waves.spawn(root.indent + (root.secret ? length * 10 : contentWidth), height / 2, 1, null);
            nudge.kick(5);
        }

        cursorDelegate: Rectangle {
            id: caret

            property bool lit: true

            width: 3
            radius: 1.5
            color: Theme.error
            visible: input.activeFocus && !root.secret
            opacity: lit ? 1 : 0

            Timer {
                interval: 560
                repeat: true
                running: caret.visible
                onTriggered: caret.lit = !caret.lit
            }
        }
    }

    Label {
        id: hint

        anchors {
            left: input.left
            leftMargin: 8
            verticalCenter: parent.verticalCenter
        }
        width: Math.min(implicitWidth, input.width)
        visible: input.text === ""
        color: Theme.textDim
        font.pixelSize: root.size
        elide: Text.ElideRight
    }
}
