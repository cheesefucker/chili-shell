import QtQuick
import qs.components
import qs.effects
import qs.services

// The language model that works now: how much memory it takes and how fast it is.
Part {
    id: root

    title: "Model"

    readonly property var model: Llama.loaded
    readonly property bool working: model?.phase === "generating" || model?.phase === "prompt"

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--

    Label {
        x: 12
        y: 8
        width: speed.x - x - 12
        text: root.model?.name ?? Llama.info?.loading ?? (Llama.waiting || "No model")
        elide: Text.ElideRight
    }

    Label {
        x: 12
        y: 28
        text: {
            if (!Llama.online)
                return "Offline";
            if (Llama.info?.service !== "active")
                return Llama.info?.service === "paused" ? "Paused" : "Stopped";
            if (Llama.info.loading || Llama.waiting)
                return "Loading";
            if (root.model === null)
                return "Empty";
            const phase = root.model.phase === "generating" ? "Writing" : root.model.phase === "prompt" ? "Reading" : "Idle";
            return `${phase} ${Math.round((root.model.used ?? 0) / 1024)}K/${Math.round((root.model.nCtx ?? 0) / 1024)}K`;
        }
        color: root.working ? Theme.accent : Theme.dull
    }

    // Tokens in a second.
    Label {
        id: speed

        x: parent.width - 14 - width
        y: 10
        visible: root.model !== null
        text: Math.round(Math.min(999, Llama.speed))
        zoom: 2
        color: root.working ? Theme.accent : Theme.text
    }

    MouseArea {
        width: parent.width
        height: 48
        onClicked: Panels.part("models")
    }

    Value {
        x: 8
        y: 54
        width: parent.width - 16
        title: "VRAM"
        text: `${Llama.gigabytes(Llama.gpu?.vramUsed ?? 0)} / ${Llama.gigabytes(Llama.gpu?.vramTotal ?? 0)} GB`
        level: Llama.gpu?.vramTotal ? Llama.gpu.vramUsed / Llama.gpu.vramTotal : 0
        bright: hold.containsMouse

        MouseArea {
            id: hold

            anchors.fill: parent
            hoverEnabled: true
            onClicked: {
                if (root.model !== null)
                    Llama.toggleModel(root.model.name, "loaded");
                else
                    Panels.part("models");
            }
        }
    }
}
