import QtQuick

// A value on a spring. It follows the target, and keeps its speed when the target moves.
FrameAnimation {
    id: root

    property real target: 0
    property real value: 0
    property real velocity: 0
    property real stiffness: 190
    property real damping: 17
    // The value is at the target when nobody could see the difference.
    property real precision: 0.004
    property bool ready: false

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

    Component.onCompleted: {
        value = isNaN(target) ? 0 : target;
        velocity = 0;
        stop();
        ready = true;
    }
    onTargetChanged: {
        // A share of something that has no size yet.
        if (ready && !isNaN(target))
            start();
    }
    onTriggered: {
        const step = Math.min(0.034, frameTime) / 4;
        let v = value, s = velocity;
        for (let i = 0; i < 4; i++) {
            s += ((target - v) * stiffness - s * damping) * step;
            v += s * step;
        }
        if (Math.abs(s) < precision * 10 && Math.abs(target - v) < precision) {
            velocity = 0;
            value = target;
            stop();
            return;
        }
        velocity = s;
        value = v;
    }
}
