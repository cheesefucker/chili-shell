pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "toml.js" as Toml

// Reads and changes the settings in the file of chili-d, which uses them as soon as they are
// saved. Keys are like "frame.thickness".
Singleton {
    id: root

    readonly property string home: Quickshell.env("HOME") ?? ""
    readonly property string path: Quickshell.env("CHILI_CONFIG") || `${Quickshell.env("XDG_CONFIG_HOME") || `${home}/.config`}/chili-shell/config.toml`
    readonly property string shortPath: path.startsWith(`${home}/`) ? `~${path.slice(home.length)}` : path
    // What was asked for, until chili-d answers.
    property var asked: ({})
    property var waiting: ({})
    // What is written in the file. The rest is as it comes.
    property var written: []
    property string trouble: ""

    function read(key: string): var {
        if (asked[key] !== undefined)
            return asked[key];
        const [table, name] = key.split(".");
        return Daemon.config[table]?.[name];
    }

    function changed(key: string): bool {
        return written.includes(key);
    }

    function write(key: string, next: var): void {
        if (JSON.stringify(read(key)) === JSON.stringify(next))
            return;
        asked = Object.assign({}, asked, {
            [key]: next
        });
        plan(key, next);
    }

    // Back to how it comes.
    function reset(key: string): void {
        const left = Object.assign({}, asked);
        delete left[key];
        asked = left;
        plan(key, null);
    }

    function plan(key: string, next: var): void {
        trouble = "";
        waiting[key] = next;
        // Not for every step of a slider.
        if (!saving.running)
            saving.start();
    }

    function save(): void {
        const changes = waiting;
        waiting = {};
        try {
            // Somebody may have changed it by hand.
            file.reload();
            file.waitForJob();
            const before = file.text();
            let text = before;
            for (const key in changes)
                text = changes[key] === null ? Toml.unset(text, key) : Toml.set(text, key, changes[key]);
            if (text !== before)
                file.setText(text);
            look(text);
        } catch (error) {
            asked = {};
            trouble = error.message;
        }
        settling.restart();
    }

    function look(text: string): void {
        try {
            written = Toml.paths(text);
        } catch (error) {
            written = [];
        }
    }

    Timer {
        id: saving

        interval: 180
        onTriggered: root.save()
    }

    // By then chili-d has answered, or there was nothing to answer.
    Timer {
        id: settling

        interval: 1500
        onTriggered: {
            if (!saving.running)
                root.asked = {};
        }
    }

    Connections {
        target: Daemon

        function onFailed(message: string): void {
            if (settling.running)
                root.trouble = message.replace(/, expected one of.*/, "");
        }
    }

    FileView {
        id: file

        path: root.path
        blockLoading: true
        blockWrites: true
        watchChanges: true
        printErrors: false
        onFileChanged: {
            // Somebody else has changed it, and perhaps repaired.
            if (!settling.running)
                root.trouble = "";
            reload();
        }
        onLoaded: root.look(text())
        onSaveFailed: root.trouble = `Cannot write ${root.shortPath}`
    }
}
