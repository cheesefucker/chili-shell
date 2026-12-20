pragma Singleton

import QtQuick
import Quickshell

// Which programs open links, folders and files. chili-d knows and changes it.
Singleton {
    id: root

    property var list: []
    // Everything that is installed.
    property var programs: []
    // The kind whose programs are shown.
    property string opened
    // All of them, not only those that say they can open it.
    property bool every: false

    function find(id: string): var {
        return list.find(opener => opener.id === id) ?? null;
    }

    function unfold(id: string): void {
        every = false;
        opened = opened === id ? "" : id;
    }

    function choose(id: string, program: string): void {
        Daemon.send({
            cmd: "default",
            kind: id,
            program: program || null
        });
    }

    // Opens something, to see what comes.
    function attempt(sample: string): void {
        Panels.close();
        Apps.start(sample === "terminal" ? ["xdg-terminal-exec"] : ["xdg-open", sample], "");
    }

    function look(): void {
        Daemon.send({
            cmd: "defaults"
        });
    }

    // What is to know about it, if anything.
    function tell(opener: var): string {
        const name = opener.program?.name ?? "";
        const state = ({
                set: "",
                part: `Opens ${opener.opens} of ${opener.total} types. Choose it again to give it all`,
                missing: `${name} is not installed any more`,
                nobody: name ? "Nobody chose it, the system takes what it finds" : "Nothing opens it"
            })[opener.choice];
        return [state, opener.note].filter(Boolean).join("\n");
    }

    Connections {
        target: Daemon

        function onDefaultsReceived(openers: var, programs: var): void {
            if (JSON.stringify(openers) !== JSON.stringify(root.list))
                root.list = openers;
            if (programs.length !== root.programs.length)
                root.programs = programs;
        }
    }
}
