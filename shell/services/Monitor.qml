pragma Singleton

import QtQuick
import Quickshell

// Load of the computer. It is measured only while somebody looks at it.
Singleton {
    id: root

    readonly property int historyLength: 40

    property int watchers: 0
    // Somebody sees just a small part of it, so it does not have to be exact.
    property bool glance: false
    property var stats: null
    readonly property var cpu: stats?.cpu ?? null
    readonly property var gpu: stats?.gpu ?? null
    readonly property var memory: stats?.memory ?? null
    readonly property var disks: stats?.disks ?? []
    // How many of them there are to show.
    readonly property int rows: 2 + (gpu !== null ? 1 : 0) + Math.min(2, disks.length) + (network !== null ? 1 : 0)
    readonly property var network: stats?.network ?? null
    // Bytes per second in both directions, oldest first.
    property var traffic: []
    // The first answer is about the time when nobody looked.
    property bool fresh: false

    function part(usage: var): real {
        return usage?.total ? usage.used / usage.total : 0;
    }

    function size(bytes: real): string {
        const units = ["B", "KB", "MB", "GB", "TB"];
        let unit = 0;
        while (bytes >= 1000 && unit < units.length - 1) {
            bytes /= 1024;
            unit++;
        }
        return `${bytes.toFixed(unit > 0 && bytes < 100 ? 1 : 0)} ${units[unit]}`;
    }

    onWatchersChanged: {
        if (watchers === 0 && !glance)
            fresh = false;
    }

    Timer {
        interval: !root.fresh ? 250 : root.watchers > 0 ? 1000 : 3000
        repeat: true
        running: root.watchers > 0 || root.glance
        triggeredOnStart: true
        onTriggered: Daemon.send({
            cmd: "stats"
        })
    }

    Connections {
        target: Daemon

        function onStatsReceived(stats: var): void {
            if (root.stats === null || root.fresh)
                root.stats = stats;
            if (root.fresh && root.watchers > 0)
                root.traffic = [...root.traffic.slice(1 - root.historyLength), stats.network.received + stats.network.sent];
            root.fresh = root.watchers > 0 || root.glance;
        }
    }
}
