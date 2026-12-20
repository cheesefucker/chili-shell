import QtQuick
import qs.effects
import qs.services

// Text field. A password is shown as a bar.
Item {
    id: root

    property alias text: input.text
    property alias placeholder: hint.text
    property alias input: input
    property int zoom: 1
    property bool secret: false
    property bool failed: false
    readonly property color tone: failed ? Theme.error : Theme.accent
    // Where the cursor is.
    readonly property real cursor: input.x + (secret ? Math.min(input.width, input.length * 8) : input.cursorRectangle.x)

    signal accepted
    signal typed

    implicitHeight: 36

    Label {
        id: prompt

        height: parent.height
        text: ">"
        zoom: root.zoom
        color: root.tone
    }

    Rectangle {
        x: input.x
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(input.width, input.length * 8)
        height: 10
        radius: Theme.radius
        color: root.failed ? Theme.error : Theme.pick
        visible: root.secret
    }

    TextInput {
        id: input

        anchors {
            fill: parent
            leftMargin: prompt.width + 4 * root.zoom
        }
        focus: true
        clip: true
        color: root.secret ? "transparent" : Theme.text
        selectionColor: root.secret ? "transparent" : Theme.textDim
        selectedTextColor: root.secret ? "transparent" : Theme.surface
        font.family: Theme.font
        font.pixelSize: Theme.letters * root.zoom
        verticalAlignment: TextInput.AlignVCenter
        echoMode: root.secret ? TextInput.Password : TextInput.Normal
        inputMethodHints: root.secret ? Qt.ImhHiddenText | Qt.ImhSensitiveData | Qt.ImhNoPredictiveText : Qt.ImhNoPredictiveText
        onAccepted: root.accepted()
        onTextChanged: {
            caret.lit = true;
            root.typed();
        }

        cursorDelegate: Item {}
    }

    Rectangle {
        id: caret

        property bool lit: true

        x: input.x + Math.round(Math.min(input.width - width, input.cursorRectangle.x))
        anchors.verticalCenter: parent.verticalCenter
        width: 2
        height: 16 * root.zoom
        color: root.tone
        visible: input.activeFocus && !root.secret && lit

        Timer {
            interval: 560
            repeat: true
            running: input.activeFocus && !root.secret && root.visible
            onTriggered: caret.lit = !caret.lit
        }
    }

    Label {
        id: hint

        anchors.left: input.left
        anchors.leftMargin: 6
        height: parent.height
        width: Math.min(implicitWidth, input.width - 6)
        visible: input.text === ""
        zoom: root.zoom
        color: Theme.dull
        elide: Text.ElideRight
    }
}
