import QtQuick
import qs.components
import qs.effects
import qs.services


// What has happened to the models, the newest first.
Part {
    id: root

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--

    Words {
        x: 18
        height: 46
        text: "Log"
    }

    ListView {
        id: list

        x: 18
        y: 46
        width: parent.width - 36
        height: parent.height - y - 10
        clip: true
        spacing: 8
        boundsBehavior: Flickable.StopAtBounds
        model: (Llama.info?.events ?? []).slice(-20).reverse()

        delegate: Item {
            id: entry

            required property var modelData

            width: list.width
            height: words.height

            Label {
                text: Time.clock(new Date(entry.modelData.time * 1000))
                color: Theme.accent
            }

            Label {
                id: words

                x: 56
                width: parent.width - x
                text: entry.modelData.text
                textFormat: Text.PlainText
                color: Theme.dull
                wrapMode: Text.Wrap
                maximumLineCount: 3
                elide: Text.ElideRight
            }
        }
    }
}
