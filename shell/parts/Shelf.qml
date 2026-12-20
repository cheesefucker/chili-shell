import QtQuick
import Quickshell
import qs.components
import qs.services

// The models that there are. A click loads one.
Part {
    id: root

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--

    Words {
        x: 18
        height: 46
        text: "Models"
    }

    Row {
        x: parent.width - width - 14
        y: 8
        spacing: 8

        Button {
            height: 30
            enabled: Llama.loaded !== null
            text: "Unload"
            onClicked: Llama.run(["unload"])
        }

        Button {
            height: 30
            enabled: Llama.online
            text: "Restart"
            onClicked: Llama.run(["restart"])
        }

        Toggle {
            anchors.verticalCenter: parent.verticalCenter
            checked: Llama.running
            onClicked: Llama.toggleService()
        }
    }

    ListView {
        id: list

        x: 8
        y: 46
        width: parent.width - 16
        height: parent.height - y - 8
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: ScriptModel {
            values: Llama.models
            objectProp: "name"
        }
        delegate: DeviceRow {
            required property var modelData
            // Some versions of Quickshell keep old data in a row that stays.
            readonly property var entry: Llama.models.find(model => model.name === modelData.name) ?? modelData

            icon: entry.vision ? "visibility" : "deployed_code"
            title: entry.name
            detail: [`${Math.round(entry.limit / 1024)}k`, entry.exists === false ? "no file" : entry.size ? `${Llama.gigabytes(entry.size)} GB` : "", entry.spec].filter(Boolean).join(" · ")
            active: entry.status === "loaded"
            busy: Llama.waiting === entry.name || entry.status === "loading"
            onClicked: Llama.toggleModel(entry.name, entry.status)
        }
    }
}
