pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Load of the computer. It is measured only while somebody looks at it.
Singleton {
    id: root

    readonly property int historyLength: 48

    property int watchers: 0
    property var stats: null
    readonly property var cpu: stats?.cpu ?? null
    readonly property var gpu: stats?.gpu ?? null
    readonly property var memory: stats?.memory ?? null
    readonly property var disks: stats?.disks ?? []
    readonly property var network: stats?.network ?? null
    // Oldest first: shares of the processor, and bytes per second.
    property var loads: []
    property var received: []
    property var sent: []

    // What chili-d does not tell.
    property var cores: []
    property var ticks: []
    readonly property int coreColumns: cores.length > 16 ? 8 : 4
    readonly property int coreRows: Math.ceil(cores.length / coreColumns)
    property real frequency: 0
    property var load: []
    property real uptime: 0
    property var swap: ({
            used: 0,
            total: 0
        })
    property real cached: 0
    // The interface that leads outside, and what has passed through it since the start.
    property string link
    property var totals: ({
            received: 0,
            sent: 0
        })
    readonly property string host: hostname.text().trim()
    readonly property string kernel: release.text().trim()
    // The first answer is about the time when nobody looked.
    property bool fresh: false

    function part(usage: var): real {
        return usage?.total ? usage.used / usage.total : 0;
    }

    function gigabytes(bytes: real): string {
        const amount = bytes / 1073741824;
        return amount.toFixed(amount < 100 ? 1 : 0);
    }

    // Two units are enough.
    function span(seconds: real): string {
        const minutes = Math.floor(seconds / 60);
        const hours = Math.floor(minutes / 60);
        const days = Math.floor(hours / 24);
        if (days > 0)
            return `${days}d ${hours % 24}h`;
        if (hours > 0)
            return `${hours}h ${minutes % 60}m`;
        return minutes > 0 ? `${minutes}m` : `${Math.floor(seconds)}s`;
    }

    function readCores(text: string): void {
        const next = text.split("\n").filter(line => /^cpu\d/.test(line)).map(line => {
            const times = line.split(/\s+/).slice(1, 9).map(Number);
            const total = times.reduce((sum, time) => sum + time, 0);
            return [total - times[3] - times[4], total];
        });
        cores = next.map((now, i) => {
            const before = ticks[i] ?? now;
            return now[1] > before[1] ? Math.max(0, Math.min(1, (now[0] - before[0]) / (now[1] - before[1]))) : 0;
        });
        ticks = next;
    }

    function readMemory(text: string): void {
        const field = name => Number(text.match(new RegExp(`^${name}:\\s+(\\d+)`, "m"))?.[1] ?? 0) * 1024;
        swap = {
            used: field("SwapTotal") - field("SwapFree"),
            total: field("SwapTotal")
        };
        cached = field("Cached") + field("Buffers") + field("SReclaimable") - field("Shmem");
    }

    function readRoutes(text: string): void {
        link = text.split("\n").map(line => line.split("\t")).find(fields => fields[1] === "00000000")?.[0] ?? "";
    }

    function readTraffic(text: string): void {
        const fields = text.split("\n").find(line => line.trim().startsWith(`${link}:`))?.split(":")[1].trim().split(/\s+/).map(Number);
        totals = {
            received: fields?.[0] ?? 0,
            sent: fields?.[8] ?? 0
        };
    }

    function remember(list: var, amount: real): var {
        return [...list.slice(1 - historyLength), amount];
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
        if (watchers === 0)
            fresh = false;
    }

    Timer {
        interval: root.fresh ? 1000 : 250
        repeat: true
        running: root.watchers > 0
        triggeredOnStart: true
        onTriggered: {
            Daemon.send({
                cmd: "stats"
            });
            for (const file of [stat, meminfo, cpuinfo, loadavg, up, route, dev])
                file.reload();
        }
    }

    // Asks once, to know whether there is a graphics card.
    Timer {
        interval: 2000
        running: root.stats === null
        repeat: true
        onTriggered: Daemon.send({
            cmd: "stats"
        })
    }

    FileView {
        id: hostname

        path: "/proc/sys/kernel/hostname"
        blockLoading: true
    }

    FileView {
        id: release

        path: "/proc/sys/kernel/osrelease"
        blockLoading: true
    }

    FileView {
        id: stat

        path: "/proc/stat"
        onLoaded: root.readCores(text())
    }

    FileView {
        id: meminfo

        path: "/proc/meminfo"
        onLoaded: root.readMemory(text())
    }

    FileView {
        id: cpuinfo

        path: "/proc/cpuinfo"
        onLoaded: {
            const speeds = (text().match(/^cpu MHz.*$/gm) ?? []).map(line => Number(line.split(":")[1]));
            root.frequency = speeds.length > 0 ? Math.max(...speeds) : 0;
        }
    }

    FileView {
        id: loadavg

        path: "/proc/loadavg"
        onLoaded: root.load = text().split(" ").slice(0, 3)
    }

    FileView {
        id: up

        path: "/proc/uptime"
        onLoaded: root.uptime = parseFloat(text())
    }

    FileView {
        id: route

        path: "/proc/net/route"
        onLoaded: root.readRoutes(text())
    }

    FileView {
        id: dev

        path: "/proc/net/dev"
        onLoaded: root.readTraffic(text())
    }

    Connections {
        target: Daemon

        function onStatsReceived(stats: var): void {
            if (root.stats === null || root.fresh)
                root.stats = stats;
            if (root.fresh && root.watchers > 0) {
                root.loads = root.remember(root.loads, stats.cpu.percent / 100);
                root.received = root.remember(root.received, stats.network.received);
                root.sent = root.remember(root.sent, stats.network.sent);
            }
            root.fresh = root.watchers > 0;
        }
    }
}
