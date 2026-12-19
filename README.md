# chili-shell

A Hyprland shell that rearranges itself when a convertible laptop becomes a tablet. Material 3, colours from the wallpaper. Early work in progress: see [docs/PLAN.md](docs/PLAN.md).

## Run

Needs Hyprland, Quickshell 0.3+, Qt 6.7+, Rust, and the Material Symbols Rounded and Rubik fonts.

```sh
cargo build --release
target/release/chili-d &
qs -p shell
```

The daemon reads the tablet switch from `/dev/input`, so your user has to be in the `input` group. Automatic rotation needs `iio-sensor-proxy`. Clipboard history needs `wl-clipboard` and `cliphist`; `gpu-screen-recorder` and `hyprsunset` add their own quick settings. Without the daemon the shell stays in the laptop layout.

## Control

```sh
chili status                             # add --json for scripts
chili mode auto|laptop|tablet|toggle     # auto follows the tablet switch
chili bar show|hide|toggle               # a hidden bar appears at the left edge
chili keyboard show|hide|toggle          # opens by itself for text fields in tablet mode
chili rotate auto|lock|normal|left|inverted|right
chili toggle launcher|clipboard|emoji|control|power
chili brightness 60|+10|-10
chili lock                               # --wait at login, until the shell starts
chili wallpaper image.jpg
chili reload
```

In the launcher Enter opens, Ctrl+Enter opens the other way (the folder of a project, a command in a terminal), Tab switches the tabs and Delete removes a clipboard entry. Arithmetic is calculated as you type.

## Lock screen

`chili lock`, `loginctl lock-session`, sleep and the idle timer lock the screen. The password is checked through PAM with `shell/lock/pam/password`. The first time keep another TTY logged in.

If the shell dies while the screen is locked, Hyprland keeps it locked. Set `misc:allow_session_lock_restore` to let a restarted shell take the lock over.

Run only one shell at a time: notifications, polkit and the lock screen belong to whoever comes first.

## Configure

Copy [config.example.toml](config.example.toml) to `~/.config/chili-shell/config.toml`. Changes apply on save.

`CHILI_SOCKET` and `CHILI_CONFIG` override the socket and config paths, which helps to run a second copy in a nested Hyprland.

## License

GPL-3.0
