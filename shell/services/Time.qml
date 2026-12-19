pragma Singleton

import QtQuick
import Quickshell

Singleton {
    readonly property string hours: format("HH")
    readonly property string minutes: format("mm")
    readonly property string shortDate: format("ddd d")
    readonly property string longDate: format("ddd, d MMM")

    function format(pattern: string): string {
        return Qt.locale().toString(clock.date, pattern);
    }

    SystemClock {
        id: clock

        precision: SystemClock.Minutes
    }
}
