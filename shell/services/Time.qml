pragma Singleton

import QtQuick
import Quickshell

Singleton {
    // English everywhere, with weeks from Monday.
    readonly property var locale: Qt.locale("en_GB")
    readonly property date today: now.date
    readonly property string hours: format("HH")
    readonly property string minutes: format("mm")
    readonly property string shortDate: format("ddd d")
    readonly property string longDate: format("ddd, d MMM")

    readonly property string weekday: format("dddd")
    readonly property string dayMonth: format("d MMMM")
    readonly property string fullDate: {
        const text = format("dddd, d MMMM");
        return text[0].toUpperCase() + text.slice(1);
    }

    function format(pattern: string): string {
        return locale.toString(now.date, pattern);
    }

    function clock(date: date): string {
        return locale.toString(date, "HH:mm");
    }

    SystemClock {
        id: now

        precision: SystemClock.Minutes
    }
}
