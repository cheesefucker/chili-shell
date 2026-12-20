import QtQuick
import Quickshell.Wayland
import qs.components
import qs.effects
import qs.services

// A window in its place on the workspace. Tap to open, drag to move, flick up to close.
Item {
    id: root

    required property var modelData
    required property Item card
    required property var overview
    readonly property var info: modelData.lastIpcObject
    readonly property var monitor: modelData.monitor?.lastIpcObject
    readonly property bool turned: (monitor?.transform ?? 0) % 2 === 1
    readonly property real monitorWidth: ((turned ? monitor?.height : monitor?.width) ?? 1920) / (monitor?.scale ?? 1)
    readonly property real zoom: card.width / monitorWidth
    readonly property bool known: info?.at !== undefined
    readonly property real homeX: ((info?.at?.[0] ?? 0) - (monitor?.x ?? 0)) * zoom
    readonly property real homeY: ((info?.at?.[1] ?? 0) - (monitor?.y ?? 0)) * zoom

    x: across.value
    y: down.value
    width: (info?.size?.[0] ?? 0) * zoom
    height: (info?.size?.[1] ?? 0) * zoom
    z: drag.active || across.running ? 1 : 0
    visible: known
    scale: size.value
    // Hangs from the pointer.
    rotation: Math.max(-12, Math.min(12, across.velocity * 0.008))

    onKnownChanged: {
        across.jump(homeX);
        down.jump(homeY);
    }

    Spring {
        id: across

        target: drag.active ? drag.at.x : root.homeX
        stiffness: drag.active ? 600 : 170
        damping: drag.active ? 36 : 17
        precision: 0.05
    }

    Spring {
        id: down

        target: drag.active ? drag.at.y : root.homeY
        stiffness: across.stiffness
        damping: across.damping
        precision: 0.05
    }

    Spring {
        id: size

        target: drag.active ? 0.7 : hover.hovered ? 1.02 : 1
        stiffness: 280
        damping: 16
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.surface
        clip: true

        ScreencopyView {
            id: view

            anchors.fill: parent
            captureSource: root.modelData.wayland
            // The others are drawn once, which is enough to recognize them.
            live: root.card.active
            // Capturing ends when the window changes its size.
            onStopped: again.restart()
        }

        Timer {
            id: again

            interval: 250
            onTriggered: {
                view.captureSource = null;
                view.captureSource = Qt.binding(() => root.modelData.wayland);
            }
        }

        Emblem {
            anchors.centerIn: parent
            visible: !view.hasContent
            size: 32
            image: Apps.icon(null, root.info?.class ?? "")
        }

        Rectangle {
            anchors.fill: parent
            color: "transparent"
            border.width: 2
            border.color: hover.hovered || drag.active ? Theme.accent : Theme.textDim
        }
    }

    HoverHandler {
        id: hover
    }

    TapHandler {
        onTapped: {
            Panels.close();
            root.modelData.wayland?.activate();
        }
    }

    TapHandler {
        acceptedButtons: Qt.MiddleButton
        onTapped: root.modelData.wayland?.close()
    }

    DragHandler {
        id: drag

        property point grab
        property point at
        // The speed is gone by the time of the release.
        property vector2d speed
        property real movedAt: 0

        target: null
        onActiveChanged: {
            if (active) {
                grab = Qt.point(root.x, root.y);
                at = grab;
                speed = Qt.vector2d(0, 0);
                return;
            }
            const workspace = root.overview.hovered;
            const flicked = Date.now() - movedAt < 80 && speed.y < -900 && Math.abs(speed.x) < -speed.y;
            root.overview.hovered = 0;
            if (flicked)
                root.modelData.wayland?.close();
            else if (workspace > 0 && workspace !== root.card.workspace)
                Compositor.moveWindow(root.modelData.address, workspace);
        }
        onActiveTranslationChanged: {
            if (!active)
                return;
            speed = centroid.velocity;
            movedAt = Date.now();
            at = Qt.point(grab.x + activeTranslation.x, grab.y + activeTranslation.y);
            const middle = root.card.mapToItem(root.overview, at.x + root.width / 2, at.y + root.height / 2);
            root.overview.hovered = root.overview.workspaceAt(middle.x, middle.y);
        }
    }

    // Above the other cards while it is dragged.
    Binding {
        target: root.card
        property: "z"
        value: 1
        when: drag.active || across.running
    }

    Button {
        anchors {
            right: parent.right
            top: parent.top
            margins: 8
        }
        visible: !drag.active && (Daemon.tablet || hover.hovered) && root.width > 120
        text: "×"
        implicitWidth: Daemon.tablet ? 44 : 30
        implicitHeight: Daemon.tablet ? 44 : 28
        onClicked: root.modelData.wayland?.close()
    }
}
