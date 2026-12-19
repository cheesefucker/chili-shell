pragma Singleton

import QtQuick
import Quickshell

Singleton {
    readonly property string hours: format("HH")
    readonly property string minutes: format("mm")
    readonly property string shortDate: format("ddd d")
    readonly property string longDate: format("ddd, d MMM")

    readonly property string fullDate: {
        const text = format(Tr.russian ? "dddd, d MMMM" : "dddd, MMMM d");
        return text[0].toUpperCase() + text.slice(1);
    }

    function format(pattern: string): string {
        return Tr.locale.toString(clock.date, pattern);
    }

    SystemClock {
        id: clock

        precision: SystemClock.Minutes
    }
}
