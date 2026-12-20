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
}
