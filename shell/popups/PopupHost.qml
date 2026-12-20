import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import qs.effects
import qs.services

// Holds the popups of a screen. The window exists only while there are any.
Scope {
    id: root

    required property ShellScreen screen
    required property real bottomInset
    required property real topInset
    required property Item border
    required property var shell
    required property var volume

    readonly property bool here: Panels.partsScreen === screen.name && Panels.parts.length > 0
    readonly property bool pulling: Panels.pulledScreen === screen.name && Panels.groups[Panels.pulled] !== undefined
    readonly property bool wanted: here || pulling
    property bool loaded: false

    onWantedChanged: {
        if (wanted)
            loaded = true;
    }

    // Lets the last one leave the screen.
    Timer {
        interval: 1200
        running: root.loaded && !root.wanted
        onTriggered: root.loaded = false
    }

    LazyLoader {
        active: root.loaded

        PanelWindow {
            id: window

            readonly property real start: Daemon.tablet ? 24 : Theme.barWidth + 36
            readonly property real upper: root.topInset + (Daemon.tablet ? 16 : height < 820 ? 14 : 34)
            readonly property real lower: height - root.bottomInset - 14
            readonly property real end: width - Daemon.frameThickness - 24
            readonly property real gap: 16
            // Low screens get three columns of the dashboard, and leave the model out if that is
            // still not enough.
            readonly property bool low: lower - upper < 310 + sizes.hardware.height + 120 + 2 * gap && end - 28 > 1072
            readonly property bool crowded: lower - upper < 250 + 310 + 120 + 2 * gap
            readonly property bool dragging: popups.count > 0 && popups.held
            readonly property bool hovered: popups.touched
            property int stack: 1

            readonly property var sizes: {
                const right = Math.min(400, end - 24);
                const rows = Math.max(1, Math.min(6, Monitor.rows));
                return {
                    sound: Qt.size(right, 160),
                    light: Qt.size(right, 230),
                    modes: Qt.size(right, 316),
                    news: Qt.size(right, Math.max(160, lower - upper)),
                    clock: Qt.size(440, 250),
                    calendar: Qt.size(300, 310),
                    player: Qt.size(440, 310),
                    hardware: Qt.size(300, 22 + rows * 62),
                    model: Qt.size(756, 120),
                    wifi: Qt.size(right, Math.min(480, lower - upper)),
                    bluetooth: Qt.size(right, Math.min(480, lower - upper)),
                    models: Qt.size(right, Math.min(720, lower - upper))
                };
            }
            readonly property var homes: {
                const result = {};
                const right = end - sizes.sound.width;
                let y = upper;
                for (const name of ["sound", "light", "modes"]) {
                    if (!Panels.exists(name))
                        continue;
                    result[name] = Qt.point(right, y);
                    y += sizes[name].height + gap;
                }
                result.news = Qt.point(right, y);
                // Not enough room below, so it goes beside.
                if (lower - y < 180)
                    result.news = Qt.point(Math.max(24, right - sizes.sound.width - gap), upper);
                for (const name of Panels.lists)
                    result[name] = Qt.point(Math.max(24, right - sizes.sound.width - gap), Math.max(upper, Math.min(result.modes.y, lower - sizes[name].height)));

                const x = Panels.central || start + (low ? 1072 : 756) > end ? Math.max(14, (width - (low ? 1072 : 756)) / 2) : start;
                result.clock = Qt.point(x, upper);
                result.player = Qt.point(x, upper + 250 + gap);
                result.calendar = Qt.point(x + 456, upper);
                result.hardware = low ? Qt.point(x + 772, upper) : Qt.point(x + 456, upper + 310 + gap);
                result.model = Qt.point(x, Math.min(lower - 120, Math.max(result.player.y + 310, low ? 0 : result.hardware.y + sizes.hardware.height) + gap));
                return result;
            }

            screen: root.screen
            anchors {
                left: true
                top: true
                right: true
                bottom: true
            }
            exclusionMode: ExclusionMode.Ignore
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-popups"
            WlrLayershell.keyboardFocus: root.here ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None

            // Everything around the popups belongs to the windows.
            mask: Region {
                width: window.dragging ? window.width : 0
                height: window.height
                regions: popups.regions
            }

            // A click outside closes what was not dragged to a place.
            HyprlandFocusGrab {
                active: root.here && !Panels.hovering && Panels.loose.length > 0
                windows: [window, root.shell, ...(root.volume.window ? [root.volume.window] : [])]
                onCleared: Panels.close()
            }

            Timer {
                interval: 500
                running: root.here && Panels.hovering && !Panels.edgeHovered && !window.hovered && !window.dragging
                onTriggered: Panels.close()
            }

            Item {
                anchors.fill: parent
                focus: true
                Keys.onEscapePressed: Panels.close()

                Repeater {
                    id: popups

                    property var regions: []
                    property bool held: false
                    property bool touched: false

                    function survey(): void {
                        const all = [];
                        let drag = false, hover = false;
                        for (let i = 0; i < count; i++) {
                            const item = itemAt(i);
                            if (item === null)
                                continue;
                            all.push(item.region);
                            drag = drag || item.dragging;
                            hover = hover || item.hovered;
                        }
                        if (regions.length !== all.length)
                            regions = all;
                        held = drag;
                        touched = hover;
                    }

                    model: Panels.names
                    onItemAdded: survey()

                    Popup {
                        id: popup

                        required property string modelData
                        readonly property int order: Panels.groups[Panels.groupOf(modelData)].indexOf(modelData)

                        name: modelData
                        edge: ["clock", "hardware", "calendar"].includes(modelData) ? "top" : modelData === "player" ? "left" : modelData === "model" ? "bottom" : "right"
                        home: window.homes[modelData] ?? Qt.point(0, 0)
                        size: modelData === "news" ? Qt.size(window.sizes.news.width, window.lower - home.y) : window.sizes[modelData]
                        bounds: Qt.rect(window.start - 16, root.topInset + 10, window.end - window.start + 30, window.lower - root.topInset)
                        area: Qt.size(window.width, window.height)
                        border: root.border
                        open: root.here && Panels.parts.includes(modelData) && !(modelData === "model" && window.crowded && Panels.parts.includes("player") && !Panels.places.model)
                        delay: Math.max(0, order) * 70
                        pulled: root.pulling && Panels.groups[Panels.pulled].includes(modelData) && Panels.exists(modelData) ? Panels.pull : -1
                        push: root.volume.reach > 0 ? Math.min(0, window.width - Daemon.frameThickness - root.volume.reachAt(base.y, base.y + height) - 14 - base.x - width - (Panels.lists.includes(modelData) && !Panels.places[modelData] ? width + window.gap : 0)) : 0
                        onDraggingChanged: {
                            popups.survey();
                            z = window.stack++;
                        }
                        onHoveredChanged: popups.survey()
                        onOpenChanged: z = window.stack++
                    }
                }
            }
        }
    }
}
