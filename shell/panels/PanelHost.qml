import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.effects
import qs.launcher
import qs.overview
import qs.pen
import qs.power
import qs.services
import qs.settings
import qs.tablet

// Holds the open panel. The window exists only while there is something to show.
Scope {
    id: root

    required property ShellScreen screen
    // Space at the bottom that belongs to the on-screen keyboard.
    required property real keyboardHeight
    readonly property real bottomInset: keyboardHeight
    required property real topInset

    readonly property bool open: Panels.open !== "" && Panels.screen === screen.name
    readonly property bool pulling: Panels.pulled !== "" && Panels.groups[Panels.pulled] === undefined && Panels.pulledScreen === screen.name
    // Outlives the request, so that the panel can leave the screen.
    property string panel: ""
    property bool loaded: false

    onOpenChanged: {
        if (open) {
            panel = Panels.open;
            loaded = true;
        }
    }

    onPullingChanged: {
        if (pulling) {
            panel = Panels.pulled;
            loaded = true;
        } else if (!open && Panels.pull === 0 && panel !== "overview" && (panel !== "launcher" || Daemon.tablet)) {
            // The launcher of the laptop goes away by itself, when its blocks have gone dark, and the
            // camera of the overview when it is back at the desktop.
            loaded = false;
        }
    }

    Connections {
        target: Panels

        function onOpenChanged(): void {
            if (root.open)
                root.panel = Panels.open;
        }
    }

    LazyLoader {
        // Made once, in the background. While there is nothing to show the window is one
        // transparent point: to make it anew takes longer than to draw it.
        loading: true

        PanelWindow {
            id: window

            // The compositor has made it large.
            readonly property bool ready: root.loaded && width > 1 && height > 1

            readonly property real progress: Math.max(0, spring.value)
            // The overview first stands as an exact copy of the desktop, and the camera leaves
            // only when a few frames of it are on the screen. A big window comes late at first.
            property int shown: 0
            readonly property bool primed: shown >= 3
            readonly property real clear: Math.min(1, progress)
            // Between a popup and the edge of the screen.
            readonly property real gap: 24 + (root.bottomInset > 0 ? 0 : Daemon.frameThickness)

            Spring {
                id: spring

                property bool born: false

                // The overview may be late for the fingers, while the pictures of the windows come.
                // It catches up with them quickly first, and only then goes with them.
                property bool caught: false

                target: !born || !window.ready || root.panel === "overview" && !window.primed ? 0 : root.pulling ? Panels.pull : root.open ? 1 : 0
                held: born && window.ready && root.pulling && caught
                // The camera is heavier than a panel.
                readonly property bool heavy: root.panel === "overview"
                readonly property bool late: root.pulling && !caught
                stiffness: late ? 900 : heavy ? root.open ? 110 : 190 : root.open ? 420 : 500
                damping: late ? 60 : heavy ? root.open ? 21 : 28 : root.open ? 40 : 45
                precision: 0.002
                Component.onCompleted: born = true
                onValueChanged: {
                    if (!caught && root.pulling && target > 0 && Math.abs(value - target) < 0.03)
                        caught = true;
                }
            }

            Connections {
                target: root

                function onPullingChanged(): void {
                    // Taken back by the fingers, it is there already.
                    spring.caught = !root.pulling || Panels.pulled !== "overview" || root.open;
                }
            }

            // The fingers tug the open panel up with them, harder and harder, and it springs back
            // to its place when they are gone.
            Spring {
                id: tugged

                readonly property bool here: Panels.tugging && Panels.swipeScreen === root.screen.name

                target: here ? Panels.tug * 64 : 0
                held: here
                stiffness: 520
                damping: 21
                precision: 0.05
            }

            // The panel may come under a pointer that stands still, when the fingers open it on the
            // touchpad. It takes the pointer once the compositor has its new shape.
            Timer {
                interval: 80
                running: root.open
                onTriggered: Compositor.stirPointer()
            }

            // The desktop is taken apart from the beginning, whatever was pulled before.
            Connections {
                target: root

                function onPanelChanged(): void {
                    window.shown = 0;
                    if (root.panel === "overview")
                        spring.jump(0);
                }
            }

            FrameAnimation {
                running: window.ready && root.panel === "overview" && (root.open || root.pulling) && (space.item?.ready ?? false) && !window.primed
                onTriggered: window.shown += 1
            }

            // The launcher of the laptop is made of blocks, and goes when they have gone dark.
            readonly property bool lead: ready && root.panel === "launcher" && !Daemon.tablet
            readonly property bool resting: !spring.running && spring.value === 0 && (launcher.item?.gone ?? true)

            // Later, as the launcher that it takes away is what tells that it rests.
            onRestingChanged: Qt.callLater(window.unload)

            function unload(): void {
                if (resting && !root.open && !root.pulling) {
                    root.loaded = false;
                    window.shown = 0;
                }
            }

            // It was closed before it has come.
            Timer {
                interval: 600
                running: root.loaded && !root.open && !root.pulling && window.resting
                onTriggered: root.loaded = false
            }

            screen: root.screen
            anchors {
                left: root.loaded
                top: true
                right: true
                bottom: root.loaded
            }
            implicitWidth: 1
            implicitHeight: 1
            exclusionMode: ExclusionMode.Ignore
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-panel"
            WlrLayershell.keyboardFocus: !root.open ? WlrKeyboardFocus.None : WlrKeyboardFocus.Exclusive

            // Something was typed, so the panel is in use even without the pointer.
            readonly property bool typed: (area.Window.activeFocusItem?.text ?? "") !== ""
            readonly property Item hovered: !Panels.hovering || !root.open ? null : launcher

            onTypedChanged: {
                if (typed)
                    Panels.hold();
            }

            Timer {
                interval: 350
                running: root.open && Panels.hovering && !Panels.edgeHovered && !pointer.hovered
                onTriggered: Panels.close()
            }

            // The keyboard keeps its own touches. Everything around a panel
            // that was opened by the pointer belongs to the windows.
            mask: Region {
                item: window.hovered
                width: root.open ? window.width : 0
                height: root.open ? window.height - root.bottomInset : 0
            }

            MouseArea {
                anchors.fill: parent
                onClicked: Panels.close()
            }

            Item {
                id: area

                width: parent.width
                height: parent.height - root.bottomInset
                focus: true
                Keys.onEscapePressed: Panels.close()

                HoverHandler {
                    id: pointer
                }

                Loader {
                    id: launcher

                    active: window.lead
                    focus: active
                    anchors.fill: parent
                    sourceComponent: Launcher {
                        open: root.open
                        pulling: root.pulling
                        room: window.gap
                        tug: tugged.value
                    }
                }

                // The windows step back behind the settings.
                Rectangle {
                    x: Daemon.frameThickness
                    y: root.topInset
                    width: parent.width - 2 * x
                    height: parent.height - y - (root.bottomInset > 0 ? 0 : Daemon.frameThickness)
                    radius: Daemon.frameRounding
                    color: Theme.surface
                    opacity: 0.6 * window.clear
                    visible: desk.active
                }

                Loader {
                    id: desk

                    active: window.ready && root.panel === "settings"
                    focus: active
                    anchors.centerIn: parent
                    anchors.verticalCenterOffset: (root.topInset - (root.bottomInset > 0 ? 0 : Daemon.frameThickness)) / 2
                    sourceComponent: SettingsPanel {
                        room: Qt.size(area.width - 2 * Daemon.frameThickness - 40, area.height - root.topInset - 40)
                        warm: window.clear
                        moving: spring.running
                    }
                }

                Sheet {
                    name: "launcher"
                    live: Daemon.tablet
                    sourceComponent: TabletLauncher {}
                }

                Sheet {
                    name: "shade"
                    upper: true
                    sourceComponent: Shade {}
                }

                Whole {
                    id: space

                    name: "overview"
                    // It begins as a copy of the desktop, so it has to be there at once.
                    old: false
                    fault: 0
                    // Calm, with only the magnet of the hand.
                    psy: 0
                    soft: true
                    // Whole from the first frame, as the desktop is. The lines of the tube come
                    // with the way back, and leave with it.
                    warm: root.open || root.pulling || window.progress > 0 ? 1 : 0
                    // Until its pictures are on the screen the desktop under it shows instead.
                    opacity: window.primed || window.progress > 0 ? 1 : 0.004
                    lines: Math.min(1, window.progress * 3)
                    sourceComponent: Overview {
                        screen: root.screen
                        corner: Qt.point(space.x, space.y)
                        away: window.progress
                        open: root.open || root.pulling
                        // Also over the frame of the screen, around it.
                        beyond: pointer.hovered ? Qt.point(pointer.point.position.x - space.x, pointer.point.position.y - space.y) : null
                        waves: space.waves
                    }
                }

                Rise {
                    name: "pen"
                    sourceComponent: PenMenu {}
                }

                Rise {
                    name: "power"
                    sourceComponent: PowerMenu {}
                }

                // From the lower edge up is the way home.
                Item {
                    z: 1000
                    y: parent.height - height
                    width: parent.width
                    height: Daemon.tablet && root.bottomInset === 0 ? 22 : 0

                    DragHandler {
                        property bool done: false

                        target: null
                        xAxis.enabled: false
                        grabPermissions: PointerHandler.CanTakeOverFromAnything
                        onActiveChanged: done = false
                        onActiveTranslationChanged: {
                            if (!active || done || activeTranslation.y > -60)
                                return;
                            done = true;
                            Panels.close();
                        }
                    }
                }
            }
        }
    }

    component Panel: Tube {
        id: tube

        required property string name
        property bool live: true
        property bool whole: false
        property alias sourceComponent: holder.sourceComponent
        readonly property alias item: holder.item
        readonly property real wide: holder.width
        readonly property real high: holder.height

        visible: holder.active
        warm: root.pulling ? window.clear : Math.max(0, Math.min(1, window.progress * 1.15 - 0.1))
        held: root.pulling
        moving: spring.running

        Loader {
            id: holder

            active: window.ready && root.panel === tube.name && tube.live
            focus: active
            width: tube.whole ? tube.width : implicitWidth
            height: tube.whole ? tube.height : implicitHeight
        }
    }

    // Comes from the bottom.
    component Rise: Panel {
        width: wide
        height: high
        x: Math.round((parent.width - width) / 4) * 2
        y: Math.round((parent.height + 30 - (height + 30 + window.gap) * window.progress) / 2) * 2
        place: Qt.point(0, y)
    }

    // Covers everything, and follows the finger from its edge. It is one picture that slides.
    component Sheet: Panel {
        property bool upper: false
        readonly property real lower: root.bottomInset > 0 ? 0 : Daemon.frameThickness
        readonly property real away: 1 - Math.min(1, window.progress)

        whole: true
        margin: 0
        old: false
        fault: 0
        held: false
        moving: false
        alive: away === 0
        warm: away < 1 ? 1 : 0
        x: Daemon.frameThickness
        y: Math.round(root.topInset + (upper ? -(height + root.topInset) : parent.height - root.topInset) * away)
        width: parent.width - 2 * x
        height: parent.height - root.topInset - lower
    }

    // Takes everything inside of the border.
    component Whole: Panel {
        whole: true
        restless: true
        margin: 0
        anchors {
            fill: parent
            topMargin: root.topInset
            leftMargin: Daemon.frameThickness
            rightMargin: Daemon.frameThickness
            bottomMargin: root.bottomInset > 0 ? 0 : Daemon.frameThickness
        }
    }
}
