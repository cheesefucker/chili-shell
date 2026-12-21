import QtQuick
import Quickshell.Wayland
import qs.components
import qs.effects
import qs.popups
import qs.services

// A window over its place on the workspace. Tap to open, drag to move. A flick up closes it,
// but in tablet mode only the bin does.
Item {
    id: root

    required property var modelData
    required property Item station
    required property var overview
    // Where its wire comes from.
    required property point socket
    readonly property var info: modelData.lastIpcObject
    readonly property var monitor: modelData.monitor?.lastIpcObject
    readonly property bool known: info?.at !== undefined
    readonly property real wide: info?.size?.[0] ?? 0
    readonly property real high: info?.size?.[1] ?? 0
    // From the middle of the workspace.
    readonly property real homeX: (info?.at?.[0] ?? 0) - (monitor?.x ?? 0) - station.wide / 2
    readonly property real homeY: (info?.at?.[1] ?? 0) - (monitor?.y ?? 0) - station.high / 2
    readonly property real shade: station.part * station.near
    readonly property bool lit: station.current && (hover.hovered || drag.active)
    // In the hand it belongs to the place in front of the camera, whichever workspace is there.
    readonly property matrix4x4 stand: drag.carried ? overview.stand(0, 0) : station.stand
    readonly property real shrink: 1 - 0.07 * Math.min(1, station.part) - 0.25 * grab.value
    readonly property matrix4x4 place: stand.times(overview.shift(across.value + pivot.x * (1 - shrink), down.value + pivot.y * (1 - shrink), -up.value)).times(Qt.matrix4x4(shrink, 0, 0, 0, 0, shrink, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1))
    // The point that stays where it is while the window shrinks.
    readonly property point pivot: drag.active ? drag.grip : Qt.point(wide / 2, high / 2)

    property bool pictured: false

    visible: known
    z: drag.active || across.running ? 500 : station.order.indexOf(modelData.address)
    opacity: drag.carried ? 1 : 1 - 0.35 * Math.min(1, station.part) * (1 - station.near)

    onKnownChanged: settle()
    Component.onCompleted: settle()

    function settle(): void {
        if (!known)
            return;
        const dropped = overview.dropped;
        if (dropped?.address === modelData.address) {
            // It goes on from the hand.
            across.jump(dropped.x);
            down.jump(dropped.y);
            up.jump(dropped.z);
            overview.dropped = null;
            return;
        }
        across.jump(homeX);
        down.jump(homeY);
    }

    Spring {
        id: across

        target: drag.carried ? drag.at.x : root.homeX
        held: drag.carried
        stiffness: 170
        damping: 18
        precision: 0.05
    }

    Spring {
        id: down

        target: drag.carried ? drag.at.y : root.homeY
        held: drag.carried
        stiffness: across.stiffness
        damping: across.damping
        precision: 0.05
    }

    Spring {
        id: raised

        target: drag.carried ? 1 : root.lit ? 0.35 : 0
        stiffness: 260
        damping: 17
    }

    // The camera has it at once, only the hand lifts it on a spring.
    QtObject {
        id: up

        property real extra: late.value
        readonly property real value: root.station.lift(root.modelData.address) + raised.value * 170 * Math.min(1, root.station.part) + extra

        function jump(to: real): void {
            late.jump(to - value);
        }
    }

    Spring {
        id: late

        stiffness: 170
        damping: 18
        precision: 0.05
    }

    Spring {
        id: grab

        target: !drag.active ? 0 : root.overview.binned ? 1.9 : 1
        stiffness: 280
        damping: 18
    }

    // Its place on the workspace, and the threads that hold it there. Only those in front have them.
    Loader {
        readonly property real strength: root.shade * (drag.carried ? 0.35 : 1)

        opacity: strength
        active: root.known && strength > 0.02
        sourceComponent: Item {
            Rectangle {
                width: root.wide
                height: root.high
                color: Qt.alpha(Theme.surface, 0.5)
                border.width: 2
                border.color: root.lit ? Theme.accent : Theme.textDim
                transform: Matrix4x4 {
                    matrix: root.station.stand.times(root.overview.shift(root.homeX, root.homeY, 0))
                }
            }

            Repeater {
                model: 4

                Rectangle {
                    required property int index
                    readonly property real side: index % 2
                    readonly property real edge: index > 1 ? 1 : 0
                    readonly property point low: root.overview.seen(root.station.stand, root.homeX + side * root.wide, root.homeY + edge * root.high, 0)
                    readonly property point upper: root.overview.seen(root.place, side * root.wide, edge * root.high, 0)

                    x: low.x
                    y: low.y - 0.75
                    width: Math.hypot(upper.x - low.x, upper.y - low.y)
                    height: 1.5
                    transformOrigin: Item.Left
                    rotation: Math.atan2(upper.y - low.y, upper.x - low.x) * 180 / Math.PI
                    antialiasing: true
                    color: root.lit ? Theme.accent : Theme.textDim
                    opacity: 0.8
                }
            }
        }
    }

    Item {
        id: sheet

        // In the hand it is over all workspaces.
        parent: drag.carried ? root.overview.air : root
        width: root.wide
        height: root.high
        transform: Matrix4x4 {
            matrix: root.place
        }

        ScreencopyView {
            id: view

            anchors.fill: parent
            captureSource: root.modelData.wayland
            // Capturing ends when the window changes its size.
            onStopped: again.restart()
            onHasContentChanged: {
                if (!hasContent || root.pictured)
                    return;
                root.pictured = true;
                root.station.pictured++;
            }
        }

        Connections {
            target: root.overview
            enabled: root.station.current && view.hasContent && !drag.active

            function onLooked(): void {
                view.captureFrame();
            }
        }

        Timer {
            id: again

            interval: 250
            onTriggered: {
                view.captureSource = null;
                view.captureSource = Qt.binding(() => root.modelData.wayland);
            }
        }

        ShaderEffectSource {
            id: shot

            sourceItem: view
            hideSource: true
            visible: false
        }

        Card {
            // At the desktop it wears the edge that Hyprland gives the window, around it.
            readonly property real desk: Compositor.dressing ? 1 - Math.min(1, root.station.part * 2) : 0
            readonly property real out: Theme.edgeWidth * desk

            anchors.fill: parent
            anchors.margins: -out
            source: shot
            crop: Qt.vector4d(-out / Math.max(1, root.wide), -out / Math.max(1, root.high), 1 + 2 * out / Math.max(1, root.wide), 1 + 2 * out / Math.max(1, root.high))
            corner: 16 + (Theme.corner - 16) * desk
            // At the desktop a clear window shows the wallpaper behind it, and on the way the
            // background comes under it.
            under: root.overview.mist.status === Image.Ready ? root.overview.mist : shot
            below: {
                const c = root.overview.mistCrop, w = root.station.wide, h = root.station.high;
                return Qt.vector4d(c.x + c.z * (root.homeX / w + 0.5), c.y + c.w * (root.homeY / h + 0.5), c.z * root.wide / w, c.w * root.high / h);
            }
            fill: root.overview.mist.status === Image.Ready ? Math.min(1, root.station.part * 1.6) : 1
            // A white window would blind the glass.
            veil: Math.min(1, root.station.part) * (root.lit ? 0.28 : 0.36 + 0.2 * (1 - root.station.near))
            edge_: (root.lit ? 4 : 3) * (1 - desk) + Theme.edgeWidth * desk
            tone: {
                const room = Qt.alpha(drag.carried && root.overview.binned ? Theme.error : root.lit ? Theme.accent : root.station.near > 0.5 ? Theme.text : Theme.textDim, Math.min(1, root.station.part * 2));
                if (desk <= 0)
                    return room;
                const home = root.modelData.activated ? Theme.text : Theme.mix(Theme.textDim, Theme.text, 0.25);
                return Theme.mix(room, home, desk);
            }
        }

        Emblem {
            anchors.centerIn: parent
            visible: !view.hasContent && root.station.part > 0.3
            size: 64
            image: Apps.icon(null, root.info?.class ?? "")
        }

        // What it is.
        Rectangle {
            x: 14
            y: parent.height - height - 14
            width: Math.min(parent.width - 28, name.implicitWidth + 36)
            height: 52
            radius: 12
            color: Theme.surface
            border.width: 2
            border.color: Theme.accent
            visible: root.lit && !drag.active && root.station.part > 0.6 && root.wide > 160

            Label {
                id: name

                x: 18
                width: parent.width - 36
                height: parent.height
                text: root.modelData.title
                textFormat: Text.PlainText
                font.pixelSize: 26
                elide: Text.ElideRight
            }
        }

        HoverHandler {
            id: hover
        }

        TapHandler {
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: {
                if (!root.station.current) {
                    root.overview.enter(root.station.workspace);
                    return;
                }
                const window = root.modelData.wayland;
                root.overview.enter(root.station.workspace, () => window?.activate());
            }
        }

        TapHandler {
            // A finger has no buttons, and every tap of it would count.
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            acceptedButtons: Qt.MiddleButton
            onTapped: root.modelData.wayland?.close()
        }

        Swipe {
            scene: root.overview.swipe
            enabled: !root.station.current || Daemon.tablet
        }

        DragHandler {
            id: drag

            // The place in the window that is held.
            property point grip
            // Set after the place is known.
            property bool carried: false
            readonly property point hand: carried || active ? root.overview.mapFromItem(null, centroid.scenePosition.x, centroid.scenePosition.y) : Qt.point(0, 0)
            readonly property point at: {
                if (!carried)
                    return Qt.point(root.homeX, root.homeY);
                const below = root.overview.under(root.overview.stand(0, 0), hand, -up.value);
                return Qt.point(below.x - grip.x, below.y - grip.y);
            }
            // The speed is gone by the time of the release.
            property vector2d speed
            property real movedAt: 0

            target: null
            enabled: root.station.current || carried
            // A finger that goes to the side turns the room, and up or down it takes the window.
            xAxis.enabled: !Daemon.tablet
            // The room below wants to turn with the same movement.
            grabPermissions: PointerHandler.CanTakeOverFromAnything
            onActiveChanged: {
                if (active) {
                    grip = centroid.pressPosition;
                    carried = true;
                    root.station.carrying = true;
                    root.overview.binArmed = false;
                    root.overview.carrying = true;
                    speed = Qt.vector2d(0, 0);
                    return;
                }
                const workspace = root.overview.hovered;
                const binned = root.overview.binned;
                const flicked = !Daemon.tablet && Date.now() - movedAt < 80 && speed.y < -900 && Math.abs(speed.x) < -speed.y;
                const put = {
                    address: root.modelData.address,
                    x: across.value,
                    y: down.value,
                    z: up.value
                };
                carried = false;
                root.station.carrying = false;
                root.overview.carrying = false;
                root.overview.hovered = root.overview.nowhere;
                root.overview.binned = false;
                if (binned || flicked) {
                    root.modelData.wayland?.close();
                } else if (workspace !== root.overview.nowhere && workspace !== root.station.workspace) {
                    if (workspace === root.overview.current)
                        root.overview.dropped = put;
                    Compositor.moveWindow(root.modelData.address, root.overview.nameOf(workspace));
                }
            }
            onHandChanged: {
                if (!active)
                    return;
                speed = centroid.velocity;
                movedAt = Date.now();
                root.overview.hand = hand;
                root.overview.aim(hand);
            }
        }

        Button {
            anchors {
                right: parent.right
                top: parent.top
                margins: 14
            }
            visible: !drag.active && root.station.current && root.station.part > 0.6 && !Daemon.tablet && hover.hovered && root.wide > 200
            text: "×"
            implicitWidth: 52
            implicitHeight: 48
            onClicked: root.modelData.wayland?.close()
        }
    }

    Cord {
        readonly property point hole: root.overview.seen(root.place, root.wide / 2, 0, 0)

        shown: root.known && root.shade > 0.5 && !drag.carried
        opacity: Math.max(0, root.shade * 2 - 1)
        start: root.socket
        end: hole
        tone: root.lit ? Theme.accent : Theme.textDim
    }
}
