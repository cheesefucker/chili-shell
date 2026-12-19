import QtQuick
import Quickshell
import Quickshell.Services.UPower
import Quickshell.Wayland
import qs.services

// Locks, turns the screen off and sleeps when nobody uses the computer.
Scope {
    id: root

    readonly property var times: Daemon.idle
    readonly property int sleep: UPower.onBattery ? times.sleep_on_battery : times.sleep

    IdleMonitor {
        enabled: timeout > 0
        timeout: root.times.lock
        onIsIdleChanged: {
            if (isIdle)
                Session.lock();
        }
    }

    IdleMonitor {
        enabled: timeout > 0
        timeout: root.times.screen_off
        onIsIdleChanged: Compositor.setScreens(!isIdle)
    }

    IdleMonitor {
        enabled: timeout > 0
        timeout: root.sleep
        onIsIdleChanged: {
            if (isIdle)
                Session.run("sleep");
        }
    }
}
