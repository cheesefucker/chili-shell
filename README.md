# chili-shell

A Hyprland shell that rearranges itself when a convertible laptop becomes a tablet. Material 3, colours from the wallpaper. Early work in progress: see [docs/PLAN.md](docs/PLAN.md).

## Run

Needs Hyprland, Quickshell 0.3+, Qt 6.7+, Rust, and the Material Symbols Rounded and Rubik fonts.

```sh
cargo build --release
target/release/chili-d &
qs -p shell
```

The daemon reads the tablet switch from `/dev/input`, so your user has to be in the `input` group. Automatic rotation needs `iio-sensor-proxy`. Without the daemon the shell stays in the laptop layout.

## Control

```sh
chili status                             # add --json for scripts
chili mode auto|laptop|tablet|toggle     # auto follows the tablet switch
chili bar show|hide|toggle               # a hidden bar appears at the left edge
chili keyboard show|hide|toggle          # opens by itself for text fields in tablet mode
chili rotate auto|lock|normal|left|inverted|right
chili reload
```

## Configure

Copy [config.example.toml](config.example.toml) to `~/.config/chili-shell/config.toml`. Changes apply on save.

`CHILI_SOCKET` and `CHILI_CONFIG` override the socket and config paths, which helps to run a second copy in a nested Hyprland.

## License

GPL-3.0
