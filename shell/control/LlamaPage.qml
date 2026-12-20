import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.services

// Local language models.
Page {
    title: "llama.cpp"
    checked: Llama.running
    empty: Tr.t("No models")
    onToggled: Llama.toggleService()

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--

    card: Rectangle {
        Layout.fillWidth: true
        visible: Llama.info !== null
        implicitHeight: card.implicitHeight + 36
        radius: 24
        color: Theme.primaryContainer

        ColumnLayout {
            id: card

            anchors {
                left: parent.left
                right: parent.right
                verticalCenter: parent.verticalCenter
                margins: 18
            }
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                Icon {
                    text: "neurology"
                    filled: Llama.loaded !== null
                    color: Theme.primaryContainerText
                    font.pixelSize: 26
                }

                Label {
                    Layout.fillWidth: true
                    text: Llama.loaded?.name ?? Llama.info?.loading ?? (Llama.running ? Tr.t("No model loaded") : Tr.t("Stopped"))
                    color: Theme.primaryContainerText
                    font.pixelSize: 17
                    elide: Text.ElideRight
                }

                Label {
                    visible: Llama.loaded !== null
                    text: `${Llama.speed.toFixed(1)} ${Tr.t("t/s")}`
                    color: Theme.primaryContainerText
                }
            }

            Gauge {
                visible: Llama.loaded !== null
                title: Tr.t("Context")
                part: Llama.loaded?.nCtx ? Llama.loaded.used / Llama.loaded.nCtx : 0
                detail: `${Llama.loaded?.used ?? 0} / ${Llama.loaded?.nCtx ?? 0}`
            }

            Gauge {
                visible: Llama.gpu !== null
                title: "VRAM"
                part: Llama.gpu?.vramTotal ? Llama.gpu.vramUsed / Llama.gpu.vramTotal : 0
                detail: `${Llama.gigabytes(Llama.gpu?.vramUsed ?? 0)} / ${Llama.gigabytes(Llama.gpu?.vramTotal ?? 0)} GB`
            }
        }
    }

    model: ScriptModel {
        values: Llama.info?.models ?? []
        objectProp: "name"
    }
    delegate: DeviceRow {
        required property var modelData
        // Some versions of Quickshell keep old data in a row that stays.
        readonly property var entry: Llama.info?.models?.find(model => model.name === modelData.name) ?? modelData

        icon: entry.vision ? "visibility" : "deployed_code"
        title: entry.name
        detail: `${Math.round(entry.limit / 1024)}k${entry.size ? ` · ${Llama.gigabytes(entry.size)} GB` : ""}`
        active: entry.status === "loaded"
        busy: Llama.waiting === entry.name || entry.status === "loading"
        onClicked: Llama.toggleModel(entry.name, entry.status)
    }

    component Gauge: ColumnLayout {
        id: gauge

        property string title
        property string detail
        property real part: 0

        Layout.fillWidth: true
        spacing: 5

        RowLayout {
            Layout.fillWidth: true

            Label {
                Layout.fillWidth: true
                text: gauge.title
                color: Theme.primaryContainerText
                font.pixelSize: 12
                font.weight: Font.Medium
            }

            Label {
                text: gauge.detail
                color: Theme.primaryContainerText
                font.pixelSize: 12
                font.weight: Font.Medium
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 6
            radius: 3
            color: Qt.alpha(Theme.primaryContainerText, 0.25)

            Rectangle {
                width: parent.width * Math.max(0, Math.min(1, gauge.part))
                height: parent.height
                radius: 3
                color: gauge.part > 0.9 ? Theme.error : Theme.primaryContainerText
            }
        }
    }
}
