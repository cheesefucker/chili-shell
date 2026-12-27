//! What the shell works with: what of it is here, what is missing and how to get it. The probe is
//! a script of the shell, it prints a line for everything: name, state and a note.

use std::{collections::HashMap, process::Command, time::Instant};

use super::pages::{Section, need, summary};
use crate::shell::{Message, Shell};

const PROBE: &str = include_str!("health.sh");

pub struct About {
    pub title: &'static str,
    pub detail: &'static str,
    pub words: &'static str,
    /// What to do when it is installed but does not work.
    pub off: &'static str,
    pub packages: &'static [&'static str],
    pub aur: &'static [&'static str],
    /// The name of the button and the command behind it; `{user}` is the user.
    pub action: &'static str,
    pub command: &'static [&'static str],
    /// To copy into a terminal.
    pub text: &'static str,
}

const NONE: About = About {
    title: "",
    detail: "",
    words: "",
    off: "",
    packages: &[],
    aur: &[],
    action: "",
    command: &[],
    text: "",
};

pub fn about(name: &str) -> About {
    match name {
        "notifications" => About { title: "Notifications", detail: "The shell shows them", off: "Another program shows them. Turn it off and log in again", ..NONE },
        "polkit" => About { title: "Passwords", detail: "The shell asks for them when a program needs more rights", off: "Another polkit agent asks for them. Turn it off and log in again", ..NONE },
        "input" => About {
            title: "Tablet switch, pen and locks",
            detail: "Read from the devices. Needs the group input, and all your programs can read the keys then",
            action: "Allow",
            command: &["pkexec", "usermod", "-aG", "input", "{user}"],
            text: "sudo usermod -aG input {user}",
            ..NONE
        },
        "network" => About {
            title: "Wi-Fi and network",
            detail: "NetworkManager",
            packages: &["networkmanager"],
            // Two such services would fight, so nobody turns it on by accident.
            off: "It does not run. Turn off the other network service first, if there is one",
            text: "sudo systemctl enable --now NetworkManager",
            ..NONE
        },
        "bluetooth" => About {
            title: "Bluetooth",
            detail: "Devices in the modes and in the settings",
            packages: &["bluez"],
            off: "It does not run",
            action: "Turn on",
            command: &["pkexec", "systemctl", "enable", "--now", "bluetooth.service"],
            text: "sudo systemctl enable --now bluetooth",
            ..NONE
        },
        "sound" => About { title: "Sound", detail: "Volume, devices and the mixer", packages: &["pipewire", "pipewire-pulse", "wireplumber"], ..NONE },
        "battery" => About { title: "Battery", detail: "Its charge and how long it lasts", packages: &["upower"], ..NONE },
        "power" => About { title: "Power profiles", detail: "Saver, normal and turbo", packages: &["power-profiles-daemon"], ..NONE },
        "rotation" => About { title: "Rotation", detail: "The screen turns by itself in tablet mode", packages: &["iio-sensor-proxy"], ..NONE },
        "finger" => About {
            title: "Fingerprint",
            detail: "Unlocks the screen. Add a finger with fprintd-enroll, then switch it on under Lock screen",
            packages: &["fprintd"],
            ..NONE
        },
        "brightness" => About {
            title: "Brightness of monitors",
            detail: "Set through DDC/CI, if the monitor allows it in its menu",
            packages: &["ddcutil"],
            off: "The module i2c-dev is not loaded. It loads by itself after a restart",
            action: "Load",
            command: &["pkexec", "modprobe", "i2c-dev"],
            text: "sudo modprobe i2c-dev",
            ..NONE
        },
        "names" => About { title: "Names of devices", detail: "What the graphics card is called", packages: &["hwdata"], ..NONE },
        "clipboard" => About { title: "Clipboard history", detail: "In the launcher", packages: &["wl-clipboard", "cliphist"], ..NONE },
        "screenshots" => About { title: "Screenshots", detail: "Of the screen or a part of it", packages: &["grim", "slurp"], ..NONE },
        "drawing" => About { title: "Drawing on screenshots", detail: "Without it they are only saved and copied", packages: &["satty"], ..NONE },
        "recorder" => About { title: "Screen recording", detail: "A tile in the modes, and this screen on another computer", packages: &["gpu-screen-recorder"], ..NONE },
        "viewer" => About { title: "Screens of other computers", detail: "Seen here in a window", packages: &["ffmpeg"], ..NONE },
        "night" => About { title: "Night light", detail: "Warm colours for the evening", packages: &["hyprsunset"], ..NONE },
        "terminal" => About { title: "Programs in a terminal", detail: "The launcher opens them", packages: &["xdg-terminal-exec"], ..NONE },
        "open" => About { title: "Files and folders", detail: "The launcher opens them", packages: &["xdg-utils"], ..NONE },
        "types" => About { title: "Types of files", detail: "What each program opens, kept in order after an installation", packages: &["desktop-file-utils"], ..NONE },
        "variables" => About {
            title: "Programs for the terminal",
            detail: "git and others open the chosen editor and browser",
            off: "Your shell does not read the choice. Add this to ~/.zshrc or ~/.bashrc",
            text: "set -a; . ~/.config/environment.d/90-defaultctl.conf; set +a",
            ..NONE
        },
        "git" => About { title: "Projects", detail: "The launcher finds them", packages: &["git"], ..NONE },
        "notes" => About { title: "Handwritten notes", detail: "For the pen", packages: &["rnote"], ..NONE },
        "gtk" => About { title: "GTK", detail: "The theme that takes the colours", packages: &["adw-gtk-theme"], ..NONE },
        "qt" => About {
            title: "Qt",
            detail: "The theme that takes the colours",
            aur: &["qtengine"],
            off: "Programs do not know about it. Add this to hyprland.lua and log in again",
            text: "hl.env(\"QT_QPA_PLATFORMTHEME\", \"qtengine\")",
            ..NONE
        },
        "firefox" => About {
            title: "Firefox",
            detail: "Two files in its folder let it read the colours. Start it again after that",
            off: "Put chili.cfg and chili-prefs.js in its folder, README tells where",
            action: "Set up",
            command: &[
                "pkexec",
                "sh",
                "-c",
                "install -Dm644 /usr/share/doc/chili-shell/firefox/chili.cfg /usr/lib/firefox/chili.cfg && install -Dm644 /usr/share/doc/chili-shell/firefox/chili-prefs.js /usr/lib/firefox/defaults/pref/chili-prefs.js",
            ],
            text: "sudo install -Dm644 /usr/share/doc/chili-shell/firefox/chili.cfg -t /usr/lib/firefox && sudo install -Dm644 /usr/share/doc/chili-shell/firefox/chili-prefs.js -t /usr/lib/firefox/defaults/pref",
            ..NONE
        },
        "kitty" => About { title: "kitty", detail: "Includes the colours", off: "Add this to kitty.conf", text: "include ${HOME}/.local/state/chili-shell/theme/kitty.conf", ..NONE },
        "neovim" => About { title: "Neovim", detail: "Reads the colours", off: "Its settings have to read this file, again at SIGUSR1", text: "~/.local/state/chili-shell/theme/nvim.lua", ..NONE },
        "btop" => About { title: "btop", detail: "Has the theme of the shell", off: "Put this in btop.conf while btop is closed", text: "color_theme = \"chili\"", ..NONE },
        "cava" => About { title: "cava", detail: "Has the theme of the shell", off: "Put this in its config, under [color]", text: "theme = 'chili'", ..NONE },
        "hyprfm" => About { title: "HyprFM", detail: "Has the theme of the shell", off: "Put this in its config.toml", text: "theme = 'chili'", ..NONE },
        "kamina" => About { title: "Kamina", detail: "Has the theme of the shell", off: "Put this in its config.toml", text: "theme = \"chili\"", ..NONE },
        _ => NONE,
    }
}

pub fn sections() -> Vec<Section> {
    let group = |title: &'static str, names: &[&'static str]| Section {
        title,
        rows: names.iter().map(|n| need(n)).collect(),
        shown: None,
    };
    let mut now = group("Now", &[]);
    now.rows.push(summary());
    vec![
        now,
        group("Shell", &["notifications", "polkit", "input"]),
        group("Devices", &["network", "bluetooth", "sound", "brightness", "battery", "power", "rotation", "finger", "names"]),
        group("Tools", &["clipboard", "screenshots", "drawing", "recorder", "viewer", "night", "terminal", "open", "types", "variables", "git", "notes"]),
        group("Colours", &["gtk", "qt", "firefox", "kitty", "neovim", "btop", "cava", "hyprfm", "kamina"]),
    ]
}

/// What can be done about one: the name of the button, the command, the text to copy.
#[derive(Default)]
pub struct Remedy {
    pub action: String,
    pub command: Vec<String>,
    /// Built in a terminal, where the user sees it.
    pub terminal: String,
    pub text: String,
}

#[derive(Default)]
pub struct Health {
    /// By name: the state and a note.
    states: HashMap<String, (String, String)>,
    looking: bool,
    looked: Option<Instant>,
    /// What is being installed or turned on.
    pub busy: Vec<&'static str>,
    pub progress: String,
    pub trouble: String,
    failed: Vec<&'static str>,
}

const ALL: &[&str] = &[
    "notifications", "polkit", "input", "network", "bluetooth", "sound", "brightness", "battery", "power", "rotation", "finger",
    "names", "clipboard", "screenshots", "drawing", "recorder", "viewer", "night", "terminal", "open", "types", "variables", "git", "notes",
    "gtk", "qt", "firefox", "kitty", "neovim", "btop", "cava", "hyprfm", "kamina",
];

impl Health {
    pub fn ready(&self) -> bool {
        !self.states.is_empty()
    }

    pub fn working(&self) -> bool {
        !self.busy.is_empty()
    }

    pub fn state(&self, shell: &Shell, name: &str) -> String {
        if name == "polkit" {
            return if shell.asks_passwords { "ok" } else { "off" }.into();
        }
        self.states.get(name).map(|(s, _)| s.clone()).unwrap_or_default()
    }

    pub fn here(&self, name: &str) -> bool {
        name == "polkit" || self.states.contains_key(name)
    }

    fn pacman(&self) -> bool {
        self.states.get("pacman").is_some_and(|(s, _)| s == "ok")
    }

    fn helper(&self) -> String {
        self.states.get("aur").filter(|(s, _)| s == "ok").map(|(_, n)| n.clone()).unwrap_or_default()
    }

    /// Not here, and it matters.
    pub fn lacking_names(&self, shell: &Shell) -> Vec<&'static str> {
        ALL.iter()
            .copied()
            .filter(|n| self.here(n))
            .filter(|n| {
                let state = self.state(shell, n);
                state != "ok" && state != "login" && !(*n == "finger" && !shell.config.lock.fingerprint)
            })
            .collect()
    }

    pub fn lacking(&self) -> usize {
        // Without the shell at hand polkit is left out; the page counts it again.
        ALL.iter()
            .filter(|n| **n != "polkit" && **n != "finger")
            .filter(|n| self.states.get(**n).is_some_and(|(s, _)| s != "ok" && s != "login"))
            .count()
    }

    /// The packages of all that are missing.
    pub fn packages(&self, shell: &Shell) -> Vec<&'static str> {
        self.lacking_names(shell)
            .into_iter()
            .filter(|n| self.state(shell, n) == "missing")
            .flat_map(|n| about(n).packages.iter().copied())
            .collect()
    }

    pub fn can_install_all(&self, shell: &Shell) -> bool {
        self.pacman() && !self.packages(shell).is_empty()
    }

    pub fn remedy(&self, shell: &Shell, name: &str) -> Remedy {
        let need = about(name);
        let now = self.state(shell, name);
        let user = std::env::var("USER").unwrap_or_default();
        let fill = |s: &str| s.replace("{user}", &user);
        if now == "missing" && !need.packages.is_empty() {
            if !self.pacman() {
                return Remedy::default();
            }
            return Remedy {
                action: "Install".into(),
                command: install(need.packages),
                terminal: String::new(),
                text: format!("sudo pacman -S --needed {}", need.packages.join(" ")),
            };
        }
        if now == "missing" && !need.aur.is_empty() {
            let helper = self.helper();
            if helper.is_empty() {
                return Remedy::default();
            }
            let line = format!("{helper} -S --needed {}", need.aur.join(" "));
            return Remedy { action: "Install".into(), command: Vec::new(), terminal: line.clone(), text: line };
        }
        if now == "missing" || now == "off" && name != "firefox" {
            return Remedy {
                action: need.action.into(),
                command: need.command.iter().map(|s| fill(s)).collect(),
                terminal: String::new(),
                text: fill(need.text),
            };
        }
        Remedy::default()
    }

    pub fn tell(&self, shell: &Shell, name: &str) -> String {
        let need = about(name);
        let now = self.state(shell, name);
        let mut lines = vec![need.detail.to_owned()];
        let busy = self.busy.contains(&name);
        if busy {
            lines.push(self.progress.clone());
        } else if !self.trouble.is_empty() && self.failed.contains(&name) {
            lines.push(self.trouble.clone());
        } else if now == "login" {
            lines.push("Works after the next login".into());
        } else if now == "off" {
            if name == "notifications" {
                let who = self.states.get(name).map(|(_, n)| n.clone()).filter(|n| !n.is_empty());
                lines.push(format!("{} shows them. Turn it off and log in again", who.as_deref().unwrap_or("Another program")));
            } else {
                lines.push(need.off.into());
            }
        } else if now == "missing" && !need.packages.is_empty() && !self.pacman() {
            lines.push(format!("Install {} with the package manager", need.packages.join(" and ")));
        } else if now == "missing" && !need.aur.is_empty() && self.helper().is_empty() {
            lines.push(format!("Install {}, in Arch Linux from the AUR", need.aur.join(" and ")));
        }
        let text = self.remedy(shell, name).text;
        if !text.is_empty() && !busy {
            lines.push(text);
        }
        lines.retain(|l| !l.is_empty());
        lines.join("\n")
    }

    /// Looks again, at most every four seconds while somebody looks at it.
    pub fn look(&mut self, shell: &Shell) {
        if self.looking || self.working() || self.looked.is_some_and(|at| at.elapsed().as_secs() < 4) {
            return;
        }
        self.looking = true;
        self.looked = Some(Instant::now());
        let post = shell.post();
        let notes = shell.config.pen.notes.clone();
        let programs: Vec<String> = shell
            .config
            .theme
            .programs
            .iter()
            .filter_map(|p| serde_json::to_value(p).ok().and_then(|v| v.as_str().map(str::to_owned)))
            .collect();
        let pid = std::process::id().to_string();
        std::thread::spawn(move || {
            let output = Command::new("sh")
                .args(["-c", PROBE, "sh", &pid, &notes, &programs.join(" ")])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            post(Message::Health(output));
        });
    }

    pub fn read(&mut self, output: &str) {
        self.looking = false;
        self.states = output
            .lines()
            .filter_map(|line| {
                let mut parts = line.splitn(3, ' ');
                let name = parts.next()?.to_owned();
                let state = parts.next()?.to_owned();
                Some((name, (state, parts.next().unwrap_or_default().to_owned())))
            })
            .collect();
    }

    pub fn mend(&mut self, shell: &Shell, name: &'static str) {
        let way = self.remedy(shell, name);
        if !way.terminal.is_empty() {
            let line = format!("{}; echo; echo \"Press Enter\"; read -r _", way.terminal);
            crate::system::apps::start(&["xdg-terminal-exec".into(), "sh".into(), "-c".into(), line], None);
        } else if !way.command.is_empty() {
            self.start(shell, vec![name], way.command);
        }
    }

    /// Whether a part of the start of the computer is on, or is being turned on.
    pub fn starts(&self, name: &str) -> bool {
        let on = self.states.get(name).is_some_and(|(s, _)| s == "ok");
        on != self.busy.contains(&name)
    }

    pub fn can_start(&self, name: &str) -> bool {
        !self.working()
            && self.states.get(name).is_some_and(|(state, _)| match state.as_str() {
                "ok" | "off" => true,
                "missing" => self.pacman(),
                _ => false,
            })
    }

    /// What there is to say about it, besides what it is.
    pub fn start_note(&self, name: &str) -> String {
        if self.busy.contains(&name) {
            return "Give the password, then wait: it can take a minute".into();
        }
        if !self.trouble.is_empty() && self.failed.contains(&name) {
            return self.trouble.clone();
        }
        match self.states.get(name) {
            Some((state, note)) if state == "missing" && self.pacman() => format!("Also installs {}", note.replace(' ', ", ")),
            Some((state, note)) if state == "missing" => format!("Install {} with the package manager", note.replace(' ', ", ")),
            Some((state, note)) if state == "never" => format!("Not on this computer: {note}"),
            _ => String::new(),
        }
    }

    /// Turns a part of the start of the computer on or off, with its script.
    pub fn set_start(&mut self, shell: &Shell, name: &'static str, on: bool) {
        if !self.can_start(name) || on == self.starts(name) {
            return;
        }
        let script = if name == "start-login" { "chili-greeter-setup" } else { "chili-boot-setup" };
        let Some((state, note)) = self.states.get(name) else { return };
        self.start(shell, vec![name], start_command(script, on, if state == "missing" { note } else { "" }));
    }

    /// Trouble with something of the page Health, and not with the start of the computer.
    pub fn trouble_here(&self) -> &str {
        if self.failed.iter().any(|n| ALL.contains(n)) { &self.trouble } else { "" }
    }

    pub fn mend_all(&mut self, shell: &Shell) {
        let packages = self.packages(shell);
        if packages.is_empty() {
            return;
        }
        let names: Vec<&'static str> = self
            .lacking_names(shell)
            .into_iter()
            .filter(|n| self.state(shell, n) == "missing" && !about(n).packages.is_empty())
            .collect();
        self.start(shell, names, install(&packages));
    }

    fn start(&mut self, shell: &Shell, names: Vec<&'static str>, command: Vec<String>) {
        if self.working() {
            return;
        }
        self.busy = names;
        self.trouble.clear();
        self.progress = "Waiting for the password".into();
        let post = shell.post();
        std::thread::spawn(move || {
            let output = Command::new(&command[0]).args(&command[1..]).env("LC_ALL", "C").output();
            let (code, text) = match output {
                Ok(o) => (
                    o.status.code().unwrap_or(1),
                    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
                ),
                Err(error) => (127, error.to_string()),
            };
            let lines: Vec<String> = text.lines().rev().take(40).map(str::to_owned).collect::<Vec<_>>().into_iter().rev().collect();
            post(Message::Mended(code, lines));
        });
    }

    pub fn finish(&mut self, shell: &Shell, code: i32, lines: &[String]) {
        let names = std::mem::take(&mut self.busy);
        self.progress.clear();
        if code != 0 {
            self.trouble = explain(code, lines);
            self.failed = names;
        } else {
            // The probe comes a little later, and the switch would jump back until then.
            for name in names.iter().filter(|n| n.starts_with("start-")) {
                if let Some((state, note)) = self.states.get_mut(*name) {
                    *state = if state == "ok" { "off" } else { "ok" }.into();
                    note.clear();
                }
            }
            // It starts what it could not start before.
            shell.ask(chili_ipc::Request::Reload);
        }
        self.looked = None;
        self.look(shell);
    }
}

/// One password for the packages and the script.
fn start_command(script: &str, on: bool, packages: &str) -> Vec<String> {
    let way = if on { "on" } else { "off" };
    let mut command: Vec<String> = vec!["pkexec".into()];
    if packages.is_empty() {
        command.extend([format!("/usr/bin/{script}"), way.into()]);
    } else {
        let line = format!("pacman -S --needed --noconfirm --noprogressbar -- \"$@\" && /usr/bin/{script} {way}");
        command.extend(["sh".into(), "-c".into(), line, "sh".into()]);
        command.extend(packages.split_whitespace().map(str::to_owned));
    }
    command
}

fn install(packages: &[&str]) -> Vec<String> {
    ["pkexec", "pacman", "-S", "--needed", "--noconfirm", "--noprogressbar", "--"]
        .iter()
        .chain(packages)
        .map(|s| (*s).to_owned())
        .collect()
}

fn explain(code: i32, lines: &[String]) -> String {
    // The window for the password was closed.
    if code == 126 {
        return String::new();
    }
    if lines.iter().any(|l| l.contains("failed retrieving file") || l.contains("failed to retrieve")) {
        return "The list of packages is old. Update the system with sudo pacman -Syu and try again".into();
    }
    let errors: Vec<&String> = lines.iter().filter(|l| l.starts_with("error:") || l.starts_with("warning:")).collect();
    if !errors.is_empty() {
        return errors.iter().rev().take(3).rev().map(|s| s.as_str()).collect::<Vec<_>>().join("\n");
    }
    let last: Vec<&str> = lines.iter().rev().take(3).rev().map(|s| s.as_str()).collect();
    if last.is_empty() { format!("It ended with the code {code}") } else { last.join("\n") }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_start_asks_for_one_password() {
        assert_eq!(super::start_command("chili-boot-setup", false, ""), ["pkexec", "/usr/bin/chili-boot-setup", "off"]);
        let command = super::start_command("chili-greeter-setup", true, "greetd greetd-agreety");
        assert_eq!(command[..3], ["pkexec", "sh", "-c"]);
        assert!(command[3].ends_with("&& /usr/bin/chili-greeter-setup on"));
        assert_eq!(command[4..], ["sh", "greetd", "greetd-agreety"]);
    }

    #[test]
    fn every_need_has_a_title() {
        for name in super::ALL {
            assert!(!super::about(name).title.is_empty(), "{name}");
        }
    }
}
