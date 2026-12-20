import QtQuick
import qs.components
import qs.effects
import qs.services

// The language model that works now: how much memory it takes and how fast it is.
Part {
    id: root

    readonly property var model: Llama.loaded
    readonly property real total: Llama.gpu?.vramTotal ? Math.round(Llama.gpu.vramTotal / 1073741824) : 16
    readonly property bool working: model?.phase === "generating" || model?.phase === "prompt"

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--

    onModelChanged: waves?.spawn(200, 60, 1.2, null)

    Label {
        x: 22
        y: 18
        width: 180
        height: 32
        text: root.model?.name ?? Llama.info?.loading ?? (Llama.waiting || Tr.t("No model"))
        font.pixelSize: 20
        elide: Text.ElideRight
    }

    Label {
        x: 22
        y: 54
        width: 180
        text: {
            if (!Llama.online)
                return Tr.t("llamactl does not answer");
            if (Llama.info?.service !== "active")
                return Tr.t(Llama.info?.service === "paused" ? "Paused" : "Stopped");
            if (Llama.info.loading || Llama.waiting)
                return Tr.t("Loading");
            if (root.model === null)
                return Tr.t("Loads on request");
            return Tr.t(root.model.phase === "generating" ? "Generating" : root.model.phase === "prompt" ? "Reading the prompt" : "Waiting");
        }
        color: root.working ? Theme.primary : Theme.textDim
        font.pixelSize: 14
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
    }

    MouseArea {
        width: 200
        height: parent.height
        onClicked: Panels.part("models")
    }

    Spring {
        id: load

        target: Llama.gpu?.vramTotal ? Llama.gpu.vramUsed / Llama.gpu.vramTotal : 0
        stiffness: 24
        damping: 9
        precision: 0.001
    }

    Marks {
        id: cells

        readonly property real level: Math.max(0, load.value)
        readonly property real count: Math.min(32, root.total)

        x: 214
        y: 22
        width: 384
        height: 48
        shader: "cells"
        waves: root.waves
        fill: root.model === null ? Theme.textDim : Theme.primary

        MouseArea {
            anchors.fill: parent
            anchors.margins: -10
            onClicked: {
                if (root.model !== null)
                    Llama.toggleModel(root.model.name, "loaded");
                else
                    Panels.part("models");
            }
        }
    }

    Label {
        x: 216
        y: 82
        text: `${(Math.max(0, load.value) * root.total).toFixed(1)} ${Tr.t("of")} ${root.total} ${Tr.t("GB")}`
        color: Theme.textDim
        font.pixelSize: 14
    }

    Label {
        x: 598 - width
        y: 82
        visible: root.model !== null
        text: `${Tr.t("Context")} ${Math.round((root.model?.used ?? 0) / 1024)}k/${Math.round((root.model?.nCtx ?? 0) / 1024)}k`
        color: Theme.textDim
        font.pixelSize: 14
    }

    Digits {
        x: parent.width - 22 - width
        y: 22
        cell: 10
        waves: root.waves
        text: Math.round(Math.min(999, Llama.speed))
        fill: root.working ? Theme.error : root.model !== null ? Theme.text : Theme.hatch
    }

    Label {
        x: parent.width - 22 - width
        y: 82
        text: Tr.t("t/s") + (Llama.idle ? ` ${Tr.t("average")}` : "")
        color: Theme.textDim
        font.pixelSize: 14
    }
}
