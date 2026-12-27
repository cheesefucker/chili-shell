#!/bin/sh
# Looks for what the shell works with. Prints a line for everything: its name, its state and a note.
#   ok       it is there
#   missing  it has to be installed
#   off      it is installed, but does not run or is not set up
#   login    it works after the next login
#   never    it cannot be on this computer, the note tells why
# What is of no use on this computer is not printed.
#
# health.sh PID_OF_THE_SHELL NOTES_COMMAND PROGRAMS_THAT_TAKE_THE_COLOURS

shell=$1
notes=$2
programs=" $3 "
config=${XDG_CONFIG_HOME:-$HOME/.config}
user=$(id -un)

say() {
    echo "$*"
}

has() {
    command -v "$1" >/dev/null 2>&1
}

# The first name is what it is called, the others are the programs that it needs.
tools() {
    name=$1
    shift
    for tool; do
        has "$tool" || {
            say "$name" missing
            return
        }
    done
    say "$name" ok
}

service() {
    if systemctl is-active -q "$2" 2>/dev/null; then
        say "$1" ok
    elif systemctl cat "$2" >/dev/null 2>&1; then
        say "$1" off
    else
        say "$1" missing
    fi
}

# It is in the settings of a program, which may lie behind links.
line() {
    name=$1
    words=$2
    shift 2
    if grep -RqsF -- "$words" "$@"; then
        say "$name" ok
    else
        say "$name" off
    fi
}

takes() {
    case $programs in *" $1 "*) ;; *) return 1 ;; esac
}

has pacman && has pkexec && say pacman ok
for helper in paru yay; do
    has "$helper" && has xdg-terminal-exec && say aur ok "$helper" && break
done

# How the computer starts, for the page of it.
has chili-greeter-setup && say start-login "$(chili-greeter-setup check)"
has chili-boot-setup && say start-logo "$(chili-boot-setup check)"

# Who shows the notifications.
owner=$(busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus GetConnectionUnixProcessID s org.freedesktop.Notifications 2>/dev/null | cut -d' ' -f2)
if [ "$owner" = "$shell" ]; then
    say notifications ok
else
    say notifications off "$(cat "/proc/${owner:-none}/comm" 2>/dev/null)"
fi

case " $(id -nG) " in
*" input "*) say input ok ;;
*)
    case " $(id -nG "$user") " in
    *" input "*) say input login ;;
    *) say input missing ;;
    esac
    ;;
esac

if ! has wpctl || ! has wireplumber; then
    say sound missing
elif pgrep -u "$(id -u)" -x wireplumber >/dev/null; then
    say sound ok
else
    say sound login
fi

service network NetworkManager.service
[ -n "$(ls /sys/class/bluetooth 2>/dev/null)" ] && service bluetooth bluetooth.service
if ls /sys/class/power_supply/BAT* >/dev/null 2>&1; then
    tools battery upower
fi
# These two would argue about the same settings.
has tlp || tools power powerprofilesctl
if ls /sys/bus/iio/devices/*/in_accel* >/dev/null 2>&1; then
    if systemctl cat iio-sensor-proxy.service >/dev/null 2>&1; then
        say rotation ok
    else
        say rotation missing
    fi
fi
if [ -e /usr/lib/security/pam_fprintd.so ] || [ -e /lib/security/pam_fprintd.so ] || [ -e /usr/lib64/security/pam_fprintd.so ]; then
    say finger ok
else
    say finger missing
fi
if [ -e /usr/share/hwdata/pci.ids ] || [ -e /usr/share/misc/pci.ids ]; then
    say names ok
else
    say names missing
fi

# Monitors of a computer without a backlight of its own are set through DDC/CI.
if [ -z "$(ls /sys/class/backlight 2>/dev/null)" ]; then
    if ! has ddcutil; then
        say brightness missing
    elif ! ls /dev/i2c-* >/dev/null 2>&1; then
        say brightness off
    else
        say brightness ok
    fi
fi

tools clipboard wl-copy cliphist
tools screenshots grim slurp
if has satty || has swappy; then
    say drawing ok
else
    say drawing missing
fi
tools recorder gpu-screen-recorder
if chili-view check 2>/dev/null; then
    say viewer ok
else
    tools viewer mpv
fi
tools night hyprsunset
tools terminal xdg-terminal-exec
tools open xdg-open
tools types update-desktop-database
# Nothing has to be read until a program is chosen.
variables=environment.d/90-defaultctl.conf
[ -e "$config/$variables" ] && line variables "$variables" "$HOME/.zshrc" "$HOME/.zprofile" "$HOME/.zshenv" "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.profile"
tools git git
[ "$notes" = rnote ] && tools notes rnote

if takes gtk; then
    if [ -d /usr/share/themes/adw-gtk3 ] || [ -d "$HOME/.local/share/themes/adw-gtk3" ] || [ -d "$HOME/.themes/adw-gtk3" ]; then
        say gtk ok
    else
        say gtk missing
    fi
fi
if takes qt; then
    if [ -z "$(find /usr/lib /usr/lib64 -maxdepth 5 -name '*qt6engine*.so' 2>/dev/null)" ]; then
        say qt missing
    elif [ "$QT_QPA_PLATFORMTHEME" = qtengine ]; then
        say qt ok
    else
        say qt off
    fi
fi
if takes firefox && has firefox; then
    if [ -e /usr/lib/firefox/chili.cfg ] && [ -e /usr/lib/firefox/defaults/pref/chili-prefs.js ]; then
        say firefox ok
    elif [ -e /usr/share/doc/chili-shell/firefox/chili.cfg ]; then
        say firefox missing
    else
        say firefox off
    fi
fi
takes kitty && has kitty && line kitty chili-shell/theme/kitty.conf "$config/kitty"
takes neovim && has nvim && line neovim chili-shell/theme/nvim.lua "$config/nvim"
takes btop && has btop && line btop 'color_theme = "chili"' "$config/btop/btop.conf"
takes cava && has cava && line cava "theme = 'chili'" "$config/cava/config"
takes hyprfm && has hyprfm && line hyprfm "theme = 'chili'" "$config/hyprfm/config.toml"
takes kamina && has kamina && line kamina 'theme = "chili"' "$config/kamina/config.toml"
exit 0
