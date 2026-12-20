import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import qs.components
import qs.services

// Local language models, through llamactl. It is asked only while the page is open.
Page {
    id: root

    property var info: null
    readonly property var loaded: info?.model ?? null
    readonly property var gpu: info?.gpu ?? null
    readonly property bool running: info?.service === "active"
    // What was asked for last, until the answer shows it.
    property string waiting: ""

    function run(args: var): void {
        Quickshell.execDetached(["llamactl", ...args]);
    }

    function gigabytes(bytes: real): string {
        return (bytes / 1073741824).toFixed(1);
    }

    title: "llama.cpp"
    checked: running
    empty: Tr.t("No models")
    onToggled: run([running ? "pause" : info?.service === "paused" ? "resume" : "start"])

    Process {
        command: ["llamactl", "watch", "--interval", "2"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                try {
                    const next = JSON.parse(line);
                    if (next.error)
                        return;
                    root.info = next;
                    const asked = next.models?.find(model => model.name === root.waiting);
                    if (asked?.status === "loaded" || next.model?.name === root.waiting)
                        root.waiting = "";
                } catch (error) {
                    console.warn("llamactl:", error.message);
                }
            }
        }
    }

    Timer {
        interval: 120000
        running: root.waiting !== ""
        onTriggered: root.waiting = ""
    }

    card: Rectangle {
        Layout.fillWidth: true
        visible: root.info !== null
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
                    filled: root.loaded !== null
                    color: Theme.primaryContainerText
                    font.pixelSize: 26
                }

                Label {
                    Layout.fillWidth: true
                    text: root.loaded?.name ?? root.info?.loading ?? (root.running ? Tr.t("No model loaded") : Tr.t("Stopped"))
                    color: Theme.primaryContainerText
                    font.pixelSize: 17
                    elide: Text.ElideRight
                }

                Label {
                    visible: root.loaded !== null
                    text: {
                        const speed = root.loaded?.phase === "idle" ? root.loaded.avgGen : root.loaded?.genSpeed;
                        return `${(speed ?? 0).toFixed(1)} ${Tr.t("t/s")}`;
                    }
                    color: Theme.primaryContainerText
                }
            }

            Gauge {
                visible: root.loaded !== null
                title: Tr.t("Context")
                part: root.loaded?.nCtx ? root.loaded.used / root.loaded.nCtx : 0
                detail: `${root.loaded?.used ?? 0} / ${root.loaded?.nCtx ?? 0}`
            }

            Gauge {
                visible: root.gpu !== null
                title: "VRAM"
                part: root.gpu?.vramTotal ? root.gpu.vramUsed / root.gpu.vramTotal : 0
                detail: `${root.gigabytes(root.gpu?.vramUsed ?? 0)} / ${root.gigabytes(root.gpu?.vramTotal ?? 0)} GB`
            }
        }
    }

    model: ScriptModel {
        values: root.info?.models ?? []
        objectProp: "name"
    }
    delegate: DeviceRow {
        required property var modelData
        // Some versions of Quickshell keep old data in a row that stays.
        readonly property var entry: root.info?.models?.find(model => model.name === modelData.name) ?? modelData

        icon: entry.vision ? "visibility" : "deployed_code"
        title: entry.name
        detail: `${Math.round(entry.limit / 1024)}k${entry.size ? ` · ${root.gigabytes(entry.size)} GB` : ""}`
        active: entry.status === "loaded"
        busy: root.waiting === entry.name || entry.status === "loading"
        onClicked: {
            if (active) {
                root.run(["unload", entry.name]);
            } else if (root.running && !busy) {
                root.waiting = entry.name;
                root.run(["load", entry.name]);
            }
        }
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
