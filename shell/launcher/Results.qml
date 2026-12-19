import QtQuick
import Quickshell
import qs.services

// Finds what the launcher shows.
QtObject {
    id: root

    property string query: ""
    property string tab: Panels.tab
    property int limit: 7
    readonly property var tabs: ["all", "apps", "projects", "clipboard", "emoji", "commands"]

    // Last answers of chili-d by kind.
    property var answers: ({})

    readonly property var list: {
        switch (tab) {
        case "apps":
            return apps();
        case "projects":
            return projects();
        case "clipboard":
            return clipboard();
        case "emoji":
            return emoji();
        case "commands":
            return commands();
        }
        if (!query.trim())
            return [...apps().slice(0, limit - Math.min(3, projects().length)), ...projects().slice(0, 3)];
        return [...calculation(), ...mixed()].slice(0, limit);
    }

    // Apps and projects compete by the quality of the match, commands come last.
    function mixed(): var {
        const wanted = query.trim().toLowerCase();
        const found = [...apps().slice(0, limit), ...projects().slice(0, 3)];
        const rated = found.map((item, index) => [item, Apps.best(item.title, wanted) - index * 0.1]);
        rated.sort(([, a], [, b]) => b - a);
        const ran = commands().slice(0, 2);
        return [...rated.map(([item]) => item).slice(0, limit - ran.length), ...ran];
    }

    function apps(): var {
        return Apps.search(query).map(entry => ({
                    title: entry.name,
                    detail: entry.genericName || entry.comment,
                    image: Apps.icon(entry, entry.id),
                    icon: "",
                    tag: "",
                    open: () => Apps.launch(entry)
                }));
    }

    function projects(): var {
        const wanted = query.trim().toLowerCase();
        const items = answers.projects ?? [];
        const found = wanted ? items.filter(item => Apps.best(item.title, wanted) >= 15) : items;
        if (wanted)
            found.sort((a, b) => Apps.best(b.title, wanted) - Apps.best(a.title, wanted));
        return found.map(item => ({
                    title: item.title,
                    detail: item.count === null ? item.detail : `${item.detail} · ${item.count ? Tr.count(item.count, ["change", "changes"], ["изменение", "изменения", "изменений"]) : Tr.t("clean")}`,
                    icon: item.icon,
                    tag: item.run.length > 1 ? Tr.t("Open set") : item.tag,
                    open: () => Apps.run(item.run, item.id),
                    // The folder instead of the set.
                    alternative: () => Quickshell.execDetached(["xdg-open", item.id])
                }));
    }

    function clipboard(): var {
        const wanted = query.trim().toLowerCase();
        return (answers.clipboard ?? []).filter(item => !wanted || item.title.toLowerCase().includes(wanted)).map(item => ({
                    title: item.title,
                    detail: "",
                    picture: item.image ? `file://${item.image}` : "",
                    icon: item.icon,
                    tag: "",
                    open: () => act("copy", item.id),
                    remove: () => {
                        act("delete", item.id);
                        answers = Object.assign({}, answers, {
                            clipboard: answers.clipboard.filter(other => other.id !== item.id)
                        });
                    }
                }));
    }

    function act(action: string, id: string): void {
        Daemon.send({
            cmd: "clipboard",
            action: action,
            id: id
        });
    }

    function emoji(): var {
        return (answers.emoji ?? []).map(item => ({
                    title: item.title,
                    detail: item.detail,
                    icon: "",
                    tag: "",
                    open: () => Quickshell.execDetached(["wl-copy", item.id])
                }));
    }

    function commands(): var {
        return (answers.commands ?? []).map(item => ({
                    title: item.title,
                    detail: Tr.t("Run command"),
                    icon: item.icon,
                    tag: "",
                    open: () => Apps.run(item.run, ""),
                    alternative: () => Quickshell.execDetached(["xdg-terminal-exec", "sh", "-c", `${item.title}; exec \${SHELL:-sh}`])
                }));
    }

    function calculation(): var {
        const text = query.replace(/,/g, ".").replace(/[×·]/g, "*").replace(/÷/g, "/").replace(/\^/g, "**");
        // Only digits and operators get through, so this cannot run anything.
        if (!/^[\d\s.+\-*\/%()]+$/.test(text) || !/\d\s*[+\-*\/%)]+\s*[\d(]/.test(text))
            return [];
        try {
            const value = eval(text);
            if (!Number.isFinite(value))
                return [];
            const shown = String(parseFloat(value.toPrecision(12)));
            return [
                {
                    title: shown,
                    detail: Tr.t("Copy the result"),
                    icon: "calculate",
                    tag: "",
                    open: () => Quickshell.execDetached(["wl-copy", shown])
                }
            ];
        } catch (error) {
            return [];
        }
    }

    function ask(kind: string): void {
        Daemon.send({
            cmd: "search",
            kind: kind,
            text: query.trim()
        });
    }

    function refresh(): void {
        if (tab === "clipboard" || tab === "emoji")
            ask(tab);
        if (["all", "commands"].includes(tab)) {
            if (query.trim().length > 1)
                ask("commands");
            else
                answers = Object.assign({}, answers, {
                    commands: []
                });
        }
    }

    onQueryChanged: {
        if (tab !== "clipboard")
            refresh();
    }
    onTabChanged: refresh()

    Component.onCompleted: {
        ask("projects");
        refresh();
    }

    readonly property Connections connections: Connections {
        target: Daemon

        function onResultsReceived(kind: string, text: string, items: var): void {
            // Answers to an older query are of no use.
            const stale = ["emoji", "commands"].includes(kind) && text !== root.query.trim();
            if (!stale)
                root.answers = Object.assign({}, root.answers, {
                    [kind]: items
                });
        }
    }
}
