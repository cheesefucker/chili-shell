import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.effects
import qs.frame
import qs.services

// Volume at the right edge of the screen. The border swells where the level is while the
// pointer is there, and for a moment after the volume or the brightness changes. It is over
// fullscreen programs too.
Scope {
    id: root

    required property ShellScreen screen
    required property bool focused
    required property real topInset
    required property real bottomInset

    readonly property alias window: loader.item
    // The pointer came to the edge.
    property bool hovered: false
    property bool flashed: false
    property bool dragged: false
    property string kind: "volume"
    // The first values are not a change.
    property bool ready: false
    property bool loaded: false
    property real reach: 0
    readonly property bool open: hovered && SystemStatus.sink !== null || flashed || dragged

    readonly property real volume: SystemStatus.sink?.audio?.volume ?? -1

    function reachAt(from: real, to: real): real {
        return window?.side.reach(from, to) ?? 0;
    }

    function flash(what: string): void {
        if (!ready || !focused || Session.locked)
            return;
        // The popup shows it by itself.
        if (!open && Panels.partOpen(what === "volume" ? "sound" : "light"))
            return;
        if (!hovered && !dragged)
            kind = what;
        flashed = true;
        loaded = true;
        timer.restart();
    }

    onHoveredChanged: {
        if (hovered)
            kind = "volume";
    }
    onOpenChanged: {
        if (open)
            loaded = true;
    }
    onVolumeChanged: flash("volume")

    Connections {
        target: Daemon

        function onBrightnessChanged(): void {
            root.flash("brightness");
        }
    }

    // Switching to another output changes the volume too.
    Connections {
        target: SystemStatus

        function onSinkChanged(): void {
            root.ready = false;
            settle.restart();
        }

        function onMutedChanged(): void {
            root.flash("volume");
        }
    }

    Timer {
        id: settle

        interval: 1500
        running: true
        onTriggered: root.ready = true
    }

    Timer {
        id: timer

        interval: 1600
        onTriggered: root.flashed = false
    }

    LazyLoader {
        id: loader

        active: root.loaded

        PanelWindow {
            id: window

            readonly property alias side: side
            readonly property bool bright: root.kind === "brightness"
            readonly property bool muted: !bright && SystemStatus.muted
            readonly property real upper: root.topInset + 60
            readonly property real length: height - upper - root.bottomInset - 60
            readonly property real at: upper + length * (1 - mark.value)

            function slide(y: real): void {
                SystemStatus.setVolume(1 - (y - upper) / length);
            }

            screen: root.screen
            anchors {
                top: true
                right: true
                bottom: true
            }
            exclusionMode: ExclusionMode.Ignore
            implicitWidth: 270
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-osd"
            mask: Region {
                x: root.dragged ? 0 : window.width - width
                width: root.dragged ? window.width : root.hovered ? 56 : 0
                height: window.height
            }

            Spring {
                id: swell

                property bool born: false

                target: born && root.open ? 1 : 0
                stiffness: 190
                damping: 17
                Component.onCompleted: born = true
                onValueChanged: root.reach = value
                onRunningChanged: {
                    if (!running && born && !root.open)
                        root.loaded = false;
                }
            }

            Spring {
                id: mark

                target: Math.max(0, Math.min(1, window.bright ? Daemon.brightness / 100 : root.volume))
                stiffness: 300
                damping: 21
                precision: 0.0005
            }

            Side {
                id: side

                area: Qt.size(root.screen.width, root.screen.height)
                inner: Qt.vector4d(-100, root.topInset, area.width - Daemon.frameThickness, area.height - root.bottomInset)
                place: Qt.point(area.width - width, 0)
                vertical: true
                anchors.fill: parent
                at: window.at
                pull: 176 * Math.max(0, swell.value)
                spread: 92
            }

            Marks {
                y: window.upper - pitch / 2
                width: parent.width
                height: window.length + pitch

                readonly property real pitch: window.length / 50
                readonly property real level: mark.value
                readonly property real open_: Math.max(0, swell.value)

                shader: "volume"
                fill: window.muted ? Theme.hatch : window.bright ? Theme.sun : Theme.primary
                anchors.right: parent.right
            }

            Column {
                x: parent.width - 60 * swell.value - width - 8
                y: window.at - 20
                opacity: Math.max(0, Math.min(1, swell.value * 1.6 - 0.6))

                Label {
                    anchors.horizontalCenter: parent.horizontalCenter
                    height: 40
                    text: Math.round(Math.max(0, Math.min(1, mark.value)) * 100)
                    color: window.muted ? Theme.textDim : Theme.text
                    font.pixelSize: 34
                    font.weight: Font.Bold
                }
            }

            MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                preventStealing: true
                acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                cursorShape: Qt.SizeVerCursor
                onContainsMouseChanged: {
                    if (root.hovered || root.dragged)
                        Panels.edgeHovered = containsMouse;
                    if (!containsMouse && !pressed)
                        root.hovered = false;
                }
                onPressed: event => {
                    if (event.button === Qt.MiddleButton) {
                        SystemStatus.mute();
                        return;
                    }
                    root.dragged = true;
                    window.slide(event.y);
                }
                onPositionChanged: event => {
                    if (root.dragged)
                        window.slide(event.y);
                }
                onReleased: {
                    root.dragged = false;
                    root.hovered = containsMouse;
                }
                onCanceled: root.dragged = false
                onWheel: event => SystemStatus.setVolume(root.volume + (event.angleDelta.y > 0 ? 0.03 : -0.03))
            }
        }
    }
}
