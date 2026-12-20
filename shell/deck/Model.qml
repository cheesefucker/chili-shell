import QtQuick
import qs.effects
import qs.parts
import qs.services

// The language model that works now: how much memory it takes and how fast it is.
Part {
    id: root

    title: "Model"

    readonly property var model: Llama.loaded
    readonly property bool working: model?.phase === "generating" || model?.phase === "prompt"

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--
    onWorkingChanged: waves?.tear(0.5)

    Words {
        x: 18
        y: 15
        width: 215
        text: root.model?.name ?? Llama.info?.loading ?? (Llama.waiting || "No model")
        elide: Text.ElideRight
    }

    Words {
        x: 18
        y: 43
        width: 215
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
        color: root.working ? Theme.accent : Theme.textDim
    }

    MouseArea {
        width: 250
        height: parent.height
        onClicked: Panels.part("models")
    }

    Rule {
        x: 250
        height: parent.height
    }

    // Tokens in a second, as long as it is remembered.
    Gauge {
        x: 260
        y: 10
        width: rest.x - x - 10
        height: parent.height - 20
        time: root.time
        values: {
            const peak = Math.max(10, ...Llama.speeds);
            return Llama.speeds.map(speed => speed / peak);
        }
    }

    Rule {
        id: rest

        x: parent.width - 238
        height: parent.height
    }

    Words {
        x: rest.x + 15
        y: 6
        text: `${Math.round(Math.min(999, Llama.speed))}`.padStart(2, "0")
        font.pixelSize: 33
        color: root.working ? Theme.accent : root.model !== null ? Theme.text : Theme.low
    }

    Words {
        x: parent.width - 18 - width
        y: 7
        text: "t/s"
        color: Theme.textDim
    }

    Words {
        x: parent.width - 18 - width
        y: 29
        text: `${Llama.gigabytes(Llama.gpu?.vramUsed ?? 0)}G`
    }

    Marks {
        readonly property real time: root.time
        readonly property real level: Llama.gpu?.vramTotal ? Llama.gpu.vramUsed / Llama.gpu.vramTotal : 0

        x: rest.x + 15
        y: 58
        width: 205
        height: 23
        shader: "code"

        MouseArea {
            anchors.fill: parent
            anchors.margins: -4
            onClicked: {
                if (root.model !== null)
                    Llama.toggleModel(root.model.name, "loaded");
                else
                    Panels.part("models");
            }
        }
    }
}
