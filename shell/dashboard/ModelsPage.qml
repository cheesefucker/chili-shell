import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// Local language models: what llama.cpp does, and what it costs.
ColumnLayout {
    id: root

    readonly property var model: Llama.loaded
    readonly property var gpu: Llama.gpu
    readonly property var system: Llama.system

    function tokens(count: real): string {
        return count >= 1000 ? `${(count / 1000).toFixed(1)}k` : `${Math.round(count || 0)}`;
    }

    function duration(seconds: real): string {
        const total = Math.max(0, Math.floor(seconds));
        const minutes = Math.floor(total / 60) % 60;
        const tail = `${total % 60}`.padStart(2, "0");
        const hours = Math.floor(total / 3600);
        return hours > 0 ? `${hours}:${`${minutes}`.padStart(2, "0")}:${tail}` : `${minutes}:${tail}`;
    }

    spacing: 12

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--

    Card {
        RowLayout {
            Layout.fillWidth: true
            spacing: 18

            Ring {
                implicitWidth: 76
                implicitHeight: 76
                part: root.model?.nCtx ? root.model.used / root.model.nCtx : 0

                Icon {
                    anchors.centerIn: parent
                    text: "neurology"
                    filled: root.model !== null
                    color: Theme.primary
                    font.pixelSize: 32
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6

                Label {
                    Layout.fillWidth: true
                    text: {
                        if (!Llama.online)
                            return Tr.t("llamactl does not answer");
                        return root.model?.name ?? Llama.info.loading ?? Tr.t("No model loaded");
                    }
                    color: Theme.primary
                    font.pixelSize: 22
                    elide: Text.ElideRight
                }

                RowLayout {
                    spacing: 10

                    Tag {
                        visible: Llama.online
                        active: root.model?.phase === "generating"
                        text: {
                            const service = Llama.info?.service;
                            if (service !== "active")
                                return Tr.t(service === "paused" ? "Paused" : "Stopped");
                            if (Llama.info.loading)
                                return Tr.t("Loading");
                            if (root.model === null)
                                return Tr.t("Loads on request");
                            if (root.model.phase === "generating")
                                return Tr.t("Generating");
                            return Tr.t(root.model.phase === "prompt" ? "Reading the prompt" : "Waiting");
                        }
                    }

                    Label {
                        Layout.fillWidth: true
                        text: root.model?.file ?? (Llama.running ? root.duration(Llama.info.uptime) : "")
                        color: Theme.textDim
                        font.pixelSize: 13
                        font.weight: Font.Normal
                        elide: Text.ElideRight
                    }
                }
            }

            Rectangle {
                implicitWidth: 112
                implicitHeight: 76
                radius: root.model?.phase === "generating" ? 38 : 24
                color: Theme.primaryContainer

                Behavior on radius {
                    Motion {}
                }

                Column {
                    anchors.centerIn: parent

                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: root.model ? Llama.speed.toFixed(Llama.speed >= 100 ? 0 : 1) : "–"
                        color: Theme.primaryContainerText
                        font.pixelSize: 26
                    }

                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: Tr.t("t/s") + (Llama.idle ? ` ${Tr.t("average")}` : "")
                        color: Theme.primaryContainerText
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }
                }
            }
        }

        History {
            values: Llama.speeds
            length: Llama.historyLength
        }

        Meter {
            visible: root.model?.phase === "prompt" && root.model.promptTokens > 0
            part: root.model?.promptTokens ? root.model.promptDone / root.model.promptTokens : 0
            warning: false
        }

        GridLayout {
            Layout.fillWidth: true
            visible: root.model !== null
            columns: 2
            columnSpacing: 36
            rowSpacing: 6
            uniformCellWidths: true

            Stat {
                icon: "data_array"
                title: Tr.t("Context")
                text: `${root.tokens(root.model?.used)} / ${root.tokens(root.model?.nCtx)}`
            }

            Stat {
                icon: "terminal"
                title: Tr.t("Limit of opencode")
                text: root.tokens(root.model?.limit)
            }

            Stat {
                icon: "input"
                title: Tr.t("Prompt")
                text: `${Math.round(root.model?.promptSpeed || root.model?.avgPrompt || 0)} ${Tr.t("t/s")}`
            }

            Stat {
                icon: "bolt"
                title: root.model?.spec || Tr.t("Speculation")
                text: root.model?.specAccept >= 0 ? `${Tr.t("accepted")} ${Math.round(root.model.specAccept * 100)}%` : "–"
            }

            Stat {
                icon: "cached"
                title: Tr.t("Request / from cache")
                text: `${root.tokens(root.model?.promptTokens)} / ${root.tokens(root.model?.promptCached)}`
            }

            Stat {
                readonly property bool unloads: root.model?.unloadIn >= 0

                icon: "bedtime"
                title: Tr.t(unloads ? "Unloads in" : "Idle")
                text: Llama.idle ? root.duration(unloads ? root.model.unloadIn : root.model.idle) : Tr.t("working")
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        visible: root.gpu !== null
        spacing: 12
        uniformCellSizes: true

        Card {
            icon: "memory"
            title: "VRAM"
            detail: `${Llama.gigabytes(root.gpu?.vramUsed ?? 0)} / ${Llama.gigabytes(root.gpu?.vramTotal ?? 0)} GB`

            Meter {
                thickness: 14
                part: root.gpu?.vramTotal ? root.gpu.llamaVram / root.gpu.vramTotal : 0
                second: root.gpu?.vramTotal ? root.gpu.otherVram / root.gpu.vramTotal : 0
                warning: false
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 14

                Legend {
                    color: Theme.primary
                    text: `llama ${Llama.gigabytes(root.gpu?.llamaVram ?? 0)}`
                }

                Legend {
                    color: Theme.textDim
                    text: `${Tr.t("others")} ${Llama.gigabytes(root.gpu?.otherVram ?? 0)}`
                }

                Legend {
                    color: Theme.surfaceContainerHighest
                    text: `${Tr.t("free")} ${Llama.gigabytes((root.gpu?.vramTotal ?? 0) - (root.gpu?.vramUsed ?? 0))}`
                }
            }

            Stat {
                readonly property bool bad: root.gpu?.evicted > 0

                icon: bad ? "warning" : "verified"
                accent: bad ? Theme.error : Theme.success
                title: Tr.t("Evicted to RAM")
                text: `${Math.round((root.gpu?.evicted ?? 0) / 1048576)} MB`
            }

            Stat {
                icon: "swap_horiz"
                title: "GTT"
                text: `${Llama.gigabytes(root.gpu?.gtt ?? 0)} GB`
            }

            Stat {
                icon: "memory_alt"
                title: "RAM"
                text: `${Llama.gigabytes(root.system?.ramUsed ?? 0)} / ${Llama.gigabytes(root.system?.ramTotal ?? 0)} GB`
            }

            Stat {
                icon: "developer_board"
                title: "llama: RAM · CPU"
                text: `${Llama.gigabytes(root.system?.llamaRss ?? 0)} GB · ${Math.round(root.system?.cpu ?? 0)}%`
            }
        }

        Card {
            id: graphics

            readonly property var temps: root.gpu?.temps ?? []
            readonly property bool hot: temps.some(temp => temp.value > 90)

            icon: "desktop_windows"
            title: Tr.t("Graphics")
            detail: `${root.gpu?.busy ?? 0}%`

            Meter {
                thickness: 14
                part: (root.gpu?.busy ?? 0) / 100
                warning: false
            }

            Stat {
                icon: "bolt"
                title: Tr.t("Power")
                text: `${Math.round(root.gpu?.power ?? 0)} / ${Math.round(root.gpu?.powerCap ?? 0)} ${Tr.t("W")}`
            }

            Stat {
                icon: "thermometer"
                accent: graphics.hot ? Theme.error : Theme.textDim
                title: Tr.t("Temperature")
                text: graphics.temps.map(temp => `${Math.round(temp.value)}°`).join(" · ")
            }

            Stat {
                icon: "speed"
                title: Tr.t("Core · memory")
                text: `${(root.gpu?.sclk ?? 0).toFixed(2)} · ${(root.gpu?.mclk ?? 0).toFixed(2)} ${Tr.t("GHz")}`
            }

            Stat {
                icon: "mode_fan"
                title: Tr.t("Fan")
                text: `${root.gpu?.fan ?? 0} ${Tr.t("rpm")}`
            }

            Stat {
                icon: "monitoring"
                title: Tr.t("Memory load")
                text: `${root.gpu?.memBusy ?? 0}%`
            }
        }
    }

    Card {
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            Layout.bottomMargin: 4
            spacing: 8

            Icon {
                text: "deployed_code"
                color: Theme.primary
                font.pixelSize: 22
            }

            Label {
                Layout.fillWidth: true
                text: Tr.t("Models")
            }

            IconButton {
                icon: "eject"
                enabled: root.model !== null
                onClicked: Llama.run(["unload"])
            }

            IconButton {
                icon: Llama.running ? "pause" : "play_arrow"
                onClicked: Llama.toggleService()
            }

            IconButton {
                icon: "restart_alt"
                onClicked: Llama.run(["restart"])
            }
        }

        Repeater {
            // By number, so that a new answer does not make the rows anew.
            model: Llama.models.length

            Rectangle {
                id: row

                required property int index
                readonly property var entry: Llama.models[index] ?? null
                readonly property bool active: entry?.status === "loaded"
                readonly property bool busy: entry !== null && (entry.status === "loading" || entry.name === Llama.waiting)

                Layout.fillWidth: true
                implicitHeight: 48
                radius: 16
                color: active ? Theme.secondaryContainer : Theme.surfaceContainerHigh

                RowLayout {
                    anchors {
                        fill: parent
                        leftMargin: 16
                        rightMargin: 4
                    }
                    spacing: 14

                    Icon {
                        text: row.busy ? "progress_activity" : row.active ? "radio_button_checked" : "radio_button_unchecked"
                        color: row.active || row.busy ? Theme.primary : Theme.textDim

                        RotationAnimation on rotation {
                            running: row.busy
                            from: 0
                            to: 360
                            duration: 900
                            loops: Animation.Infinite
                            onRunningChanged: {
                                if (!running)
                                    target.rotation = 0;
                            }
                        }
                    }

                    Label {
                        Layout.fillWidth: true
                        text: (row.entry?.name ?? "") + (row.entry?.vision ? " · vision" : "")
                        font.pixelSize: 14
                        elide: Text.ElideRight
                    }

                    Detail {
                        text: row.entry?.spec ?? ""
                    }

                    Detail {
                        Layout.preferredWidth: 70
                        text: `${Math.round((row.entry?.limit ?? 0) / 1024)}k`
                    }

                    Detail {
                        Layout.preferredWidth: 80
                        text: row.entry?.exists ? `${Llama.gigabytes(row.entry.size)} GB` : Tr.t("no file")
                        color: row.entry?.exists ? Theme.textDim : Theme.error
                    }

                    IconButton {
                        size: 40
                        icon: row.active ? "eject" : "play_arrow"
                        color: "transparent"
                        enabled: !row.busy && Llama.running && (row.entry?.exists ?? false)
                        onClicked: Llama.toggleModel(row.entry.name, row.entry.status)
                    }
                }
            }
        }
    }

    Card {
        visible: (Llama.info?.events ?? []).length > 0
        spacing: 4

        Repeater {
            model: (Llama.info?.events ?? []).slice(-4)

            RowLayout {
                id: event

                required property var modelData

                Layout.fillWidth: true
                spacing: 14

                Label {
                    text: Time.clock(new Date(event.modelData.time * 1000))
                    color: Theme.textDim
                    font.family: Daemon.monoFont
                    font.pixelSize: 13
                }

                Label {
                    Layout.fillWidth: true
                    text: event.modelData.text
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    font.weight: Font.Normal
                    elide: Text.ElideRight
                }
            }
        }
    }

    component Detail: Label {
        horizontalAlignment: Text.AlignRight
        color: Theme.textDim
        font.pixelSize: 13
        font.weight: Font.Normal
    }

    component Legend: RowLayout {
        id: legend

        property color color
        property alias text: caption.text

        spacing: 6

        Rectangle {
            implicitWidth: 10
            implicitHeight: 10
            radius: 5
            color: legend.color
        }

        Label {
            id: caption

            color: Theme.textDim
            font.pixelSize: 12
            font.weight: Font.Medium
        }
    }
}
