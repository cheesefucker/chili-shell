pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Services.Mpris

Singleton {
    // Whatever plays now, or the last one that could.
    readonly property var all: Mpris.players.values.filter(player => player.canControl)
    readonly property MprisPlayer active: all.find(player => player.isPlaying) ?? last ?? all[0] ?? null
    property MprisPlayer last: null

    onActiveChanged: {
        if (active?.isPlaying)
            last = active;
    }
}
