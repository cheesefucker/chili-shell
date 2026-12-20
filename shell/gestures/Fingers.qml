import QtQuick
import qs.services

// A swipe of two fingers over a touchpad, to the sides or, with another orientation, up and
// down. The other direction is left to the lists. A mouse wheel is not a swipe.
WheelHandler {
    id: root

    property bool going: false
    // The way of the fingers since the beginning: to the right and down is more.
    property real far: 0
    property real speed: 0

    property real aside: 0
    property real last: 0
    // The other direction was first, so this one is not for us.
    property bool missed: false

    // One swipe may go on from one window to another.
    property bool shared: false
    // What moves under the pointer does not take a swipe from the one that moves it.
    readonly property bool taken: Panels.hand !== null && Panels.hand !== root && !(shared && Panels.hand.shared)

    readonly property bool upright: orientation === Qt.Vertical
    // Fingers move the content, or the view over it.
    readonly property int way: Compositor.naturalScroll ? 1 : -1

    // Right before it is going.
    signal beginning
    signal began
    signal moved
    signal dropped

    function finish(): void {
        rest.stop();
        if (going) {
            // They have stopped before they were lifted.
            if (Date.now() - last > 90)
                speed = 0;
            going = false;
            dropped();
        }
        if (Panels.hand === root)
            Panels.hand = null;
        far = 0;
        aside = 0;
        speed = 0;
        missed = false;
    }

    orientation: Qt.Horizontal
    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
    target: null
    // Until it is ours, those behind may take it.
    blocking: going
    onEnabledChanged: {
        if (!enabled)
            finish();
    }
    onWheel: event => {
        if (event.phase === Qt.NoScrollPhase || taken)
            return;
        if (event.phase === Qt.ScrollEnd) {
            finish();
            return;
        }
        // Twelve for a pixel. The pixels themselves are rounded.
        const x = event.angleDelta.x / 12 * way, y = event.angleDelta.y / 12 * way;
        const along = upright ? y : x;
        if (along === 0 && going || missed)
            return;
        const now = Date.now();
        const pace = along / Math.max(0.004, Math.min(0.1, (now - last) / 1000));
        speed += (pace - speed) * 0.4;
        last = now;
        far += along;
        aside += Math.abs(upright ? x : y);
        rest.restart();
        if (!going) {
            if (Math.abs(far) + aside < 5)
                return;
            if (Math.abs(far) <= aside) {
                missed = true;
                return;
            }
            beginning();
            going = true;
            Panels.hand = root;
            began();
        }
        moved();
    }

    Component.onDestruction: {
        if (Panels.hand === root)
            Panels.hand = null;
    }

    // The end is not told when the pointer has left the window.
    readonly property Timer rest: Timer {
        interval: 800
        onTriggered: root.finish()
    }
}
