import QtQuick
import qs.components
import qs.services

// What is chosen in the launcher, large, and what the keys do with it.
Item {
    id: root

    property var entry: null
    // An emoji is its own picture.
    property bool sign: false

    readonly property bool some: entry !== null && entry !== undefined

    Item {
        id: look

        x: Math.round((parent.width - width) / 2)
        y: 20
        width: 96
        height: 96
        visible: root.some

        Emblem {
            anchors.centerIn: parent
            visible: !root.sign && !(root.entry?.picture ?? "")
            size: 64
            image: root.entry?.image ?? ""
            icon: root.entry?.icon ?? ""
        }

        Image {
            anchors.fill: parent
            visible: !root.sign && (root.entry?.picture ?? "") !== ""
            source: root.entry?.picture ?? ""
            sourceSize: Qt.size(192, 192)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
        }

        Text {
            anchors.centerIn: parent
            visible: root.sign
            text: root.entry?.title ?? ""
            font.pixelSize: 64
        }
    }

    Column {
        x: 16
        y: look.y + look.height + 16
        width: parent.width - 32
        spacing: 6
        visible: root.some

        Label {
            width: parent.width
            visible: !root.sign
            text: root.entry?.title ?? ""
            textFormat: Text.PlainText
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }

        Label {
            width: parent.width
            visible: text !== ""
            text: root.entry?.detail ?? ""
            textFormat: Text.PlainText
            horizontalAlignment: Text.AlignHCenter
            color: Theme.dull
            wrapMode: Text.Wrap
            maximumLineCount: 3
            elide: Text.ElideRight
        }
    }

    Column {
        x: 16
        y: parent.height - height - 16
        width: parent.width - 32
        spacing: 4
        visible: root.some

        Hint {
            key: "enter"
            does: "open"
        }

        Hint {
            key: "ctrl enter"
            does: root.entry?.other ?? ""
            visible: (root.entry?.alternative ?? null) !== null
        }

        Hint {
            key: "del"
            does: "remove"
            visible: (root.entry?.remove ?? null) !== null
        }

        Hint {
            key: "tab"
            does: "kind"
        }
    }

    Label {
        anchors.centerIn: parent
        visible: !root.some
        text: "Nothing"
        color: Theme.textDim
    }

    component Hint: Item {
        property string key
        property string does

        width: parent.width
        height: 20

        Words {
            height: parent.height
            text: parent.key
            font.pixelSize: 12
            color: Theme.accent
        }

        Words {
            x: parent.width - width
            height: parent.height
            text: parent.does
            font.pixelSize: 12
            color: Theme.dull
        }
    }
}
