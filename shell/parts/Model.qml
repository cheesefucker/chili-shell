import QtQuick
import qs.components
import qs.effects
import qs.services


// The language model that works now: what it does, and how fast.
Part {
    id: root

    readonly property var model: Llama.loaded
    readonly property bool working: model?.phase === "generating" || model?.phase === "prompt"

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--
    onWorkingChanged: waves?.tear(0.5)

    Words {
        x: 18
        y: 10
        width: parent.width - 200
        font.pixelSize: 19
        text: root.model?.name ?? Llama.info?.loading ?? (Llama.waiting || "No model")
        elide: Text.ElideRight
    }

    Words {
        x: 18
        y: 39
        text: {
            if (!Llama.online)
                return "Offline";
            if (Llama.info?.service !== "active")
                return Llama.info?.service === "paused" ? "Paused" : "Stopped";
            if (Llama.info.loading || Llama.waiting)
                return "Loading";
            if (root.model === null)
                return "Empty";
            return root.model.phase === "generating" ? "Writing" : root.model.phase === "prompt" ? "Reading" : `Idle for ${Monitor.span(root.model.idle ?? 0)}`;
        }
        color: root.working ? Theme.accent : Theme.textDim
    }

    Words {
        id: unit

        x: parent.width - width - 18
        y: 38
        text: "t/s"
        color: Theme.textDim
    }

    Words {
        x: unit.x - width - 8
        y: 6
        text: Math.round(Math.min(999, Llama.speed))
        font.pixelSize: 48
        color: root.working ? Theme.accent : root.model !== null ? Theme.text : Theme.low
    }

    Screen {
        x: 15
        y: 76
        width: parent.width - 30
        height: 60

        Scope {
            anchors.fill: parent
            time: root.time
            values: {
                const peak = Math.max(10, ...Llama.speeds);
                return Llama.speeds.map(speed => speed / peak);
            }
        }
    }

    Pair {
        x: 18
        y: 144
        width: parent.width - 36
        title: "Context"
        text: `${Llama.tokens(root.model?.used)} / ${Llama.tokens(root.model?.nCtx)}`
    }

    Meter {
        x: 18
        y: 177
        width: parent.width - 36
        height: 12
        part: root.model?.nCtx ? root.model.used / root.model.nCtx : 0
        fill: part > 0.9 ? Theme.error : Theme.text
    }

    Grid {
        id: grid

        x: 18
        y: 202
        width: parent.width - 36
        columns: 2
        columnSpacing: 28

        Repeater {
            model: [["Reads", `${Math.round(root.model?.promptSpeed || root.model?.avgPrompt || 0)} t/s`], ["Written", Llama.tokens(root.model?.totalPredicted)], ["Cached", Llama.tokens(root.model?.totalCached)], ["Read", Llama.tokens(root.model?.totalPrompt)], ["Drafts", root.model?.specAccept >= 0 ? `${Math.round(root.model.specAccept * 100)}%` : "–"], ["Unloads in", root.model?.unloadIn > 0 ? Monitor.span(root.model.unloadIn) : "–"]]

            Pair {
                required property var modelData

                width: (grid.width - 28) / 2
                title: modelData[0]
                text: modelData[1]
            }
        }
    }
}
