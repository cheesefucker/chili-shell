import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.control
import qs.services

// Shows the volume and brightness for a moment when they change.
Scope {
    id: root

    required property ShellScreen screen
    property string kind: "volume"
    property bool shown: false

    readonly property var audio: SystemStatus.sink?.audio ?? null
    readonly property real volume: audio?.volume ?? -1
    readonly property bool muted: audio?.muted ?? false
    // The first values are not a change.
    property bool ready: false
    property bool loaded: false

    function show(what: string): void {
        if (!ready || Panels.open === "control")
            return;
        kind = what;
        shown = true;
        loaded = true;
        timer.restart();
    }

    onVolumeChanged: show("volume")
    onMutedChanged: show("volume")

    Connections {
        target: Daemon

        function onBrightnessChanged(): void {
            root.show("brightness");
        }
    }

    // Switching to another output changes the volume too.
    Connections {
        target: SystemStatus

        function onSinkChanged(): void {
            root.ready = false;
            settle.restart();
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
        onTriggered: root.shown = false
    }

    LazyLoader {
        active: root.loaded

        PanelWindow {
            id: window

            property real progress: 0

            Component.onCompleted: progress = Qt.binding(() => root.shown ? 1 : 0)
            onProgressChanged: {
                if (progress === 0 && !root.shown)
                    root.loaded = false;
            }

            Behavior on progress {
                Motion {
                    duration: 300
                }
            }

            screen: root.screen
            anchors.right: true
            exclusionMode: ExclusionMode.Ignore
            implicitWidth: 78 + Daemon.frameRounding
            implicitHeight: 270 + 2 * Daemon.frameRounding
            color: "transparent"
            mask: Region {}
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-osd"

            Rectangle {
                id: panel

                x: parent.width - width * window.progress
                y: Daemon.frameRounding
                width: 78
                height: 270
                topLeftRadius: 28
                bottomLeftRadius: 28
                color: Theme.surface

                Fillet {
                    x: parent.width - Daemon.frameThickness - width
                    y: -height
                }

                Fillet {
                    x: parent.width - Daemon.frameThickness - width
                    y: parent.height
                    rotation: 270
                }

                Column {
                    anchors {
                        fill: parent
                        margins: 14
                        rightMargin: 14 + Daemon.frameThickness / 2
                    }
                    spacing: 10

                    Label {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: root.kind === "volume" ? Math.round(root.volume * 100) : Daemon.brightness
                        font.pixelSize: 14
                    }

                    ValueSlider {
                        width: parent.width
                        height: parent.height - y
                        vertical: true
                        interactive: false
                        icon: root.kind === "volume" ? SystemStatus.volumeIcon : "light_mode"
                        value: root.kind === "volume" ? root.volume : Daemon.brightness / 100
                        muted: root.kind === "volume" && root.muted
                    }
                }
            }
        }
    }
}
