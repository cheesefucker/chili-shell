import QtQuick
import Quickshell
import qs.components
import qs.services

// The computer itself.
Part {
    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Column {
        x: 18
        y: 9
        width: parent.width - 36

        Pair {
            width: parent.width
            title: Quickshell.env("USER")
            text: Monitor.host
        }

        Pair {
            width: parent.width
            title: "Linux"
            text: Monitor.kernel
        }

        Pair {
            width: parent.width
            title: "Up for"
            text: Monitor.span(Monitor.uptime)
            tone: Theme.accent
        }
    }
}
