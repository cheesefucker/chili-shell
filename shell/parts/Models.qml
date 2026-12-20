import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.effects
import qs.services

// Local language models: which there are, and what the one that works costs.
ListPart {
    id: root

    readonly property var current: Llama.loaded
    readonly property var gpu: Llama.gpu
    readonly property var system: Llama.system

    function tokens(count: real): string {
        return count >= 1000 ? `${(count / 1000).toFixed(1)}k` : `${Math.round(count || 0)}`;
    }

    title: Tr.t("Models")
    checked: Llama.running
    empty: Tr.t("No models")
    onToggled: Llama.toggleService()

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--

    card: Column {
        width: parent.width
        spacing: 10
        visible: Llama.online

        History {
            width: parent.width
            height: 48
            length: 36
            visible: root.current !== null
            values: {
                const peak = Math.max(10, ...Llama.speeds);
                return Llama.speeds.slice(-36).map(speed => speed / peak);
            }
            waves: root.waves
            origin: Qt.point(20, 56)
        }

        Column {
            width: parent.width
            spacing: 4
            visible: root.gpu !== null

            Pair {
                title: "VRAM"
                text: `${Llama.gigabytes(root.gpu?.llamaVram ?? 0)} + ${Llama.gigabytes(root.gpu?.otherVram ?? 0)} / ${Llama.gigabytes(root.gpu?.vramTotal ?? 0)} ${Tr.t("GB")}`
            }

            Meter {
                width: parent.width
                height: 16
                part: root.gpu?.vramTotal ? root.gpu.llamaVram / root.gpu.vramTotal : 0
                extra: root.gpu?.vramTotal ? root.gpu.otherVram / root.gpu.vramTotal : 0
            }
        }

        Grid {
            id: grid

            width: parent.width
            columns: 2
            columnSpacing: 24

            Repeater {
                model: [
                    {
                        title: Tr.t("Context"),
                        text: `${root.tokens(root.current?.used)}/${root.tokens(root.current?.nCtx)}`,
                        own: true
                    },
                    {
                        title: Tr.t("Prompt"),
                        text: `${Math.round(root.current?.promptSpeed || root.current?.avgPrompt || 0)} ${Tr.t("t/s")}`,
                        own: true
                    },
                    {
                        title: Tr.t("From cache"),
                        text: `${root.tokens(root.current?.promptCached)}/${root.tokens(root.current?.promptTokens)}`,
                        own: true
                    },
                    {
                        title: Tr.t("Accepted"),
                        text: root.current?.specAccept >= 0 ? `${Math.round(root.current.specAccept * 100)}%` : "–",
                        own: true
                    },
                    {
                        title: Tr.t("Power"),
                        text: `${Math.round(root.gpu?.power ?? 0)} ${Tr.t("W")}`
                    },
                    {
                        title: Tr.t("Heat"),
                        text: (root.gpu?.temps ?? []).map(temp => `${Math.round(temp.value)}°`).join(" "),
                        bad: (root.gpu?.temps ?? []).some(temp => temp.value > 90)
                    },
                    {
                        title: Tr.t("Fan"),
                        text: `${root.gpu?.fan ?? 0}`
                    },
                    {
                        title: Tr.t("Evicted"),
                        text: `${Math.round((root.gpu?.evicted ?? 0) / 1048576)} MB`,
                        bad: root.gpu?.evicted > 0
                    }
                ].filter(pair => !pair.own || root.current !== null)

                Pair {
                    required property var modelData

                    width: (grid.width - 24) / 2
                    title: modelData.title
                    text: modelData.text
                    bad: modelData.bad ?? false
                }
            }
        }

        Row {
            spacing: 8

            Button {
                enabled: root.current !== null
                text: Tr.t("Unload")
                font.pixelSize: 13
                onClicked: Llama.run(["unload"])
            }

            Button {
                text: Tr.t("Start again")
                font.pixelSize: 13
                onClicked: Llama.run(["restart"])
            }
        }
    }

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
        detail: [`${Math.round(entry.limit / 1024)}k`, entry.exists === false ? Tr.t("no file") : entry.size ? `${Llama.gigabytes(entry.size)} ${Tr.t("GB")}` : "", entry.spec].filter(Boolean).join(" · ")
        active: entry.status === "loaded"
        busy: Llama.waiting === entry.name || entry.status === "loading"
        onClicked: Llama.toggleModel(entry.name, entry.status)
    }

    component Pair: Item {
        id: pair

        property string title
        property string text
        property bool bad: false

        width: parent.width
        height: 24

        Label {
            height: parent.height
            text: pair.title
            color: Theme.textDim
            font.pixelSize: 13
        }

        Label {
            anchors.right: parent.right
            height: parent.height
            text: pair.text
            color: pair.bad ? Theme.error : Theme.text
            font.pixelSize: 13
        }
    }
}
