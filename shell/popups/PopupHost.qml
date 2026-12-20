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

            readonly property real start: Daemon.tablet ? 24 : Theme.barWidth + 28
            readonly property real upper: root.topInset + (Daemon.tablet ? 16 : height < 820 ? 14 : 34)
            readonly property real lower: height - root.bottomInset - 14
            readonly property real end: width - Daemon.frameThickness - 24
            readonly property real gap: 16
            // Low screens get three columns of the dashboard, and leave the model out if that is
            // still not enough.
            readonly property bool low: lower - upper < 300 + sizes.hardware.height + 120 + 2 * gap && end - 28 > 1060
            readonly property bool crowded: lower - upper < 236 + 300 + 120 + 2 * gap
            readonly property bool dragging: popups.count > 0 && popups.held
            readonly property bool hovered: popups.touched
            property int stack: 1

            readonly property var sizes: {
                const right = Math.min(380, end - 24);
                return {
                    sound: Qt.size(right, 168),
                    light: Qt.size(right, 210),
                    modes: Qt.size(right, 30 + Math.ceil(Panels.modes.length / 4) * 92),
                    news: Qt.size(right, 64),
                    clock: Qt.size(424, 236),
                    calendar: Qt.size(300, 300),
                    player: Qt.size(424, 300),
                    hardware: Qt.size(300, 40 + Math.ceil(Math.max(2, Monitor.rows) / 2) * 112),
                    model: Qt.size(740, 120),
                    wifi: Qt.size(right, Math.min(480, lower - upper)),
                    bluetooth: Qt.size(right, Math.min(480, lower - upper)),
                    models: Qt.size(right, Math.min(720, lower - upper)),
                    wallpapers: Qt.size(right, Math.min(620, lower - upper))
                };
            }
            readonly property var homes: {
                const result = {};
                let right = end - sizes.sound.width;
                let y = upper;
                // What does not fit below goes beside.
                for (const name of ["sound", "light", "modes", "news"]) {
                    if (!Panels.exists(name))
                        continue;
                    const need = name === "news" ? 170 : sizes[name].height;
                    if (y > upper && y + need > lower && right - sizes.sound.width - gap >= start) {
                        right -= sizes.sound.width + gap;
                        y = upper;
                    }
                    result[name] = Qt.point(right, y);
                    y += sizes[name].height + gap;
                }
                for (const name of Panels.lists)
                    result[name] = Qt.point(Math.max(24, result.modes.x - sizes.sound.width - gap), Math.max(upper, Math.min(result.modes.y, lower - sizes[name].height)));
                const wide = low ? 1056 : 740;
                const x = Panels.central || start + wide > end ? Math.max(14, (width - wide) / 2) : start;
                result.clock = Qt.point(x, upper);
                result.player = Qt.point(x, upper + 236 + gap);
                result.calendar = Qt.point(x + 440, upper);
                result.hardware = low ? Qt.point(x + 756, upper) : Qt.point(x + 440, upper + 300 + gap);
                result.model = Qt.point(x, Math.min(lower - 120, Math.max(result.player.y + 300, low ? 0 : result.hardware.y + sizes.hardware.height) + gap));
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
                        size: wanted > 0 ? Qt.size(window.sizes[modelData].width, Math.round(Math.min(wanted + 30, window.lower - home.y) / 2) * 2) : window.sizes[modelData]
                        bounds: Qt.rect(window.start - 16, root.topInset + 10, window.end - window.start + 30, window.lower - root.topInset)
                        area: Qt.size(window.width, window.height)
                        border: root.border
                        open: root.here && Panels.parts.includes(modelData) && !(modelData === "model" && window.crowded && Panels.parts.includes("player") && !Panels.places.model)
                        delay: Math.max(0, order) * 70
                        pulled: root.pulling && Panels.groups[Panels.pulled].includes(modelData) && Panels.exists(modelData) ? Panels.pull : -1
                        push: root.volume.reach > 0 ? Math.min(0, window.width - Daemon.frameThickness - root.volume.reach - 14 - base.x - width - (Panels.lists.includes(modelData) && !Panels.places[modelData] ? width + window.gap : 0)) : 0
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
