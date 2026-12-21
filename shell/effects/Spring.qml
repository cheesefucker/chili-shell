import QtQuick

// A value on a spring. It follows the target, and keeps its speed when the target moves.
// While it is held there is no spring: the value is the target, and only its speed is measured.
FrameAnimation {
    id: root

    property real target: 0
    property real value: 0
    property real velocity: 0
    property real stiffness: 190
    property real damping: 17
    // The value is at the target when nobody could see the difference.
    property real precision: 0.004
    property bool held: false
    property bool ready: false
    property real before: 0
    // Where it was before the last step of the hand, if that was just now.
    property real kept: NaN

    function kick(impulse: real): void {
        velocity += impulse;
        start();
    }

    function jump(to: real): void {
        value = to;
        velocity = 0;
        if (value !== target)
            start();
    }

    function follow(): void {
        if (!isNaN(target)) {
            kept = value;
            value = target;
            Qt.callLater(settled);
        }
        start();
    }

    function settled(): void {
        kept = NaN;
    }

    Component.onCompleted: {
        value = isNaN(target) ? 0 : target;
        before = value;
        velocity = 0;
        stop();
        ready = true;
    }
    onTargetChanged: {
        // A share of something that has no size yet.
        if (!ready || isNaN(target))
            return;
        if (held)
            follow();
        else
            start();
    }
    onHeldChanged: {
        if (!ready)
            return;
        if (held) {
            velocity = 0;
            follow();
            before = value;
        } else {
            // The target of the hand and the hold go together, and the target may be the first.
            // It is already the place to go to, not the last place of the hand.
            if (!isNaN(kept))
                value = kept;
            kept = NaN;
            start();
        }
    }
    onTriggered: {
        if (held) {
            // Smoothed, because the pointer does not move evenly.
            velocity += ((value - before) / Math.max(0.001, frameTime) - velocity) * 0.4;
            before = value;
            if (Math.abs(velocity) < precision * 10) {
                velocity = 0;
                stop();
            }
            return;
        }
        // A slow machine draws fewer frames, and the spring keeps its time over them. Only a frame
        // that came very late does not throw it forward: it waits instead of jumping.
        const time = Math.min(1 / 24, frameTime);
        const steps = Math.max(4, Math.ceil(time * 240));
        const step = time / steps;
        const to = target, k = stiffness, c = damping, near = precision;
        let v = value, s = velocity;
        for (let i = 0; i < steps; i++) {
            s += ((to - v) * k - s * c) * step;
            v += s * step;
        }
        if (Math.abs(s) < near * 10 && Math.abs(to - v) < near) {
            velocity = 0;
            value = target;
            stop();
            return;
        }
        velocity = s;
        value = v;
    }
}
