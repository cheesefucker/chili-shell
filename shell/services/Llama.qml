pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Local language models, through llamactl. It is asked only while somebody looks.
Singleton {
    id: root

    readonly property int historyLength: 40

    property int watchers: 0
    property var info: null
    // Whether the answers keep coming.
    property bool online: false
    readonly property var loaded: info?.model ?? null
    readonly property var gpu: info?.gpu ?? null
    readonly property var system: info?.system ?? null
    readonly property var models: info?.models ?? []
    readonly property bool running: info?.service === "active"
    readonly property bool idle: loaded?.phase === "idle"
    readonly property real speed: (idle ? loaded?.avgGen : loaded?.genSpeed) ?? 0
    // Tokens per second, oldest first.
    property var speeds: []
    // What was asked for last, until the answer shows it.
    property string waiting: ""

    function run(args: var): void {
        Quickshell.execDetached({
            command: ["env", `PATH=${Tools.path}`, "llamactl", ...args]
        });
    }

    function toggleService(): void {
        run([running ? "pause" : info?.service === "paused" ? "resume" : "start"]);
    }

    function toggleModel(name: string, status: string): void {
        if (status === "loaded") {
            run(["unload", name]);
        } else if (running && status !== "loading" && waiting !== name) {
            waiting = name;
            run(["load", name]);
        }
    }

    function tokens(count: var): string {
        return count >= 1000 ? `${(count / 1000).toFixed(count >= 10000 ? 0 : 1)}k` : `${Math.round(count || 0)}`;
    }

    function gigabytes(bytes: real): string {
        return (bytes / 1073741824).toFixed(1);
    }

    function receive(line: string): void {
        try {
            const next = JSON.parse(line);
            if (next.error)
                return;
            info = next;
            online = true;
            silence.restart();
            speeds = [...speeds.slice(1 - historyLength), next.model && next.model.phase !== "idle" ? next.model.genSpeed : 0];
            const asked = next.models?.find(model => model.name === waiting);
            if (asked?.status === "loaded" || next.model?.name === waiting)
                waiting = "";
        } catch (error) {
            console.warn("llamactl:", error.message);
        }
    }

    Process {
        command: ["env", `PATH=${Tools.path}`, "llamactl", "watch", "--interval", "1"]
        running: root.watchers > 0
        stdout: SplitParser {
            onRead: line => root.receive(line)
        }
    }

    Timer {
        id: silence

        interval: 5000
        onTriggered: root.online = false
    }

    Timer {
        interval: 120000
        running: root.waiting !== ""
        onTriggered: root.waiting = ""
    }
}
