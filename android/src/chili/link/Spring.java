package chili.link;

/** A value that goes to its place as if on a spring. The same as ui/motion.rs of the shell. */
final class Spring {
    float value;
    private float target;
    private float speed;
    private final float stiffness;
    private final float damping;
    private final float precision;

    Spring(float value, float stiffness, float damping, float precision) {
        this.value = value;
        target = value;
        this.stiffness = stiffness;
        this.damping = damping;
        this.precision = precision;
    }

    Spring to(float target) {
        this.target = target;
        return this;
    }

    float target() {
        return target;
    }

    void jump(float to) {
        value = target = to;
        speed = 0;
    }

    void kick(float impulse) {
        speed += impulse;
    }

    /** Moves it by so many seconds; returns whether it still moves. */
    boolean step(float time) {
        if (speed == 0 && value == target) {
            return false;
        }
        int steps = Math.max(1, (int) Math.ceil(time * 240));
        float step = time / steps;
        for (int i = 0; i < steps; i++) {
            speed += ((target - value) * stiffness - speed * damping) * step;
            value += speed * step;
        }
        if (Math.abs(speed) < precision * 10 && Math.abs(target - value) < precision) {
            jump(target);
            return false;
        }
        return true;
    }
}
