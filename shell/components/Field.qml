import QtQuick
import qs.services

// Text field in the style of the search box.
Rectangle {
    id: root

    property alias text: input.text
    property alias placeholder: hint.text
    property alias icon: symbol.text
    property alias input: input
    property real size: 18
    property bool secret: false
    signal accepted

    implicitHeight: 58
    radius: height / 2
    color: Theme.surfaceContainerHigh

    Icon {
        id: symbol

        anchors {
            left: parent.left
            leftMargin: root.height * 0.38
            verticalCenter: parent.verticalCenter
        }
        visible: text !== ""
        color: Theme.primary
        font.pixelSize: root.size + 4
    }

    TextInput {
        id: input

        anchors {
            fill: parent
            leftMargin: root.height * 0.38 + (symbol.visible ? symbol.width + 14 : 0)
            rightMargin: root.height * 0.38
        }
        focus: true
        clip: true
        color: Theme.text
        selectionColor: Theme.primary
        selectedTextColor: Theme.primaryText
        font.family: Daemon.font
        font.pixelSize: root.size
        verticalAlignment: TextInput.AlignVCenter
        echoMode: root.secret ? TextInput.Password : TextInput.Normal
        inputMethodHints: root.secret ? Qt.ImhHiddenText | Qt.ImhSensitiveData | Qt.ImhNoPredictiveText : Qt.ImhNoPredictiveText
        onAccepted: root.accepted()
    }

    Label {
        id: hint

        anchors.fill: input
        visible: input.text === ""
        color: Theme.textDim
        font.pixelSize: root.size
        font.weight: Font.Normal
        elide: Text.ElideRight
    }
}
