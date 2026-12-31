package chili.link;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.MotionEvent;
import android.widget.Toast;

import java.util.function.Consumer;

/** A key that sinks under the finger. What cannot be taken back has to be held until it is full. */
final class Key extends Live {
    private static final float HOLD = 0.7f;

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Spring sink = new Spring(0, 900, 28, 0.005f);
    private final Spring lit = new Spring(0, 380, 26, 0.005f);
    private final Runnable action;
    private String face;
    private String caption = "";
    /** Written beside the icon. */
    private String word = "";
    /** Without a face of its own: it does not ask for the eye. */
    private boolean quiet;
    private boolean letters;
    private boolean holds;
    private boolean down;
    private float full;
    private int tone;
    private int ink;
    private Consumer<Boolean> presses;

    Key(Context context, Look look, String icon, String meaning, Runnable action) {
        super(context, look);
        this.action = action;
        face = icon;
        tone = look.accent;
        ink = look.text;
        paint.setTextAlign(Paint.Align.CENTER);
        setContentDescription(meaning);
        setClickable(true);
        setFocusable(true);
        setDefaultFocusHighlightEnabled(false);
    }

    /** With letters on it instead of an icon. */
    Key letters() {
        letters = true;
        return this;
    }

    Key word(String word) {
        this.word = word;
        invalidate();
        return this;
    }

    Key quiet() {
        quiet = true;
        return this;
    }

    /** The colour of its icon, also when it is not lit. */
    Key ink(int ink) {
        this.ink = ink;
        invalidate();
        return this;
    }

    Key caption(String caption) {
        if (!this.caption.equals(caption)) {
            this.caption = caption;
            requestLayout();
            invalidate();
        }
        return this;
    }

    Key holds() {
        holds = true;
        tone = look.error;
        return this;
    }

    /** Told when it goes down and up again. */
    Key presses(Consumer<Boolean> presses) {
        this.presses = presses;
        return this;
    }

    Key icon(String icon) {
        if (!face.equals(icon)) {
            face = icon;
            sink.kick(6);
            wake();
        }
        return this;
    }

    Key lit(boolean on) {
        return lit(on, tone);
    }

    Key lit(boolean on, int tone) {
        this.tone = tone;
        lit.to(on ? 1 : 0);
        setSelected(on);
        wake();
        return this;
    }

    /** It asks to be touched. */
    void nudge() {
        sink.kick(14);
        wake();
    }

    private int foot() {
        return caption.isEmpty() ? 0 : look.dp(18);
    }

    @Override
    protected void onMeasure(int width, int height) {
        int wide = MeasureSpec.getMode(width) == MeasureSpec.EXACTLY ? MeasureSpec.getSize(width) : look.dp(48);
        setMeasuredDimension(wide, MeasureSpec.getMode(height) == MeasureSpec.EXACTLY ? MeasureSpec.getSize(height) : look.dp(50) + foot());
    }

    @Override
    boolean step(float time) {
        sink.to(down ? 1 : 0);
        boolean fills = holds && down;
        float before = full;
        full = fills ? full + time / HOLD : Math.max(0, full - time * 5);
        if (fills && full >= 1) {
            down = false;
            full = 0;
            agree();
            post(action);
        }
        return sink.step(time) | lit.step(time) | fills | full != before;
    }

    @Override
    void paint(Canvas canvas) {
        float deep = look.dp(3);
        float line = Math.max(1, look.dp(1));
        float round = look.dp(10);
        float left = line;
        float right = getWidth() - line;
        float bottom = getHeight() - foot() - line;
        float way = sink.value * deep;
        float middle = getWidth() / 2f;
        if (quiet) {
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(look.plate & 0xffffff | Math.round(255 * Math.min(1, Math.max(0, sink.value))) << 24);
            canvas.drawRoundRect(left, line, right, bottom, round, round, paint);
            write(canvas, look.dull, look.dp(26), (line + bottom) / 2);
            return;
        }
        // Its side is seen under it until it is down.
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(mix(look.low, tone, lit.value * 0.55f));
        canvas.drawRoundRect(left, line + deep, right, bottom, round, round, paint);
        float top = line + way;
        float base = bottom - deep + way;
        paint.setColor(mix(look.surface, tone, lit.value));
        canvas.drawRoundRect(left, top, right, base, round, round, paint);
        if (full > 0) {
            canvas.save();
            canvas.clipRect(left, base - (base - top) * Math.min(1, full), right, base);
            paint.setColor(tone);
            canvas.drawRoundRect(left, top, right, base, round, round, paint);
            canvas.restore();
        }
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(line);
        paint.setColor(isFocused() && !isInTouchMode() ? look.text : mix(mix(look.edge, look.text, sink.value * 0.8f), tone, lit.value));
        canvas.drawRoundRect(left, top, right, base, round, round, paint);
        paint.setStyle(Paint.Style.FILL);
        int face = mix(isEnabled() ? ink : look.dull, look.surface, Math.max(lit.value, full > 0.55f ? 1 : 0));
        if (word.isEmpty()) {
            paint.setTypeface(letters ? look.mono() : look.icons());
            paint.setTextSize(look.dp(letters ? 14 : 24));
            paint.setColor(face);
            canvas.drawText(this.face, middle, (top + base) / 2 - (paint.ascent() + paint.descent()) / 2, paint);
        } else {
            write(canvas, face, look.dp(30), (top + base) / 2);
        }
        if (!caption.isEmpty()) {
            paint.setTypeface(look.mono());
            paint.setTextSize(look.dp(11));
            paint.setColor(look.dull);
            canvas.drawText(caption, middle, getHeight() - look.dp(4), paint);
        }
    }

    /** The icon and the word beside it. */
    private void write(Canvas canvas, int tone, float x, float y) {
        paint.setTypeface(look.icons());
        paint.setTextSize(look.dp(24));
        paint.setColor(tone);
        canvas.drawText(face, x, y - (paint.ascent() + paint.descent()) / 2, paint);
        paint.setTypeface(look.mono());
        paint.setTextSize(look.dp(15));
        paint.setColor(quiet ? look.dull : mix(look.text, look.surface, lit.value));
        paint.setTextAlign(Paint.Align.LEFT);
        canvas.drawText(word, x + look.dp(quiet ? 26 : 22), y - (paint.ascent() + paint.descent()) / 2, paint);
        paint.setTextAlign(Paint.Align.CENTER);
    }

    @Override
    @SuppressWarnings("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        boolean over = event.getX() >= -look.dp(8) && event.getX() < getWidth() + look.dp(8) && event.getY() >= -look.dp(8) && event.getY() < getHeight() + look.dp(8);
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN -> {
                down = true;
                thud();
                if (holds) {
                    claim(true);
                }
                if (presses != null) {
                    presses.accept(true);
                }
            }
            case MotionEvent.ACTION_MOVE -> down &= over || presses != null;
            case MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                boolean was = down && event.getActionMasked() == MotionEvent.ACTION_UP;
                down = false;
                if (presses != null) {
                    presses.accept(false);
                } else if (was && holds) {
                    if (full < 0.6f) {
                        Toast.makeText(getContext(), "Hold it", Toast.LENGTH_SHORT).show();
                    }
                } else if (was) {
                    // It is seen to go down also when the touch was short.
                    sink.kick(8);
                    performClick();
                }
            }
            default -> { }
        }
        wake();
        return true;
    }

    @Override
    public boolean performClick() {
        super.performClick();
        action.run();
        return true;
    }
}
