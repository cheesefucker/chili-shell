pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Locking and turning the computer off.
Singleton {
    id: root

    // Programs that need more rights ask through the shell.
    property bool asksPasswords: false

    property bool locked: false
    // Keeps the computer awake while it is not used.
    property bool awake: false

    function lock(): void {
        Panels.close();
        locked = true;
    }

    function run(action: string): void {
        Panels.close();
        switch (action) {
        case "lock":
            lock();
            break;
        case "sleep":
            Quickshell.execDetached(["systemctl", "suspend"]);
            break;
        case "logout":
            Compositor.exit();
            break;
        case "reboot":
            Quickshell.execDetached(["systemctl", "reboot"]);
            break;
        case "poweroff":
            Quickshell.execDetached(["systemctl", "poweroff"]);
            break;
        }
    }

    // chili-shell brings back both of them. Without it only the shell is loaded anew.
    function restart(): void {
        Panels.close();
        restarter.running = true;
    }

    Connections {
        target: Daemon

        function onLockRequested(locked: bool): void {
            if (locked)
                root.lock();
            else
                root.locked = false;
        }

        // The screen stays locked if the shell restarts, so it has to take the lock over.
        function onLockLeftBehind(): void {
            restorable.running = true;
        }
    }

    // Hyprland disconnects a program that asks for this without permission.
    Process {
        id: restorable

        command: ["hyprctl", "getoption", "misc:allow_session_lock_restore", "-j"]
        stdout: StdioCollector {
            onStreamFinished: {
                if (/"(int|bool)": *(1|true)/.test(text))
                    root.lock();
                else
                    console.warn("cannot take the lock over: misc:allow_session_lock_restore is off");
            }
        }
    }

    // The daemon and the shell are children of chili-shell, through a loop each.
    Process {
        id: restarter

        command: ["sh", "-c", `shell=$1
loop=$(ps -o ppid= -p "$shell" | tr -d ' ')
top=$(ps -o ppid= -p "$loop" | tr -d ' ')
[ "$(cat "/proc/$top/comm" 2>/dev/null)" = chili-shell ] || exit 1
for loop in $(pgrep -P "$top"); do
    pkill -P "$loop" -x chili-d
done
kill "$shell"`, "sh", String(Quickshell.processId)]
        onExited: code => {
            if (code !== 0)
                Quickshell.reload(true);
        }
    }
}
