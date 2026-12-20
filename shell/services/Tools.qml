pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Optional programs. Controls that need a missing one are not shown.
Singleton {
    id: root

    property var found: []
    // Where programs of the user are. A session does not always know about it.
    readonly property string path: `${Quickshell.env("PATH") ?? ""}:${Quickshell.env("HOME") ?? ""}/.local/bin`
    readonly property bool nightLight: found.includes("hyprsunset")
    readonly property bool recorder: found.includes("gpu-screen-recorder")
    readonly property bool nia: found.includes("nia")
    readonly property bool llama: found.includes("llamactl")
    readonly property bool powerProfiles: found.includes("powerprofilesctl")

    function look(): void {
        search.running = true;
    }

    Process {
        id: search

        environment: ({
                PATH: root.path
            })
        command: ["sh", "-c", "for tool in hyprsunset gpu-screen-recorder powerprofilesctl nia llamactl; do command -v $tool >/dev/null && echo $tool; done; true"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: root.found = text.split("\n")
        }
    }
}
