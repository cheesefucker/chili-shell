import QtQuick
import Quickshell.Wayland
import Quickshell.Widgets
import qs.components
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

    x: homeX
    y: homeY
    width: (info?.size?.[0] ?? 0) * zoom
    height: (info?.size?.[1] ?? 0) * zoom
    z: drag.active ? 1 : 0
    visible: known
    scale: drag.active ? 0.8 : 1
    opacity: drag.active ? 0.85 : 1

    Behavior on scale {
        NumberAnimation {
            duration: Theme.durationShort
        }
    }

    ClippingRectangle {
        anchors.fill: parent
        radius: 12
        color: Theme.surfaceContainer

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

        IconImage {
            anchors.centerIn: parent
            visible: !view.hasContent
            implicitSize: Math.min(64, parent.height * 0.4)
            source: Apps.icon(null, root.info?.class ?? "")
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
        // The speed is gone by the time of the release.
        property vector2d speed
        property real movedAt: 0

        target: null
        onActiveChanged: {
            if (active) {
                grab = Qt.point(root.x, root.y);
                speed = Qt.vector2d(0, 0);
                return;
            }
            const workspace = root.overview.hovered;
            const flicked = Date.now() - movedAt < 80 && speed.y < -900 && Math.abs(speed.x) < -speed.y;
            root.overview.hovered = 0;
            root.x = Qt.binding(() => root.homeX);
            root.y = Qt.binding(() => root.homeY);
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
            root.x = grab.x + activeTranslation.x;
            root.y = grab.y + activeTranslation.y;
            const middle = root.mapToItem(root.overview, root.width / 2, root.height / 2);
            root.overview.hovered = root.overview.workspaceAt(middle.x, middle.y);
        }
    }

    // Above the other cards while it is dragged.
    Binding {
        target: root.card
        property: "z"
        value: 1
        when: drag.active
    }

    IconButton {
        anchors {
            right: parent.right
            top: parent.top
            margins: 6
        }
        visible: !drag.active && (Daemon.tablet || hover.hovered) && root.width > 120
        icon: "close"
        size: Daemon.tablet ? 48 : 36
        iconSize: 20
        onClicked: root.modelData.wayland?.close()
    }
}
