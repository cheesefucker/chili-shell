import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.effects
import qs.frame
import qs.services

// Volume at the right edge of the screen. The border gets wider while the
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
    // Where it was dragged to, until the sound gets there.
    property real asked: -1
    property string kind: "volume"
    // The first values are not a change.
    property bool ready: false
    property bool loaded: false
    // How far it comes out of the border.
    property real reach: 0
    readonly property bool open: hovered && SystemStatus.sink !== null || flashed || dragged

    readonly property real volume: SystemStatus.sink?.audio?.volume ?? -1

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
    onVolumeChanged: {
        if (!dragged)
            asked = -1;
        flash("volume");
    }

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

            readonly property bool bright: root.kind === "brightness"
            readonly property bool muted: !bright && SystemStatus.muted
            readonly property real upper: root.topInset + 60
            readonly property real length: height - upper - root.bottomInset - 60
            readonly property real at: upper + length * (1 - mark.value)

            function slide(y: real): void {
                root.asked = Math.max(0, Math.min(1, 1 - (y - upper) / length));
                SystemStatus.setVolume(root.asked);
            }

            screen: root.screen
            anchors {
                top: true
                right: true
                bottom: true
            }
            exclusionMode: ExclusionMode.Ignore
            implicitWidth: 240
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
                stiffness: 420
                damping: 40
                Component.onCompleted: born = true
                onValueChanged: root.reach = 42 * Math.max(0, value)
                onRunningChanged: {
                    if (!running && born && !root.open)
                        root.loaded = false;
                }
            }

            Spring {
                id: mark

                target: Math.max(0, Math.min(1, window.bright ? Daemon.brightness / 100 : root.asked >= 0 ? root.asked : root.volume))
                held: root.dragged
                stiffness: 300
                damping: 21
                precision: 0.0005
            }

            Side {
                area: Qt.size(root.screen.width, root.screen.height)
                inner: Qt.vector4d(-100, root.topInset, area.width - Daemon.frameThickness - root.reach, area.height - root.bottomInset)
                place: Qt.point(area.width - width, 0)
                anchors.fill: parent
            }

            Rectangle {
                x: parent.width - Daemon.frameThickness - root.reach / 2 - width / 2
                y: window.upper
                width: 26
                height: window.length
                radius: Theme.radius
                color: Theme.field
                opacity: Math.min(1, root.reach / 60)

                Rectangle {
                    y: parent.height - height
                    width: parent.width
                    height: parent.height * Math.max(0, Math.min(1, mark.value))
                    radius: parent.radius
                    color: window.muted ? Theme.hover : Theme.pick
                }
            }

            Label {
                x: parent.width - Daemon.frameThickness - root.reach / 2 - width / 2
                y: window.upper + window.length - height - 8
                opacity: swell.value > 0.7 ? 1 : 0
                text: Math.round(Math.max(0, Math.min(1, mark.value)) * 100)
                color: window.muted ? Theme.dull : Theme.text
            }

            // The pointer may leave before this window notices it.
            Timer {
                interval: 400
                running: root.hovered && !root.dragged && !Panels.edgeHovered && !area.containsMouse
                onTriggered: root.hovered = false
            }

            MouseArea {
                id: area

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
                    root.kind = "volume";
                    window.slide(event.y);
                    root.dragged = true;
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
