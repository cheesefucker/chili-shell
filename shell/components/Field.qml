import QtQuick
import qs.effects
import qs.services

// Text field with a block for a cursor. A password is shown as bars.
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

    Marks {
        // What is left of the line.
        readonly property real skipped: root.secret ? 0 : Math.ceil((input.text === "" ? hint.implicitWidth : input.contentWidth) / 8 + 3) * 8
        readonly property real level: root.secret && width > 0 ? Math.min(1, input.length * 8 / width) : 0
        readonly property real second: 0
        readonly property color other: fill

        x: input.x + skipped
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(0, Math.floor((input.width - skipped) / 8) * 8 - 2)
        height: root.secret ? 16 : 4
        shader: "meter"
        fill: root.failed ? Theme.error : Theme.text
        dim: Theme.low
        visible: width > 0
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
        font.pixelSize: 8 * Theme.dot * root.zoom
        font.hintingPreference: Font.PreferNoHinting
        renderType: TextInput.NativeRendering
        verticalAlignment: TextInput.AlignVCenter
        echoMode: root.secret ? TextInput.Password : TextInput.Normal
        inputMethodHints: root.secret ? Qt.ImhHiddenText | Qt.ImhSensitiveData | Qt.ImhNoPredictiveText : Qt.ImhNoPredictiveText
        onAccepted: root.accepted()
        onTextChanged: {
            caret.lit = true;
            jump.kick(40);
            root.typed();
        }

        cursorDelegate: Item {}
    }

    Rectangle {
        id: caret

        property bool lit: true

        x: input.x + Math.round((Math.min(input.width - width, input.cursorRectangle.x) + jump.value) / 2) * 2
        anchors.verticalCenter: parent.verticalCenter
        width: 10 * root.zoom
        height: 16 * root.zoom
        color: root.tone
        visible: input.activeFocus && !root.secret && lit

        Spring {
            id: jump

            stiffness: 420
            damping: 14
            precision: 0.5
        }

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
        anchors.leftMargin: 16 * root.zoom
        height: parent.height
        width: Math.min(implicitWidth, input.width - 16 * root.zoom)
        visible: input.text === ""
        zoom: root.zoom
        color: Theme.textDim
        elide: Text.ElideRight
    }
}
