pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Services.Mpris

Singleton {
    id: root

    // Whatever plays now, or the last one that could.
    readonly property var all: Mpris.players.values.filter(player => player.canControl)
    readonly property MprisPlayer active: picked ?? all.find(player => player.isPlaying) ?? last ?? all[0] ?? null
    readonly property real progress: active?.lengthSupported && active.length > 0 ? Math.max(0, Math.min(1, active.position / active.length)) : 0
    property MprisPlayer last: null
    // Chosen by hand, until another one starts to play.
    property MprisPlayer picked: null

    onActiveChanged: {
        if (active?.isPlaying)
            last = active;
    }

    Instantiator {
        model: Mpris.players

        Connections {
            required property MprisPlayer modelData

            target: modelData

            function onIsPlayingChanged(): void {
                if (modelData.isPlaying && modelData !== root.picked)
                    root.picked = null;
            }
        }
    }
}
