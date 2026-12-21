import QtQuick
import qs.effects

// Pages in a row that go with two fingers on a touchpad. It only counts: at 1.5 the second and
// the third page are seen half each. Lies under everything that is turned.
Item {
    id: root

    required property int current
    property real first: -Infinity
    property real last: Infinity
    // Of the fingers, for one page.
    property real pitch: 330
    // Also up and down.
    property bool upright: false
    property bool free: true
    // Pulled by the mouse instead of the fingers.
    property bool pulled: false
    readonly property bool going: aside.going || up.going || pulled
    readonly property bool busy: going || spring.running
    readonly property alias value: spring.value
    property real from: 0
    property real at: 0
    signal chosen(int index)

    function jump(): void {
        spring.jump(current);
    }

    function take(): void {
        from = at = spring.value;
        pulled = true;
    }

    function release(speed: real): void {
        drop(speed);
        pulled = false;
    }

    function move(far: real): void {
        const to = from - far / pitch;
        // One swipe turns one page, as it is let go. Behind the ends there is nothing, and past
        // the next page there is no more for this swipe: it only gives way a little there.
        const near = Math.round(from);
        const low = Math.max(first, near - 1), high = Math.min(last, near + 1);
        const soft = (over, end) => (end ? 0.22 : 0.12) * (1 - Math.exp(-over * 2));
        at = to > high ? high + soft(to - high, high === last) : to < low ? low - soft(low - to, low === first) : to;
    }

    function drop(speed: real): void {
        const near = Math.round(from);
        const far = at - speed / pitch * 0.18 - near;
        const next = Math.max(first, Math.min(last, near + (far > 0.35 ? 1 : far < -0.35 ? -1 : 0)));
        if (next !== current)
            chosen(next);
    }

    anchors.fill: parent

    Spring {
        id: spring

        target: root.going ? root.at : root.current
        held: root.going
        stiffness: 210
        damping: 29
        precision: 0.0005
    }

    Turn {
        id: aside

        enabled: going || root.free && !up.going
    }

    Turn {
        id: up

        orientation: Qt.Vertical
        enabled: going || root.free && root.upright && !aside.going
    }

    component Turn: Fingers {
        // Before it is going, the place has to be known.
        onBeginning: root.from = root.at = spring.value
        onMoved: root.move(far)
        onDropped: root.drop(speed)
    }
}
