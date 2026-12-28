package chili.link;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.VelocityTracker;
import android.view.View;
import android.widget.FrameLayout;

/** A plate that is pulled away to the side. */
@SuppressLint("ViewConstructor")
final class Swipe extends FrameLayout {
    private final Look look;
    private final View plate;
    private final Runnable gone;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final VelocityTracker speed = VelocityTracker.obtain();
    private float downX;
    private float downY;
    private boolean ripe;

    Swipe(Context context, Look look, View plate, Runnable gone) {
        super(context);
        this.look = look;
        this.plate = plate;
        this.gone = gone;
        addView(plate);
        paint.setTypeface(look.icons());
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setTextSize(look.dp(24));
        setWillNotDraw(false);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float way = plate.getTranslationX();
        if (way != 0) {
            float full = Math.min(1, Math.abs(way) / (getWidth() * 0.35f));
            paint.setColor(Live.mix(look.low, look.error, full));
            float x = way > 0 ? look.dp(30) : getWidth() - look.dp(30);
            canvas.save();
            canvas.scale(0.7f + 0.5f * full, 0.7f + 0.5f * full, x, getHeight() / 2f);
            canvas.drawText("delete", x, getHeight() / 2f - (paint.ascent() + paint.descent()) / 2, paint);
            canvas.restore();
        }
    }

    @Override
    public boolean onInterceptTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            downX = event.getX();
            downY = event.getY();
            ripe = false;
            speed.clear();
        }
        speed.addMovement(event);
        float x = Math.abs(event.getX() - downX);
        boolean ours = event.getActionMasked() == MotionEvent.ACTION_MOVE && x > look.dp(10) && x > 1.5f * Math.abs(event.getY() - downY);
        if (ours) {
            getParent().requestDisallowInterceptTouchEvent(true);
        }
        return ours;
    }

    @Override
    @SuppressLint("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        speed.addMovement(event);
        float way = event.getX() - downX;
        int action = event.getActionMasked();
        if (action == MotionEvent.ACTION_MOVE) {
            plate.setTranslationX(way);
            boolean now = Math.abs(way) > getWidth() * 0.35f;
            if (now != ripe) {
                ripe = now;
                performHapticFeedback(now ? HapticFeedbackConstants.GESTURE_START : HapticFeedbackConstants.CLOCK_TICK);
            }
            invalidate();
        } else if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
            speed.computeCurrentVelocity(1000);
            boolean thrown = Math.abs(speed.getXVelocity()) > look.dp(900) && Math.signum(speed.getXVelocity()) == Math.signum(way);
            if (action == MotionEvent.ACTION_UP && (ripe || thrown && Math.abs(way) > look.dp(40))) {
                plate.animate().translationX(Math.signum(way) * getWidth()).alpha(0).setDuration(160).withEndAction(gone).start();
            } else {
                plate.animate().translationX(0).setDuration(320).setInterpolator(new android.view.animation.OvershootInterpolator(1.6f)).setUpdateListener(frame -> invalidate()).start();
            }
        }
        return true;
    }
}
