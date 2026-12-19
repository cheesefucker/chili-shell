pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland

// Opens a screenshot for drawing, or just saves and copies it without an editor.
Singleton {
    id: root

    readonly property string script: `
        dir="$(xdg-user-dir PICTURES 2>/dev/null || echo "$HOME/Pictures")/Screenshots"
        file="$dir/$(date +%Y-%m-%d_%H-%M-%S).png"
        if [ "$1" = region ]; then
            area="$(slurp)" || exit 0
            set -- -g "$area"
        else
            set -- -o "$2"
        fi
        mkdir -p "$dir"
        if command -v satty >/dev/null; then
            grim "$@" - | satty --filename - --output-filename "$file" --copy-command wl-copy --early-exit
        elif command -v swappy >/dev/null; then
            grim "$@" - | swappy -f - -o "$file"
        else
            grim "$@" "$file" && wl-copy -t image/png < "$file"
        fi
    `

    function take(area: string): void {
        Panels.close();
        delay.area = area;
        delay.restart();
    }

    // Lets the panel leave the screen first.
    Timer {
        id: delay

        property string area

        interval: Theme.durationShort + 100
        onTriggered: Quickshell.execDetached(["sh", "-c", root.script, "sh", area, Hyprland.focusedMonitor?.name ?? ""])
    }
}
