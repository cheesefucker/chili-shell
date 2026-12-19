import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.services

Scope {
    Auth {
        id: checker

        onSucceeded: Session.locked = false
    }

    WlSessionLock {
        id: lock

        locked: Session.locked
        // The compositor refuses when another program holds the lock.
        onLockStateChanged: {
            if (!locked && Session.locked)
                Session.locked = false;
        }
        onSecureStateChanged: Daemon.reportLock(secure)

        WlSessionLockSurface {
            id: surface

            color: Theme.surface

            LockScreen {
                anchors.fill: parent
                auth: checker
                screen: surface.screen
            }
        }
    }
}
