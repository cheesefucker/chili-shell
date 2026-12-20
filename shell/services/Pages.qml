pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Services.UPower

// What can be set, by pages and their parts. A row with a key belongs to the file of chili-d,
// the others know themselves how to read and write.
Singleton {
    id: root

    readonly property var groups: [
        {
            title: "Look",
            pages: ["appearance", "wallpaper", "effects"]
        },
        {
            title: "Desktop",
            pages: ["frame", "messages", "launcher", "defaults"]
        },
        {
            title: "Devices",
            pages: ["wifi", "bluetooth", "sound", "display", "input"]
        },
        {
            title: "System",
            pages: ["power", "lock", "health", "about"]
        }
    ]
    readonly property var order: groups.reduce((all, group) => [...all, ...group.pages.filter(shown)], [])

    readonly property var pages: ({
            appearance: {
                title: "Appearance",
                icon: "palette",
                parts: [
                    {
                        title: "Phosphor",
                        rows: [
                            {
                                kind: "tubes",
                                title: "Colours of the tube",
                                words: "palette theme"
                            }
                        ]
                    },
                    {
                        title: "From the wallpaper",
                        rows: [
                            {
                                kind: "choice",
                                key: "theme.mode",
                                title: "Ground",
                                detail: "For other programs",
                                options: [["dark", "Dark"], ["light", "Light"]]
                            },
                            {
                                kind: "choice",
                                key: "theme.style",
                                title: "Mood",
                                detail: "How bold the colours of Wall and of other programs are",
                                wide: true,
                                options: [["calm", "Calm"], ["accents", "Accents"], ["vibrant", "Vibrant"], ["expressive", "Expressive"], ["neutral", "Neutral"], ["monochrome", "Mono"]]
                            }
                        ]
                    },
                    {
                        title: "Other programs",
                        rows: [
                            {
                                kind: "text",
                                key: "theme.scheme",
                                title: "Palette file",
                                detail: "A scheme.json to use instead of the wallpaper",
                                hint: "From the wallpaper"
                            },
                            {
                                kind: "checks",
                                key: "theme.programs",
                                title: "Colours of the shell",
                                detail: "Who takes them. Some need a line in their own settings, README tells which",
                                words: "theme palette programs apps",
                                options: [["terminals", "Open terminals"], ["kitty", "kitty"], ["gtk", "GTK"], ["qt", "Qt"], ["hyprland", "Hyprland"], ["firefox", "Firefox"], ["telegram", "Telegram"], ["neovim", "Neovim"], ["btop", "btop"], ["cava", "cava"], ["fuzzel", "fuzzel"], ["hyprfm", "HyprFM"], ["kamina", "Kamina"]]
                            },
                            {
                                kind: "text",
                                key: "theme.hook",
                                title: "After a change",
                                detail: "A command. It gets the colours in $CHILI_SCHEME",
                                hint: "Nothing"
                            }
                        ]
                    }
                ]
            },
            wallpaper: {
                title: "Wallpaper",
                icon: "image",
                parts: [
                    {
                        title: "Pictures",
                        shown: () => Daemon.config.wallpaper.enabled,
                        rows: [
                            {
                                kind: "part",
                                source: "Wallpapers",
                                title: "Picture",
                                tall: 330
                            }
                        ]
                    },
                    {
                        title: "Source",
                        rows: [
                            {
                                kind: "switch",
                                key: "wallpaper.enabled",
                                title: "Draw the wallpaper",
                                detail: "Turn off if another program does it"
                            },
                            {
                                kind: "list",
                                key: "wallpaper.dirs",
                                title: "Folders with pictures",
                                hint: "Add a folder, like ~/Pictures"
                            }
                        ]
                    }
                ]
            },
            effects: {
                title: "Effects",
                icon: "crt",
                parts: [
                    {
                        title: "Everything",
                        rows: [
                            {
                                kind: "switch",
                                title: "Effects",
                                detail: "All of them at once. The choice below is kept",
                                read: () => Look.effects,
                                write: () => Look.toggle("effects")
                            }
                        ]
                    },
                    {
                        title: "Screen",
                        rows: [effect("crt", "CRT", "Lines and colours of an old screen"), effect("glow", "Light", "Around what shines"), effect("motion", "Motion", "Grain, waves and streams. Costs the most")]
                    },
                    {
                        title: "Life",
                        rows: [effect("trails", "Trails", "The hand bends the colours, panels leave a trail"), effect("glitches", "Glitch", "A fault now and then, and under a press"), effect("vision", "Vision", "Frames around the things on the wallpaper")]
                    }
                ]
            },
            frame: {
                title: "Frame and bar",
                icon: "select_window",
                parts: [
                    {
                        title: "Frame",
                        rows: [
                            {
                                kind: "slider",
                                key: "frame.thickness",
                                title: "Thickness",
                                detail: "Around the screen",
                                from: 0,
                                to: 30,
                                unit: "px"
                            },
                            {
                                kind: "slider",
                                key: "frame.rounding",
                                title: "Corners",
                                from: 0,
                                to: 48,
                                unit: "px"
                            },
                            {
                                kind: "switch",
                                key: "frame.windows",
                                title: "Windows like panels",
                                detail: "Hyprland draws their edges in the colours, width and corners of the panels"
                            }
                        ]
                    },
                    {
                        title: "Bar",
                        rows: [
                            {
                                kind: "switch",
                                key: "bar.autohide",
                                title: "Hide by itself",
                                detail: "Until the pointer touches the left edge"
                            },
                            {
                                kind: "slider",
                                key: "bar.workspaces",
                                title: "Workspaces",
                                detail: "That are always on the bar",
                                from: 1,
                                to: 10
                            }
                        ]
                    },
                    {
                        title: "Overview",
                        rows: [
                            {
                                kind: "list",
                                key: "overview.special",
                                title: "Special workspaces",
                                detail: "That are shown even when they are empty",
                                hint: "Add a name, like music"
                            }
                        ]
                    },
                    {
                        title: "Favourites",
                        rows: [
                            {
                                kind: "list",
                                key: "dock.apps",
                                title: "Apps that come first",
                                detail: "In the menu of apps in tablet mode. Names of their desktop files",
                                hint: "Add an app, like firefox"
                            }
                        ]
                    }
                ]
            },
            messages: {
                title: "Notifications",
                icon: "notifications",
                parts: [
                    {
                        title: "Notifications",
                        rows: [
                            {
                                kind: "switch",
                                title: "Silent",
                                detail: "They only go to the list. Until the shell restarts",
                                read: () => Notifications.silent,
                                write: next => Notifications.silent = next
                            },
                            {
                                kind: "slider",
                                key: "notifications.timeout",
                                title: "Stay on the screen",
                                from: 1,
                                to: 30,
                                unit: "s"
                            }
                        ]
                    },
                    {
                        title: "Short messages",
                        rows: [
                            {
                                kind: "checks",
                                key: "toasts.show",
                                title: "Tell about",
                                detail: "In the bottom right corner",
                                options: [["layout", "Layout"], ["locks", "Caps and Num"], ["sound", "Sound"], ["power", "Power"], ["connections", "Connections"], ["modes", "Modes"]]
                            }
                        ]
                    }
                ]
            },
            launcher: {
                title: "Launcher",
                icon: "apps",
                parts: [
                    {
                        title: "Projects",
                        rows: [
                            {
                                kind: "list",
                                key: "projects.dirs",
                                title: "Folders with projects",
                                detail: "Every folder inside is a project",
                                hint: "Add a folder"
                            },
                            {
                                kind: "text",
                                key: "projects.open",
                                title: "Open with",
                                detail: "A command. It starts in the folder of the project"
                            }
                        ]
                    },
                    {
                        title: "Search",
                        rows: [
                            {
                                kind: "switch",
                                key: "clipboard.history",
                                title: "Clipboard history",
                                detail: "Needs wl-clipboard and cliphist"
                            },
                            {
                                kind: "text",
                                key: "nia.server",
                                title: "Music server",
                                detail: "Where nia is",
                                shown: () => Tools.nia
                            }
                        ]
                    }
                ]
            },
            defaults: {
                title: "Default programs",
                icon: "open_in_new",
                parts: [
                    {
                        title: "What opens",
                        rows: [["browser", "Browser", "web links internet"], ["files", "Folders", "file manager"], ["terminal", "Terminal", "console"], ["text", "Text", "editor code"], ["image", "Pictures", "images photos viewer"], ["video", "Video", "player films"], ["audio", "Music", "player sound"], ["documents", "PDF and books", "reader documents"], ["archives", "Archives", "zip"], ["mail", "Mail", "letters"], ["torrents", "Torrents", "magnet"]].map(([name, title, words]) => ({
                                    kind: "opener",
                                    opener: name,
                                    title: title,
                                    words: `default programs open with ${words}`
                                }))
                    }
                ]
            },
            wifi: {
                title: "Wi-Fi",
                icon: "wifi",
                shown: () => Panels.modes.includes("wifi"),
                source: "Wifi",
                words: "network internet password"
            },
            bluetooth: {
                title: "Bluetooth",
                icon: "bluetooth",
                shown: () => Panels.modes.includes("bluetooth"),
                source: "Bluetooth",
                words: "headphones mouse pair"
            },
            sound: {
                title: "Sound",
                icon: "volume_up",
                shown: () => SystemStatus.sink !== null,
                parts: [
                    {
                        title: "Volume",
                        rows: [
                            {
                                kind: "part",
                                source: "Sound",
                                title: "Volume",
                                words: "mute loud",
                                tall: 148
                            }
                        ]
                    },
                    {
                        title: "Devices",
                        rows: [
                            {
                                kind: "part",
                                source: "Devices",
                                title: "Output and input",
                                words: "speaker microphone headphones",
                                tall: () => 92 + Math.max(1, SystemStatus.sinks.length, SystemStatus.sources.length) * 38
                            }
                        ]
                    },
                    {
                        title: "Programs",
                        rows: [
                            {
                                kind: "part",
                                source: "Mixer",
                                title: "Mixer",
                                words: "volume of programs",
                                tall: 170
                            }
                        ]
                    }
                ]
            },
            display: {
                title: "Screen",
                icon: "light_mode",
                parts: [
                    {
                        title: "Light",
                        rows: [
                            {
                                kind: "slider",
                                title: "Brightness",
                                from: 1,
                                to: 100,
                                unit: "%",
                                shown: () => Daemon.brightness >= 0,
                                read: () => Daemon.brightness,
                                write: next => Daemon.send({
                                        cmd: "brightness",
                                        percent: next
                                    })
                            },
                            {
                                kind: "switch",
                                title: "Night light",
                                detail: "Warm colours for the evening",
                                shown: () => Tools.nightLight,
                                read: () => NightLight.active,
                                write: next => NightLight.active = next
                            }
                        ]
                    },
                    {
                        title: "Rotation",
                        rows: [
                            {
                                kind: "switch",
                                key: "rotation.auto",
                                title: "Rotate by itself",
                                detail: "In tablet mode. Needs iio-sensor-proxy"
                            },
                            {
                                kind: "text",
                                key: "rotation.output",
                                title: "Screen to rotate",
                                hint: "The built-in one"
                            }
                        ]
                    }
                ]
            },
            input: {
                title: "Keys and pen",
                icon: "keyboard",
                parts: [
                    {
                        title: "Tablet mode",
                        rows: [
                            {
                                kind: "choice",
                                title: "Mode",
                                detail: "Auto follows the hinge",
                                options: [["auto", "Auto"], ["laptop", "Laptop"], ["tablet", "Tablet"]],
                                read: () => Daemon.modeForced ? Daemon.state.mode : "auto",
                                write: next => Daemon.send({
                                        cmd: "mode",
                                        mode: next
                                    })
                            }
                        ]
                    },
                    {
                        title: "On-screen keyboard",
                        rows: [
                            {
                                kind: "switch",
                                key: "keyboard.auto",
                                title: "Open for text",
                                detail: "In tablet mode"
                            },
                            {
                                kind: "switch",
                                key: "keyboard.split",
                                title: "Split",
                                detail: "Halves at the sides, for thumbs"
                            },
                            {
                                kind: "slider",
                                key: "keyboard.scale",
                                title: "Size",
                                from: 0.6,
                                to: 1.6,
                                step: 0.05,
                                show: size => `${Math.round(size * 100)}%`
                            },
                            {
                                kind: "checks",
                                key: "keyboard.layouts",
                                title: "Layouts",
                                detail: "After the next login",
                                least: 1,
                                options: [["us", "English"], ["ru", "Russian"]]
                            }
                        ]
                    },
                    {
                        title: "Pen",
                        rows: [
                            {
                                kind: "text",
                                key: "pen.notes",
                                title: "Notes",
                                detail: "A command for handwriting"
                            }
                        ]
                    }
                ]
            },
            power: {
                title: "Power",
                icon: "bolt",
                parts: [
                    {
                        title: "Now",
                        rows: [
                            {
                                kind: "choice",
                                title: "Profile",
                                shown: () => Tools.powerProfiles,
                                options: [["saver", "Saver"], ["normal", "Normal"], ...(PowerProfiles.hasPerformanceProfile ? [["turbo", "Turbo"]] : [])],
                                read: () => PowerProfiles.profile === PowerProfile.PowerSaver ? "saver" : PowerProfiles.profile === PowerProfile.Performance ? "turbo" : "normal",
                                write: next => PowerProfiles.profile = next === "saver" ? PowerProfile.PowerSaver : next === "turbo" ? PowerProfile.Performance : PowerProfile.Balanced
                            },
                            {
                                kind: "switch",
                                title: "Stay awake",
                                detail: "Nothing below happens. Until the shell restarts",
                                read: () => Session.awake,
                                write: next => Session.awake = next
                            }
                        ]
                    },
                    {
                        title: "When nobody is here",
                        rows: [wait("idle.lock", "Lock"), wait("idle.screen_off", "Turn the screen off"), wait("idle.sleep", "Sleep"), wait("idle.sleep_on_battery", "Sleep on battery")]
                    }
                ]
            },
            lock: {
                title: "Lock screen",
                icon: "lock",
                parts: [
                    {
                        title: "Lock",
                        rows: [
                            {
                                kind: "switch",
                                key: "lock.before_sleep",
                                title: "Before sleep",
                                detail: "So that it wakes up locked"
                            },
                            {
                                kind: "switch",
                                key: "lock.fingerprint",
                                title: "Fingerprint",
                                detail: "Besides the password. Needs fprintd"
                            },
                            {
                                kind: "button",
                                title: "Lock now",
                                icon: "lock",
                                run: () => Session.lock()
                            }
                        ]
                    }
                ]
            },
            health: {
                title: "Health",
                icon: "health",
                badge: () => Health.lacking.length,
                parts: [
                    {
                        title: "Now",
                        rows: [
                            {
                                kind: "part",
                                source: "Health",
                                title: "What is missing",
                                words: "dependencies packages install health",
                                tall: 78
                            }
                        ]
                    },
                    {
                        title: "Shell",
                        rows: ["daemon", "notifications", "polkit", "input"].map(need)
                    },
                    {
                        title: "Devices",
                        rows: ["network", "bluetooth", "sound", "brightness", "battery", "power", "rotation", "finger", "names"].map(need)
                    },
                    {
                        title: "Tools",
                        rows: ["clipboard", "screenshots", "drawing", "recorder", "night", "terminal", "open", "types", "variables", "git", "notes"].map(need)
                    },
                    {
                        title: "Colours",
                        rows: ["gtk", "qt", "firefox", "kitty", "neovim", "btop", "cava", "hyprfm", "kamina"].map(need)
                    }
                ]
            },
            about: {
                title: "About",
                icon: "computer",
                parts: [
                    {
                        title: "Computer",
                        rows: [
                            {
                                kind: "part",
                                source: "Host",
                                title: "Computer",
                                words: "kernel uptime linux",
                                tall: 96
                            }
                        ]
                    },
                    {
                        title: "Shell",
                        rows: [
                            {
                                kind: "button",
                                title: "Restart",
                                detail: "The shell and chili-d start anew, after an update or when something hangs",
                                words: "restart reload daemon",
                                icon: "restart_alt",
                                run: () => Session.restart()
                            }
                        ]
                    },
                    {
                        title: "Settings",
                        rows: [
                            {
                                kind: "button",
                                title: "File",
                                detail: () => Prefs.shortPath,
                                icon: "folder_open",
                                run: () => {
                                    Panels.close();
                                    Apps.start(["xdg-open", Prefs.path], "");
                                }
                            },
                            {
                                kind: "button",
                                title: "Arrange the dashboard anew",
                                detail: "Its blocks go back to where they were at first",
                                icon: "restart_alt",
                                run: () => Panels.tidy()
                            }
                        ]
                    }
                ]
            }
        })

    function effect(name: string, title: string, detail: string): var {
        return {
            kind: "switch",
            title: title,
            detail: detail,
            live: () => Look.effects,
            read: () => Look.chosen[name],
            write: () => Look.toggle(name)
        };
    }

    function need(name: string): var {
        const about = Health.needs[name];
        return {
            kind: "need",
            need: name,
            title: about.title,
            detail: () => Health.tell(name),
            words: ["dependency install missing", about.detail, ...(about.packages ?? []), ...(about.aur ?? [])].join(" "),
            shown: () => Health.here(name)
        };
    }

    function wait(key: string, title: string): var {
        return {
            kind: "slider",
            key: key,
            title: title,
            stops: [0, 60, 120, 180, 300, 600, 900, 1200, 1800, 2700, 3600, 7200],
            show: span
        };
    }

    function span(seconds: real): string {
        if (seconds === 0)
            return "Never";
        if (seconds < 60)
            return `${seconds} s`;
        const minutes = Math.round(seconds / 60);
        return minutes < 60 ? `${minutes} min` : `${Math.round(minutes / 6) / 10} h`;
    }

    function shown(page: string): bool {
        const from = pages[page];
        return from !== undefined && (from.shown?.() ?? true);
    }

    function rows(part: var): var {
        return part.rows.filter(row => row.shown?.() ?? true);
    }

    // Parts that have something to show.
    function parts(page: string): var {
        return (pages[page]?.parts ?? []).filter(part => (part.shown?.() ?? true) && rows(part).length > 0);
    }

    // Rows with all the words, by their parts.
    function find(query: string): var {
        const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
        if (words.length === 0)
            return [];
        const found = [];
        const fits = (...texts) => {
            const all = texts.filter(text => typeof text === "string").join(" ").toLowerCase();
            return words.every(word => all.includes(word));
        };
        for (const name of order) {
            const page = pages[name];
            if (page.source) {
                if (fits(page.title, page.words))
                    found.push({
                        page: name,
                        title: page.title,
                        rows: [
                            {
                                kind: "button",
                                title: page.title,
                                icon: "chevron_right",
                                run: () => Panels.page = name
                            }
                        ]
                    });
                continue;
            }
            for (const part of parts(name)) {
                const some = rows(part).filter(row => fits(page.title, part.title, row.title, row.detail, row.words, ...(row.options ?? []).map(option => option[1])));
                if (some.length > 0)
                    found.push({
                        page: name,
                        title: `${page.title} / ${part.title}`,
                        rows: some
                    });
            }
        }
        return found;
    }
}
