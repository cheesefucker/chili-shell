pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root

    // They are read a few at a time, and everything that shows them would be made anew for each
    // of these steps. So the list waits until there are no more.
    property var list: []
    readonly property var found: DesktopEntries.applications.values.filter(entry => !entry.noDisplay)
    readonly property var launches: store.launches
    // The last answer of chili-d, so that the launcher does not start without them.
    property var projects: []
    // Where the icons were found.
    readonly property var icons: ({})

    readonly property string latin: "qwertyuiop[]asdfghjkl;'zxcvbnm,."
    readonly property string cyrillic: "йцукенгшщзхъфывапролджэячсмитьбю"

    onFoundChanged: settling.restart()
    Component.onCompleted: list = found

    Timer {
        id: settling

        interval: 60
        onTriggered: root.list = root.found
    }

    function launch(entry: DesktopEntry): void {
        store.launches = Object.assign({}, store.launches, {
            [entry.id]: (store.launches[entry.id] ?? 0) + 1
        });
        file.writeAdapter();
        start(entry.runInTerminal ? ["xdg-terminal-exec", ...entry.command] : entry.command, entry.workingDirectory);
    }

    // Programs do not get the settings that shell.qml makes for the shell alone.
    function start(command: var, directory: string): void {
        Quickshell.execDetached({
            command: command,
            workingDirectory: directory || Quickshell.env("HOME"),
            environment: {
                mesa_glthread: null,
                GALLIUM_THREAD: null
            }
        });
    }

    function icon(entry: var, fallback: string): string {
        const name = entry?.icon || fallback;
        // The search looks through many directories.
        if (icons[name] === undefined)
            icons[name] = Quickshell.iconPath(name, "application-x-executable");
        return icons[name];
    }

    // Runs shell commands side by side.
    function run(commands: var, directory: string): void {
        for (const command of commands)
            start(["sh", "-c", command], directory);
    }

    // The same keys in the other layout: "сркщьу" is "chrome".
    function swapLayout(text: string): string {
        return Array.from(text).map(char => {
            const ru = cyrillic.indexOf(char);
            if (ru >= 0)
                return latin[ru];
            const en = latin.indexOf(char);
            return en >= 0 ? cyrillic[en] : char;
        }).join("");
    }

    // How well a text matches a lowercase query. Zero means not at all.
    function score(text: string, query: string): real {
        const name = text.toLowerCase();
        const at = name.indexOf(query);
        if (at === 0)
            return name.length === query.length ? 100 : 80;
        if (at > 0)
            return /[\s\-_.\/]/.test(name[at - 1]) ? 60 : 40;
        // Letters in the same order, for example "fx" for "firefox".
        let position = -1;
        for (const char of query) {
            position = name.indexOf(char, position + 1);
            if (position < 0)
                return 0;
        }
        return query.length > 1 && name[0] === query[0] ? 15 : 0;
    }

    function best(text: string, query: string): real {
        return Math.max(score(text, query), 0.9 * score(text, swapLayout(query)));
    }

    function search(query: string): var {
        const wanted = query.trim().toLowerCase();
        const often = entry => Math.min(19, 4 * Math.log2(1 + (launches[entry.id] ?? 0)));
        const found = list.map(entry => {
            if (!wanted)
                return [entry, 1 + often(entry)];
            const rating = Math.max(best(entry.name, wanted), 0.7 * best(entry.genericName ?? "", wanted), ...Array.from(entry.keywords ?? []).map(word => 0.5 * best(word, wanted)));
            return [entry, rating >= 10 ? rating + often(entry) : 0];
        }).filter(([, rating]) => rating > 0);
        found.sort(([a, x], [b, y]) => y - x || a.name.localeCompare(b.name));
        return found.map(([entry]) => entry);
    }

    FileView {
        id: file

        path: Quickshell.statePath("launches.json")
        blockLoading: true
        printErrors: false

        JsonAdapter {
            id: store

            property var launches: ({})
        }
    }
}
