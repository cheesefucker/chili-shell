//@ pragma UseQApplication

import Quickshell
import qs.frame
import qs.idle
import qs.lock
import qs.polkit

ShellRoot {
    Variants {
        model: Quickshell.screens

        ScreenShell {}
    }

    Lock {}

    Idle {}

    Polkit {}
}
