import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.effects
import qs.gestures
import qs.services

// Sound and brightness on an island at the right edge of the screen. It is there while the
// pointer is at the edge, and for a moment after one of them changes, over fullscreen programs
// too. Pulled to the left, it brings the notifications and the switches with it.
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
    // The first values are not a change.
    property bool ready: false
    property bool loaded: false
    readonly property bool drawn: Panels.drawerOpen && Panels.partsScreen === screen.name
    readonly property bool pulled: Panels.pulled === "control" && Panels.pulledScreen === screen.name
    readonly property bool open: hovered || flashed || dragged || drawn || pulled
    readonly property real volume: SystemStatus.sink?.audio?.volume ?? -1

    function flash(): void {
        if (!ready || !focused || Session.locked)
            return;
        flashed = true;
        timer.restart();
    }

    onOpenChanged: {
        if (open)
            loaded = true;
    }
    onVolumeChanged: flash()

    Connections {
        target: Daemon

        function onBrightnessChanged(): void {
            root.flash();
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
            root.flash();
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

        // Made once, in the background. While there is nothing to show the window is one
        // transparent point: to make it anew takes longer than to draw it.
        loading: true

        PanelWindow {
            id: window

            // The compositor has made it large.
            readonly property bool ready: root.loaded && width > 1 && height > 1

            readonly property real margin: Daemon.frameThickness + 14
            // Where the island stands when the drawer is open.
            readonly property real far: Theme.drawerWidth(screen) + 24 + 10

            screen: root.screen
            anchors {
                top: true
                right: true
                bottom: root.loaded
            }
            exclusionMode: ExclusionMode.Ignore
            implicitHeight: 1
            implicitWidth: !root.loaded ? 1 : Math.min(screen.width, far + margin + island.width + 60)
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "chili-osd"
            // It only shows itself after a key, and does not stop the pointer.
            mask: Region {
                Region {
                    x: island.x - 4
                    y: island.y
                    width: root.hovered || root.drawn || root.dragged || root.pulled ? island.width + 8 : 0
                    height: island.height
                }
                Region {
                    x: window.width - width
                    // The island goes away from under the pointer, and the fingers go on.
                    width: reel.going ? window.width : root.hovered && !root.drawn || root.pulled ? window.margin + 4 : 0
                    height: window.height
                }
            }

            Spring {
                id: out

                property bool born: false

                target: born && window.ready && root.open ? 1 : 0
                stiffness: 420
                damping: 38
                Component.onCompleted: born = true
                onRunningChanged: {
                    if (!running && born && !root.open)
                        root.loaded = false;
                }
            }

            // It was left before it has come.
            Timer {
                interval: 600
                running: root.loaded && !root.open && !out.running
                onTriggered: root.loaded = false
            }

            // Pulled over the end of a level it stretches, and swings back.
            property real strain: 0

            Spring {
                id: give

                target: root.dragged ? window.strain : 0
                held: root.dragged
                stiffness: 520
                damping: 13
                precision: 0.05
            }

            Spring {
                id: shift

                target: root.pulled ? Panels.pull * window.far : root.drawn ? window.far : 0
                held: root.pulled
                stiffness: 420
                damping: 40
                precision: 0.05
            }

            // The pointer may leave before this window notices it.
            Timer {
                interval: 400
                running: root.hovered && !root.dragged && !root.pulled && !Panels.edgeHovered && !over.hovered
                onTriggered: root.hovered = false
            }

            Item {
                anchors.fill: parent

                HoverHandler {
                    id: over

                    onHoveredChanged: {
                        if (hovered && !root.drawn)
                            root.hovered = true;
                    }
                }

                Pull {
                    screen: root.screen
                }

                Reel {
                    id: reel

                    screen: root.screen
                }

                // On the edge itself the wheel and the fingers are for the sound.
                WheelHandler {
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    blocking: false
                    onWheel: event => {
                        if (event.phase === Qt.NoScrollPhase && event.x > island.x + island.width)
                            SystemStatus.setVolume(root.volume + (event.angleDelta.y > 0 ? 0.03 : -0.03));
                    }
                }

                Fingers {
                    property real from: 0

                    orientation: Qt.Vertical
                    enabled: going || over.point.position.x > island.x + island.width
                    onBeginning: from = root.volume
                    onMoved: SystemStatus.setVolume(Math.max(0, Math.min(1, from - far / 300)))
                }

                Tube {
                    id: island

                    // While the window is one point, nothing in it follows the time.
                    visible: window.ready
                    x: Math.round(parent.width - window.margin - width - shift.value + (1 - out.value) * (width + window.margin + 20))
                    y: Math.round((root.topInset + parent.height - root.bottomInset - height) / 2 + give.value)
                    width: handle.width + columns.width + 12
                    height: Math.min(400, parent.height - root.topInset - root.bottomInset - 40)
                    warm: Math.max(0, Math.min(1, out.value * 1.2))
                    place: Qt.point(x, y)
                    held: shift.held
                    moving: out.running || shift.running || give.running

                    Surface {
                        anchors.fill: parent
                        bright: over.hovered || root.pulled
                    }

                    // Opens what is behind the edge, or puts it back.
                    Item {
                        id: handle

                        width: 26
                        height: parent.height

                        Rectangle {
                            x: 6
                            anchors.verticalCenter: parent.verticalCenter
                            width: 18
                            height: 64
                            radius: Theme.radius
                            color: area.containsMouse ? Theme.hover : "transparent"
                        }

                        Icon {
                            x: 5
                            anchors.verticalCenter: parent.verticalCenter
                            text: root.drawn ? "chevron_right" : "chevron_left"
                            color: area.containsMouse ? Theme.text : Theme.dull
                        }

                        MouseArea {
                            id: area

                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: {
                                if (root.drawn)
                                    Panels.close();
                                else
                                    Panels.showGroup("control", root.screen.name);
                            }
                        }
                    }

                    Row {
                        id: columns

                        x: handle.width
                        y: 12
                        height: parent.height - 24
                        spacing: 8

                        Level {
                            visible: SystemStatus.sink !== null
                            level: Math.max(0, root.volume)
                            off: SystemStatus.muted
                            icon: SystemStatus.volumeIcon
                            onMoved: part => SystemStatus.setVolume(part)
                            onPicked: SystemStatus.mute()
                        }

                        Level {
                            visible: Daemon.brightness >= 0
                            level: Daemon.brightness / 100
                            icon: NightLight.active ? "bedtime" : "light_mode"
                            onMoved: part => {
                                sending.percent = Math.max(1, Math.round(part * 100));
                                sending.start();
                            }
                            onPicked: {
                                if (Tools.nightLight)
                                    NightLight.active = !NightLight.active;
                            }
                        }
                    }
                }

                // The screen is slower than the hand.
                Timer {
                    id: sending

                    property int percent: 100

                    interval: 40
                    onTriggered: Daemon.send({
                        cmd: "brightness",
                        percent: percent
                    })
                }
            }
        }
    }

    component Level: Item {
        id: column

        property real level: 0
        property bool off: false
        property string icon
        // What was asked for, until it is so.
        property real asked: -1
        signal moved(real part)
        signal picked

        function ask(part: real): void {
            asked = Math.max(0, Math.min(1, part));
            moved(asked);
            waiting.restart();
        }

        width: 46
        height: parent.height
        onLevelChanged: {
            if (!grip.held)
                asked = -1;
        }

        // It may be refused, or be the same as before.
        Timer {
            id: waiting

            interval: 800
            onTriggered: {
                if (!grip.held)
                    column.asked = -1;
            }
        }

        Spring {
            id: mark

            target: column.asked >= 0 ? column.asked : Math.min(1, column.level)
            held: grip.held
            stiffness: 400
            damping: 36
            precision: 0.0005
        }

        Spring {
            id: grab

            target: grip.held ? 1 : 0
            stiffness: 260
            damping: 20
        }

        Words {
            anchors.horizontalCenter: parent.horizontalCenter
            height: 26
            text: Math.round(Math.max(0, Math.min(1, mark.value)) * 100)
            color: column.off ? Theme.textDim : Theme.text
        }

        Item {
            id: field

            y: 32
            width: parent.width
            height: Math.floor((parent.height - y - 42) / 2) * 2

            Marks {
                readonly property real level: Math.max(0, Math.min(1, mark.value))
                readonly property real grab: grab_.value
                readonly property real time: visible ? Look.time : 0
                readonly property Spring grab_: grab

                anchors.centerIn: parent
                width: field.height
                height: field.width
                rotation: -90
                shader: "level"
                fill: column.off ? Theme.textDim : Theme.text
            }

            MouseArea {
                id: grip

                function part(y: real): real {
                    const over = y < 0 ? y : Math.max(0, y - height);
                    window.strain = Math.sign(over) * 22 * (1 - Math.exp(-Math.abs(over) / 90));
                    return 1 - y / height;
                }

                anchors.fill: parent
                preventStealing: true
                hoverEnabled: true
                cursorShape: Qt.SizeVerCursor
                readonly property bool held: pressed || fingers.going

                onHeldChanged: {
                    window.strain = 0;
                    root.dragged = held;
                    if (!held)
                        waiting.restart();
                }
                onPressed: event => column.ask(part(event.y))
                onPositionChanged: event => {
                    if (pressed)
                        column.ask(part(event.y));
                }
                onWheel: event => {
                    if (event.phase !== Qt.NoScrollPhase)
                        event.accepted = false;
                    else
                        column.ask(mark.target + (event.angleDelta.y > 0 ? 0.03 : -0.03));
                }

                Fingers {
                    id: fingers

                    property real from: 0

                    orientation: Qt.Vertical
                    onBeginning: from = mark.value
                    onMoved: column.ask(from - far * 1.3 / grip.height)
                }
            }
        }

        IconButton {
            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height - height
            size: 34
            icon: column.icon
            ink: column.off ? Theme.error : Theme.text
            onClicked: column.picked()
        }
    }
}
