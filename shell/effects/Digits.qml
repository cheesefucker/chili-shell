import QtQuick
import qs.services

// Big digits for the time, which leave a trail behind.
Item {
    id: root

    property string text
    property real size: 98
    property color tone: Theme.text
    // Without the trail they are plain letters, for small sizes.
    property bool echoes: true

    implicitWidth: plain.implicitWidth + 48
    implicitHeight: plain.implicitHeight
    onTextChanged: rolling.restart()

    Item {
        id: letters

        anchors.fill: parent

        Text {
            id: plain

            height: parent.height
            verticalAlignment: Text.AlignVCenter
            text: root.text
            font.family: Theme.font
            font.pixelSize: root.size
            font.weight: Font.Bold
            font.letterSpacing: -root.size * 0.03
            color: root.tone
        }
    }

    ShaderEffectSource {
        id: picture

        sourceItem: root.echoes ? letters : null
        hideSource: root.echoes
        visible: false
    }

    Marks {
        readonly property ShaderEffectSource source: picture
        readonly property real time: visible ? Look.drift : 0
        readonly property real reach: Math.min(1, root.size / 98)
        property real roll: 0

        anchors.fill: parent
        visible: root.echoes
        shader: "echo"
        ink: root.tone

        NumberAnimation on roll {
            id: rolling

            from: 1
            to: 0
            duration: 700
        }
    }
}
