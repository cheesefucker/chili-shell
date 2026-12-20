pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// What the programs take, from top. It runs only while somebody looks.
Singleton {
    id: root

    property int watchers: 0
    // Processes with one name are one program. The load is a share of the whole processor.
    property var all: []
    property var next: ({})
    // The first answer of top is about the time since the start.
    property int answers: 0

    function bytes(text: string): real {
        const unit = {
            m: 1048576,
            g: 1073741824,
            t: 1099511627776
        }[text.slice(-1)];
        return parseFloat(text) * (unit ?? 1024);
    }

    function read(line: string): void {
        // The empty line before an answer sticks to it.
        if (line.trim().startsWith("top - ")) {
            if (answers > 1)
                all = Object.values(next);
            next = {};
            answers++;
            return;
        }
        const fields = line.trim().split(/\s+/);
        if (fields.length < 12 || !/^\d+$/.test(fields[0]))
            return;
        const name = fields.slice(11).join(" ");
        const task = next[name] ?? (next[name] = {
            name: name,
            count: 0,
            cpu: 0,
            memory: 0
        });
        task.count++;
        task.cpu += parseFloat(fields[8]) / 100 / Math.max(1, Monitor.cores.length);
        // What is shared is not counted for each of them.
        task.memory += Math.max(0, bytes(fields[5]) - bytes(fields[6]));
    }

    onWatchersChanged: {
        if (watchers === 0)
            answers = 0;
    }

    Process {
        command: ["top", "-b", "-d", "1.5", "-w", "200"]
        // Its own settings could change the columns.
        environment: ({
                LC_ALL: "C",
                HOME: "/nonexistent",
                XDG_CONFIG_HOME: "/nonexistent"
            })
        running: root.watchers > 0
        stdout: SplitParser {
            onRead: line => root.read(line)
        }
    }
}
