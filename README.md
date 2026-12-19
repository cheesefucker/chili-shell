# chili-shell

A Hyprland shell that rearranges itself when a convertible laptop becomes a tablet. Material 3, colours from the wallpaper. Not tried on a convertible yet: see [docs/PLAN.md](docs/PLAN.md).

## Install

On Arch, build the package from [packaging/PKGBUILD](packaging/PKGBUILD) with `makepkg -si`. `chili-shell` then starts the daemon and the shell, restarts them if they crash, and ends with Hyprland.

Without the package: needs Hyprland, Quickshell 0.3+, Qt 6.7+, Rust, and the Material Symbols Rounded and Rubik fonts.

```sh
cargo build --release
PATH="$PWD/target/release:$PATH" CHILI_SHELL_DIR="$PWD/shell" bin/chili-shell
```

The daemon reads the tablet switch from `/dev/input`, so your user has to be in the `input` group. Automatic rotation needs `iio-sensor-proxy`. Screenshots need `grim` and `slurp`, and `satty` or `swappy` to draw on them. Clipboard history needs `wl-clipboard` and `cliphist`; `gpu-screen-recorder` and `hyprsunset` add their own quick settings. Without the daemon the shell stays in the laptop layout.

## Control

```sh
chili status                             # add --json for scripts
chili mode auto|laptop|tablet|toggle     # auto follows the tablet switch
chili bar show|hide|toggle               # a hidden bar appears at the left edge
chili keyboard show|hide|toggle          # opens by itself for text fields in tablet mode
chili rotate auto|lock|normal|left|inverted|right
chili toggle launcher|clipboard|emoji|control|power|overview|pen
chili close                              # whatever is open
chili brightness 60|+10|-10
chili lock                               # --wait at login, until the shell starts
chili wallpaper image.jpg
chili screenshot region|screen           # opens in satty or swappy
chili reload
```

In the launcher Enter opens, Ctrl+Enter opens the other way (the folder of a project, a command in a terminal), Tab switches the tabs and Delete removes a clipboard entry. Arithmetic is calculated as you type. Folders from your home directory open in the default file manager.

With nia installed the launcher also finds albums and artists: Enter plays, Ctrl+Enter opens the player. With `llamactl` quick settings get a page of local language models.

### Touch

Swipes work in tablet mode, from the very edge of the screen:

| From | Opens |
|---|---|
| left | launcher |
| right, top | quick settings |
| bottom, in the middle | overview of workspaces |
| bottom, near a corner | keyboard |

In the overview drag a window to another workspace, or flick it up to close it. A button for pen tools appears in the dock while a pen is in use.

### Toasts

Short messages at the top of the screen tell about the keyboard layout, Caps Lock and Num Lock, the microphone, the charger and a low battery, Wi-Fi and Bluetooth, and the switches of the quick settings. `toasts.show` chooses which. The locks are read from the keyboard lights, which needs the `input` group; the kernel keeps the keys themselves from the daemon.

### Hyprland

[contrib/hyprland.lua](contrib/hyprland.lua) has key bindings to start with.

## Lock screen

`chili lock`, `loginctl lock-session`, sleep and the idle timer lock the screen. The password is checked through PAM with `shell/lock/pam/password`. The first time keep another TTY logged in.

If the shell dies while the screen is locked, Hyprland keeps it locked. Set `misc:allow_session_lock_restore` to let a restarted shell take the lock over.

Run only one shell at a time: notifications, polkit and the lock screen belong to whoever comes first.

## Colours

`chili wallpaper` makes a Material 3 palette from the picture and saves it to `~/.local/state/chili-shell/scheme.json`. `theme.mode` and `theme.style` change its look, and `theme.hook` runs a command after every change, for example to recolour a terminal:

```toml
[theme]
hook = "my-terminal-colours $CHILI_SCHEME"
```

`theme.scheme` takes a ready palette instead, such as the one caelestia keeps in `~/.local/state/caelestia/scheme.json`.

## Configure

Copy [config.example.toml](config.example.toml) to `~/.config/chili-shell/config.toml`. Changes apply on save.

`CHILI_SOCKET` and `CHILI_CONFIG` override the socket and config paths, which helps to run a second copy in a nested Hyprland.

## License

GPL-3.0
