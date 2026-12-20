import QtQuick
import qs.components
import qs.effects
import qs.services

// The language model that works now: how much memory it takes and how fast it is.
Part {
    id: root

    icon: "neurology"

    readonly property var model: Llama.loaded
    readonly property bool working: model?.phase === "generating" || model?.phase === "prompt"

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--

    onModelChanged: waves?.spawn(200, 60, 1, null)

    Label {
        x: 14
        y: 10
        width: 176
        text: root.model?.name ?? Llama.info?.loading ?? (Llama.waiting || "No model")
        elide: Text.ElideRight
    }

    Label {
        x: 14
        y: 34
        width: 176
        text: {
            if (!Llama.online)
                return "Offline";
            if (Llama.info?.service !== "active")
                return Llama.info?.service === "paused" ? "Paused" : "Stopped";
            if (Llama.info.loading || Llama.waiting)
                return "Loading";
            if (root.model === null)
                return "Empty";
            return root.model.phase === "generating" ? "Writing" : root.model.phase === "prompt" ? "Reading" : "Idle";
        }
        color: root.working ? Theme.accent : Theme.textDim
    }

    Label {
        x: 14
        y: 58
        visible: root.model !== null
        text: `${Math.round((root.model?.used ?? 0) / 1024)}K/${Math.round((root.model?.nCtx ?? 0) / 1024)}K`
        color: Theme.textDim
    }

    MouseArea {
        width: 200
        height: parent.height
        onClicked: Panels.part("models")
    }

    Scope {
        x: 204
        y: 10
        width: 396
        height: 42
        length: 48
        values: {
            const peak = Math.max(10, ...Llama.speeds);
            return Llama.speeds.slice(-48).map(speed => speed / peak);
        }
        look: "columns"
    }

    Meter {
        x: 204
        y: 60
        width: 396
        part: Llama.gpu?.vramTotal ? Llama.gpu.vramUsed / Llama.gpu.vramTotal : 0
        fill: root.model === null ? Theme.textDim : Theme.text

        MouseArea {
            anchors.fill: parent
            anchors.margins: -8
            onClicked: {
                if (root.model !== null)
                    Llama.toggleModel(root.model.name, "loaded");
                else
                    Panels.part("models");
            }
        }
    }

    Label {
        x: parent.width - 14 - width
        y: 10
        text: Math.round(Math.min(999, Llama.speed))
        zoom: 3
        color: root.working ? Theme.accent : root.model !== null ? Theme.text : Theme.low
    }

    Label {
        x: parent.width - 14 - width
        y: 60
        text: "t/s"
        color: Theme.textDim
    }
}
