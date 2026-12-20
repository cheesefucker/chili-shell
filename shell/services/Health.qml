pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// What the shell works with: what of it is here, what is missing and how to get it.
Singleton {
    id: root

    // Somebody looks at it, and something may be installed in a terminal meanwhile.
    property int watchers: 0
    // By name, as health.sh tells them. Those that are of no use here are not in it.
    property var states: ({})
    property var notes: ({})
    // The names of them. Rows are made anew only when these change.
    property var present: []
    readonly property bool ready: present.length > 0

    // Names of what is being installed or turned on.
    property var busy: []
    readonly property bool working: busy.length > 0
    // The last line of the program that does it.
    property string progress
    property string trouble
    // What it was about.
    property var failed: []

    readonly property string user: Quickshell.env("USER") ?? ""
    readonly property string log: `${Quickshell.env("XDG_RUNTIME_DIR")}/chili-shell-install.log`
    readonly property string firefox: "/usr/share/doc/chili-shell/firefox"

    readonly property var needs: ({
            daemon: {
                title: "chili-d",
                detail: "Keeps the settings and the state",
                off: "It does not run. Start chili-shell, it starts both"
            },
            notifications: {
                title: "Notifications",
                detail: "The shell shows them",
                off: () => `${notes.notifications || "Another program"} shows them. Turn it off and log in again`
            },
            polkit: {
                title: "Passwords",
                detail: "The shell asks for them when a program needs more rights",
                off: "Another polkit agent asks for them. Turn it off and log in again"
            },
            input: {
                title: "Tablet switch, pen and locks",
                detail: "Read from the devices. Needs the group input, and all your programs can read the keys then",
                action: "Allow",
                command: ["pkexec", "usermod", "-aG", "input", user],
                text: `sudo usermod -aG input ${user}`
            },
            network: {
                title: "Wi-Fi and network",
                detail: "NetworkManager",
                packages: ["networkmanager"],
                // Two such services would fight, so nobody turns it on by accident.
                off: "It does not run. Turn off the other network service first, if there is one",
                text: "sudo systemctl enable --now NetworkManager"
            },
            bluetooth: {
                title: "Bluetooth",
                detail: "Devices in the modes and in the settings",
                packages: ["bluez"],
                off: "It does not run",
                action: "Turn on",
                command: ["pkexec", "systemctl", "enable", "--now", "bluetooth.service"],
                text: "sudo systemctl enable --now bluetooth"
            },
            sound: {
                title: "Sound",
                detail: "Volume, devices and the mixer",
                packages: ["pipewire", "pipewire-pulse", "wireplumber"]
            },
            battery: {
                title: "Battery",
                detail: "Its charge and how long it lasts",
                packages: ["upower"]
            },
            power: {
                title: "Power profiles",
                detail: "Saver, normal and turbo",
                packages: ["power-profiles-daemon"]
            },
            rotation: {
                title: "Rotation",
                detail: "The screen turns by itself in tablet mode",
                packages: ["iio-sensor-proxy"]
            },
            finger: {
                title: "Fingerprint",
                detail: "Unlocks the screen. Add a finger with fprintd-enroll, then switch it on under Lock screen",
                packages: ["fprintd"],
                extra: () => !Daemon.lock.fingerprint
            },
            brightness: {
                title: "Brightness of monitors",
                detail: "Set through DDC/CI, if the monitor allows it in its menu",
                packages: ["ddcutil"],
                off: "The module i2c-dev is not loaded. It loads by itself after a restart",
                action: "Load",
                command: ["pkexec", "modprobe", "i2c-dev"],
                text: "sudo modprobe i2c-dev"
            },
            names: {
                title: "Names of devices",
                detail: "What the graphics card is called",
                packages: ["hwdata"]
            },
            clipboard: {
                title: "Clipboard history",
                detail: "In the launcher",
                packages: ["wl-clipboard", "cliphist"]
            },
            screenshots: {
                title: "Screenshots",
                detail: "Of the screen or a part of it",
                packages: ["grim", "slurp"]
            },
            drawing: {
                title: "Drawing on screenshots",
                detail: "Without it they are only saved and copied",
                packages: ["satty"]
            },
            recorder: {
                title: "Screen recording",
                detail: "A tile in the modes",
                packages: ["gpu-screen-recorder"]
            },
            night: {
                title: "Night light",
                detail: "Warm colours for the evening",
                packages: ["hyprsunset"]
            },
            terminal: {
                title: "Programs in a terminal",
                detail: "The launcher opens them",
                packages: ["xdg-terminal-exec"]
            },
            open: {
                title: "Files and folders",
                detail: "The launcher opens them",
                packages: ["xdg-utils"]
            },
            types: {
                title: "Types of files",
                detail: "What each program opens, kept in order after an installation",
                packages: ["desktop-file-utils"]
            },
            variables: {
                title: "Programs for the terminal",
                detail: "git and others open the chosen editor and browser",
                off: "Your shell does not read the choice. Add this to ~/.zshrc or ~/.bashrc",
                text: "set -a; . ~/.config/environment.d/90-defaultctl.conf; set +a"
            },
            git: {
                title: "Projects",
                detail: "The launcher finds them",
                packages: ["git"]
            },
            notes: {
                title: "Handwritten notes",
                detail: "For the pen",
                packages: ["xournalpp"]
            },
            gtk: {
                title: "GTK",
                detail: "The theme that takes the colours",
                packages: ["adw-gtk-theme"]
            },
            qt: {
                title: "Qt",
                detail: "The theme that takes the colours",
                aur: ["qtengine"],
                off: "Programs do not know about it. Add this to hyprland.lua and log in again",
                text: "hl.env(\"QT_QPA_PLATFORMTHEME\", \"qtengine\")"
            },
            firefox: {
                title: "Firefox",
                detail: "Two files in its folder let it read the colours. Start it again after that",
                off: "Put chili.cfg and chili-prefs.js in its folder, README tells where",
                action: "Set up",
                command: ["pkexec", "sh", "-c", `install -Dm644 ${firefox}/chili.cfg /usr/lib/firefox/chili.cfg && install -Dm644 ${firefox}/chili-prefs.js /usr/lib/firefox/defaults/pref/chili-prefs.js`],
                text: `sudo install -Dm644 ${firefox}/chili.cfg -t /usr/lib/firefox && sudo install -Dm644 ${firefox}/chili-prefs.js -t /usr/lib/firefox/defaults/pref`
            },
            kitty: {
                title: "kitty",
                detail: "Includes the colours",
                off: "Add this to kitty.conf",
                text: "include ${HOME}/.local/state/chili-shell/theme/kitty.conf"
            },
            neovim: {
                title: "Neovim",
                detail: "Reads the colours",
                off: "Its settings have to read this file, again at SIGUSR1",
                text: "~/.local/state/chili-shell/theme/nvim.lua"
            },
            btop: {
                title: "btop",
                detail: "Has the theme of the shell",
                off: "Put this in btop.conf while btop is closed",
                text: "color_theme = \"chili\""
            },
            cava: {
                title: "cava",
                detail: "Has the theme of the shell",
                off: "Put this in its config, under [color]",
                text: "theme = 'chili'"
            },
            hyprfm: {
                title: "HyprFM",
                detail: "Has the theme of the shell",
                off: "Put this in its config.toml",
                text: "theme = 'chili'"
            },
            kamina: {
                title: "Kamina",
                detail: "Has the theme of the shell",
                off: "Put this in its config.toml",
                text: "theme = \"chili\""
            }
        })

    // Not here, and it matters.
    readonly property var lacking: present.filter(name => state(name) !== "ok" && state(name) !== "login" && !needs[name].extra?.())
    readonly property var packages: lacking.filter(name => state(name) === "missing").reduce((all, name) => [...all, ...(needs[name].packages ?? [])], [])
    readonly property bool pacman: states.pacman === "ok"
    readonly property string helper: states.aur === "ok" ? notes.aur : ""

    function state(name: string): string {
        if (name === "daemon")
            return Daemon.connected ? "ok" : "off";
        if (name === "polkit")
            return Session.asksPasswords ? "ok" : "off";
        return states[name] ?? "";
    }

    function here(name: string): bool {
        return present.includes(name);
    }

    // What can be done about it: the name of the button, the command behind it, and the text to copy.
    function remedy(name: string): var {
        const need = needs[name];
        const now = state(name);
        if (now === "missing" && need.packages)
            return pacman ? {
                action: "Install",
                command: install(need.packages),
                text: `sudo pacman -S --needed ${need.packages.join(" ")}`
            } : {};
        if (now === "missing" && need.aur)
            return helper ? {
                action: "Install",
                terminal: `${helper} -S --needed ${need.aur.join(" ")}`,
                text: `${helper} -S --needed ${need.aur.join(" ")}`
            } : {};
        // With files of the package only.
        if (now === "missing" || now === "off" && !(name === "firefox"))
            return {
                action: need.action,
                command: need.command,
                text: need.text
            };
        return {};
    }

    function tell(name: string): string {
        const need = needs[name];
        const now = state(name);
        const lines = [need.detail];
        if (busy.includes(name))
            lines.push(progress);
        else if (trouble !== "" && failed.includes(name))
            lines.push(trouble);
        else if (now === "login")
            lines.push("Works after the next login");
        else if (now === "off")
            lines.push(typeof need.off === "function" ? need.off() : need.off);
        else if (now === "missing" && need.packages && !pacman)
            lines.push(`Install ${need.packages.join(" and ")} with the package manager`);
        else if (now === "missing" && need.aur && !helper)
            lines.push(`Install ${need.aur.join(" and ")}, in Arch Linux from the AUR`);
        const text = remedy(name).text;
        if (text && !busy.includes(name))
            lines.push(text);
        return lines.join("\n");
    }

    function install(packages: var): var {
        return ["pkexec", "pacman", "-S", "--needed", "--noconfirm", "--noprogressbar", "--", ...packages];
    }

    function mend(name: string): void {
        const way = remedy(name);
        if (way.terminal)
            // It is built there, and the user sees what is built.
            Apps.start(["xdg-terminal-exec", "sh", "-c", `${way.terminal}; echo; echo "Press Enter"; read -r _`], "");
        else if (way.command)
            start([name], way.command);
    }

    function mendAll(): void {
        if (packages.length > 0)
            start(lacking.filter(name => state(name) === "missing" && needs[name].packages), install(packages));
    }

    function start(names: var, command: var): void {
        if (working)
            return;
        busy = names;
        trouble = "";
        progress = "Waiting for the password";
        worker.command = ["sh", "-c", 'log=$1; shift; "$@" >"$log" 2>&1; code=$?; tail -n 40 "$log"; echo "$code"', "sh", log, ...command];
        worker.running = true;
    }

    function finish(output: string): void {
        const lines = output.trim().split("\n");
        const code = Number(lines.pop());
        const names = busy;
        busy = [];
        progress = "";
        if (code !== 0) {
            trouble = explain(code, lines);
            failed = names;
            if (trouble !== "" && watchers === 0)
                Toasts.show("errors", "health", {
                    icon: "error",
                    title: "Not installed",
                    detail: "See Health in the settings",
                    urgent: true
                });
        } else {
            if (watchers === 0)
                Toasts.show("errors", "health", {
                    icon: "check",
                    title: "Ready",
                    detail: names.map(name => needs[name].title).join(", ")
                });
            // It starts what it could not start before.
            Daemon.send({
                cmd: "reload"
            });
            Tools.look();
        }
        look();
    }

    function explain(code: int, lines: var): string {
        // The window for the password was closed.
        if (code === 126)
            return "";
        const errors = lines.filter(line => /^(error|warning):/.test(line));
        if (lines.some(line => /failed retrieving file|failed to retrieve/.test(line)))
            return "The list of packages is old. Update the system with sudo pacman -Syu and try again";
        if (errors.length > 0)
            return errors.slice(-3).join("\n");
        return lines.slice(-3).join("\n") || `It ended with the code ${code}`;
    }

    function look(): void {
        if (!probe.running)
            probe.running = true;
    }

    function read(output: string): void {
        const found = {};
        const told = {};
        for (const line of output.trim().split("\n")) {
            const [name, now, ...note] = line.split(" ");
            found[name] = now;
            told[name] = note.join(" ");
        }
        if (JSON.stringify(told) !== JSON.stringify(notes))
            notes = told;
        if (JSON.stringify(found) !== JSON.stringify(states))
            states = found;
        const names = Object.keys(needs).filter(name => name === "daemon" || name === "polkit" || found[name] !== undefined);
        if (names.join() !== present.join())
            present = names;
    }

    Component.onCompleted: look()

    Timer {
        interval: 4000
        running: root.watchers > 0 && !root.working
        repeat: true
        triggeredOnStart: true
        onTriggered: root.look()
    }

    Process {
        id: probe

        environment: ({
                PATH: Tools.path
            })
        command: ["sh", Quickshell.shellPath("services/health.sh"), String(Quickshell.processId), Daemon.pen.notes, (Daemon.config.theme.programs ?? []).join(" ")]
        stdout: StdioCollector {
            onStreamFinished: root.read(text)
        }
    }

    Process {
        id: worker

        // Its messages are read here.
        environment: ({
                LC_ALL: "C"
            })
        stdout: StdioCollector {
            onStreamFinished: root.finish(text)
        }
    }

    // The output goes to a file, so that a restart of the shell does not break an installation.
    FileView {
        id: output

        path: root.working ? root.log : ""
        printErrors: false
        onLoaded: {
            const last = text().trim().split("\n").pop();
            if (last && root.working)
                root.progress = last;
        }
    }

    Timer {
        interval: 400
        running: root.working
        repeat: true
        onTriggered: output.reload()
    }
}
