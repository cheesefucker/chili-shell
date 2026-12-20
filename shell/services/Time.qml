pragma Singleton

import QtQuick
import Quickshell

Singleton {
    readonly property date today: now.date
    readonly property string hours: format("HH")
    readonly property string minutes: format("mm")
    readonly property string shortDate: format("ddd d")
    readonly property string longDate: format("ddd, d MMM")

    readonly property string weekday: format("dddd")
    readonly property string dayMonth: format(Tr.russian ? "d MMMM" : "MMMM d")
    readonly property string fullDate: {
        const text = format(Tr.russian ? "dddd, d MMMM" : "dddd, MMMM d");
        return text[0].toUpperCase() + text.slice(1);
    }

    function format(pattern: string): string {
        return Tr.locale.toString(now.date, pattern);
    }

    function clock(date: date): string {
        return Tr.locale.toString(date, "HH:mm");
    }

    SystemClock {
        id: now

        precision: SystemClock.Minutes
    }
}
