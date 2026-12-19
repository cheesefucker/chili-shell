pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    property alias active: process.running

    Process {
        id: process

        command: ["hyprsunset", "--temperature", "4200"]
    }
}
