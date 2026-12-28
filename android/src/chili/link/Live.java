package chili.link;

import android.animation.ValueAnimator;
import android.content.Context;
import android.graphics.Canvas;
import android.os.Build;
import android.os.SystemClock;
import android.os.VibrationAttributes;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.view.HapticFeedbackConstants;
import android.view.View;
import android.view.animation.AnimationUtils;

/** A view that draws itself again while something in it moves, and answers the finger with a click. */
abstract class Live extends View {
    /** The motor needs so long between two teeth, or they melt into a buzz. */
    private static final long APART = 24;
    private static Vibrator motor;
    private static long felt;
    protected final Look look;
    private long past;

    Live(Context context, Look look) {
        super(context);
        this.look = look;
    }

    /** Moves what is inside by so many seconds; returns whether it still moves. */
    abstract boolean step(float time);

    abstract void paint(Canvas canvas);

    void wake() {
        if (past == 0) {
            past = AnimationUtils.currentAnimationTimeMillis();
        }
        postInvalidateOnAnimation();
    }

    @Override
    protected final void onDraw(Canvas canvas) {
        long now = AnimationUtils.currentAnimationTimeMillis();
        float time = past == 0 ? 0 : Math.min(0.05f, (now - past) / 1000f);
        // Without animations everything is at its place at once.
        boolean moves = step(ValueAnimator.areAnimatorsEnabled() || past == 0 ? time : 3);
        paint(canvas);
        past = moves ? now : 0;
        if (moves) {
            postInvalidateOnAnimation();
        }
    }

    /** One tooth of a wheel. */
    void tick() {
        performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK);
    }

    /** One of the small teeth between two positions: they come fast after each other, as in a real wheel. */
    void grain() {
        long now = SystemClock.uptimeMillis();
        if (now - felt >= APART) {
            felt = now;
            shake(VibrationEffect.EFFECT_TICK, HapticFeedbackConstants.CLOCK_TICK);
        }
    }

    /** A position falls into its place; the small teeth after it wait until it was felt. */
    void notch() {
        felt = SystemClock.uptimeMillis() + APART;
        shake(VibrationEffect.EFFECT_CLICK, HapticFeedbackConstants.VIRTUAL_KEY);
    }

    /** Straight to the motor, as not every phone has something for the names of the system. Whoever turned off the touch vibration feels nothing. */
    private void shake(int effect, int name) {
        if (Build.VERSION.SDK_INT < 33) {
            performHapticFeedback(name);
            return;
        }
        if (motor == null) {
            motor = getContext().getApplicationContext().getSystemService(VibratorManager.class).getDefaultVibrator();
        }
        motor.vibrate(VibrationEffect.createPredefined(effect), VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH));
    }

    void thud() {
        performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
    }

    void agree() {
        performHapticFeedback(HapticFeedbackConstants.CONFIRM);
    }

    /** The finger is for this view, and not for the page under it. */
    void claim(boolean ours) {
        if (getParent() != null) {
            getParent().requestDisallowInterceptTouchEvent(ours);
        }
    }

    static int mix(int from, int to, float part) {
        float p = Math.max(0, Math.min(1, part));
        int all = 0;
        for (int shift = 0; shift < 32; shift += 8) {
            float a = from >>> shift & 0xff;
            float b = to >>> shift & 0xff;
            all |= Math.round(a + (b - a) * p) << shift;
        }
        return all;
    }

    static float between(float from, float to, float part) {
        return from + (to - from) * part;
    }
}
