import QtQuick
import Quickshell
import qs.services

// Finds what the launcher shows.
QtObject {
    id: root

    property string query: ""
    property string tab: Panels.tab
    property int limit: 7
    readonly property var tabs: ["all", "apps", "projects", ...(Tools.nia ? ["music"] : []), "clipboard", "emoji", "commands"]

    // Last answers of chili-d by kind.
    property var answers: ({
            projects: Apps.projects
        })

    readonly property var list: {
        switch (tab) {
        case "apps":
            return apps();
        case "projects":
            return projects();
        case "music":
            return music();
        case "clipboard":
            return clipboard();
        case "emoji":
            return emoji();
        case "commands":
            return commands();
        }
        if (!query.trim())
            return [...apps(limit - Math.min(3, projects().length)), ...projects().slice(0, 3)];
        return [...calculation(), ...mixed()].slice(0, limit);
    }

    // Apps and projects compete by the quality of the match, commands come last.
    function mixed(): var {
        const wanted = query.trim().toLowerCase();
        const found = [...apps(limit), ...settings().slice(0, 2), ...projects().slice(0, 3)];
        const rated = found.map((item, index) => [item, Apps.best(item.title, wanted) - index * 0.1]);
        rated.sort(([, a], [, b]) => b - a);
        const rest = [...folders().slice(0, 2), ...music().slice(0, 2), ...commands().slice(0, 2)];
        // Leaves room for the others, unless there are few good matches.
        const main = rated.map(([item]) => item).slice(0, Math.max(3, limit - rest.length));
        return [...main, ...rest];
    }

    function apps(most = Infinity): var {
        return Apps.search(query).slice(0, most).map(entry => ({
                    title: entry.name,
                    detail: entry.genericName || entry.comment,
                    image: Apps.icon(entry, entry.id),
                    icon: "",
                    tag: "",
                    open: () => Apps.launch(entry)
                }));
    }

    function settings(): var {
        const wanted = query.trim().toLowerCase();
        if (wanted.length < 2)
            return [];
        const pages = Pages.order.filter(name => Apps.best(Pages.pages[name].title, wanted) >= 15);
        const all = "settings".startsWith(wanted) ? [Panels.page] : [];
        return [...all, ...pages].map((name, index) => ({
                    title: index < all.length ? "Settings" : Pages.pages[name].title,
                    detail: index < all.length ? "Of the shell" : "Settings",
                    icon: index < all.length ? "settings" : Pages.pages[name].icon,
                    tag: "",
                    open: () => Panels.settings(name)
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
                    detail: item.count === null ? item.detail : `${item.detail}${item.count ? ` · ${item.count} changed` : ""}`,
                    icon: item.icon,
                    tag: item.run.length > 1 ? "" : item.tag,
                    open: () => Apps.run(item.run, item.id),
                    // The folder instead of the set.
                    other: "folder",
                    alternative: () => Apps.start(["xdg-open", item.id], "")
                }));
    }

    function folders(): var {
        // The projects are folders too.
        const known = (answers.projects ?? []).map(item => item.id);
        return (answers.folders ?? []).filter(item => !known.includes(item.id)).map(item => ({
                    title: item.title,
                    detail: item.detail,
                    icon: item.icon,
                    tag: "",
                    open: () => Apps.start(["xdg-open", item.id], ""),
                    other: "editor",
                    alternative: () => Apps.run([Daemon.config.projects?.open ?? "xdg-open ."], item.id)
                }));
    }

    // Albums and artists of nia. They play at once, or open in the player.
    function music(): var {
        return (answers.music ?? []).map(item => ({
                    title: item.title,
                    detail: item.detail,
                    picture: item.picture,
                    icon: item.icon,
                    tag: "",
                    open: () => Apps.start(["nia", "--play", item.id], ""),
                    other: "player",
                    alternative: () => Apps.start(["nia", "--open", item.id], "")
                }));
    }

    function askNia(): void {
        const text = query.trim();
        const request = new XMLHttpRequest();
        request.onreadystatechange = () => {
            if (request.readyState !== XMLHttpRequest.DONE || text !== query.trim())
                return;
            let found = [];
            try {
                const answer = JSON.parse(request.responseText);
                const reply = Array.isArray(answer) ? {
                    albums: answer
                } : answer;
                const artists = (reply.artists ?? []).filter(artist => artist.id).map(artist => ({
                            id: `artist:${artist.id}`,
                            title: artist.name,
                            detail: "Artist",
                            icon: "artist",
                            picture: ""
                        }));
                const albums = (reply.albums ?? []).filter(album => album.id).map(album => ({
                            id: `album:${album.id}`,
                            title: album.title,
                            detail: [album.artist, album.year].filter(Boolean).join(" · "),
                            icon: "album",
                            picture: album.has_cover ? `${Daemon.niaServer}/api/albums/${album.id}/cover` : ""
                        }));
                const wanted = text.toLowerCase();
                found = [...artists, ...albums];
                if (wanted)
                    found.sort((a, b) => Apps.best(b.title, wanted) - Apps.best(a.title, wanted));
            } catch (error) {
                // The server of nia is not running.
            }
            root.answers = Object.assign({}, root.answers, {
                music: found.slice(0, 30)
            });
        };
        // An empty search is an error for nia, so the newest albums are shown instead.
        request.open("GET", Daemon.niaServer + (text ? `/api/search?q=${encodeURIComponent(text)}` : "/api/albums?limit=30"));
        request.send();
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
                    open: () => Apps.start(["wl-copy", item.id], "")
                }));
    }

    function commands(): var {
        return (answers.commands ?? []).map(item => ({
                    title: item.title,
                    detail: "Run command",
                    icon: item.icon,
                    tag: "",
                    open: () => Apps.run(item.run, ""),
                    other: "terminal",
                    alternative: () => Apps.start(["xdg-terminal-exec", "sh", "-c", `${item.title}; exec \${SHELL:-sh}`], "")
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
                    detail: "Copy the result",
                    icon: "calculate",
                    tag: "",
                    open: () => Apps.start(["wl-copy", shown], "")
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

    function forget(kinds: var): void {
        if (!kinds.some(kind => answers[kind] !== undefined))
            return;
        const left = Object.assign({}, answers);
        for (const kind of kinds)
            delete left[kind];
        answers = left;
    }

    function refresh(): void {
        const asked = query.trim().length > 1;
        if (tab === "all" && !asked)
            forget(["folders", "music"]);
        else if (tab === "all")
            ask("folders");
        if (Tools.nia && Daemon.niaServer && (tab === "music" || tab === "all" && asked))
            askNia();
        if (tab === "clipboard" || tab === "emoji")
            ask(tab);
        if (["all", "commands"].includes(tab)) {
            if (query.trim().length > 1)
                ask("commands");
            else
                forget(["commands"]);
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
            const stale = ["emoji", "commands", "folders"].includes(kind) && text !== root.query.trim();
            // The list is not made anew for the same answer.
            if (kind === "projects") {
                if (JSON.stringify(items) === JSON.stringify(Apps.projects))
                    return;
                Apps.projects = items;
            }
            if (!stale)
                root.answers = Object.assign({}, root.answers, {
                    [kind]: items
                });
        }
    }
}
