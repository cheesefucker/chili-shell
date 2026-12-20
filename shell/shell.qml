//@ pragma UseQApplication
// Mesa's helper threads cost about 60 MB, and the shell draws too little to need them.
//@ pragma Env mesa_glthread = false
//@ pragma Env GALLIUM_THREAD = 0

import QtQuick
import Quickshell
import qs.frame
import qs.idle
import qs.lock
import qs.polkit
import qs.services

ShellRoot {
    Variants {
        model: Quickshell.screens

        ScreenShell {}
    }

    Lock {}

    Idle {}

    Polkit {}

    // The programs are read before somebody looks for them.
    Timer {
        interval: 1500
        running: true
        onTriggered: Apps.list
    }

    Connections {
        target: Daemon

        function onScreenshotRequested(area: string): void {
            Screenshot.take(area);
        }
    }
}
