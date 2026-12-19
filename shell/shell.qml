//@ pragma UseQApplication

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

    Connections {
        target: Daemon

        function onScreenshotRequested(area: string): void {
            Screenshot.take(area);
        }
    }
}
