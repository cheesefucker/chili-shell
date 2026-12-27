package chili.link;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Insets;
import android.graphics.Paint;
import android.os.Bundle;
import android.text.InputType;
import android.util.DisplayMetrics;
import android.view.HapticFeedbackConstants;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.DataInputStream;
import java.io.IOException;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The phone is a touchpad of the computer: it tells where the fingers are, as the kernel tells it of
 * a real one, so the computer has its own speed, scrolling, taps and gestures for them. Letters of the
 * keyboard go as letters over the line.
 */
public final class PadActivity extends Activity {
    // From linux/input-event-codes.h.
    private static final int KEY = 1;
    private static final int AXIS = 3;
    private static final int BTN_LEFT = 0x110;
    private static final int BTN_RIGHT = 0x111;
    private static final int BTN_TOUCH = 0x14a;
    /** By the number of fingers. */
    private static final int[] TOOLS = {0, 0x145, 0x14d, 0x14e, 0x14f, 0x148};
    private static final int SLOT = 0x2f;
    private static final int ACROSS = 0x35;
    private static final int DOWN = 0x36;
    private static final int TRACK = 0x39;
    private static final int FINGERS = 5;

    /** While nothing is told the computer has to hear that the phone is there. */
    private static final long AWAKE = 80;
    private static final int LOST = 3_000;

    private final LinkedBlockingQueue<byte[]> moves = new LinkedBlockingQueue<>();
    private final Map<String, TextView> held = new LinkedHashMap<>();
    private Core core;
    private Look look;
    private Lane lane;
    private Pad pad;
    private TextView state;
    private Thread line;
    private volatile Socket socket;
    private volatile boolean ready;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        core = Core.get(this);
        look = new Look(this);
        lane = core.lane(getIntent().getStringExtra("to"));
        if (lane == null) {
            finish();
            return;
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        getWindow().setDecorFitsSystemWindows(false);

        LinearLayout all = look.column();
        all.setBackgroundColor(look.surface);
        state = look.line("", 13, look.dull);
        TextView name = look.line(lane.friend.name.toUpperCase(java.util.Locale.ROOT), 16, look.text);
        LinearLayout names = look.column();
        names.addView(name);
        names.addView(state);
        LinearLayout head = look.row(look.key("arrow_back", "Back", this::finish));
        head.addView(names, Look.rest());
        pad = new Pad(this);
        head.addView(look.key("keyboard", "Keyboard", () -> {
            pad.requestFocus();
            WindowInsets now = pad.getRootWindowInsets();
            if (now != null && now.isVisible(WindowInsets.Type.ime())) {
                pad.getWindowInsetsController().hide(WindowInsets.Type.ime());
            } else {
                getSystemService(InputMethodManager.class).showSoftInput(pad, 0);
            }
        }));
        all.addView(head);

        pad.setBackground(look.box(look.plate, look.edge));
        LinearLayout.LayoutParams place = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1);
        place.topMargin = look.dp(8);
        all.addView(pad, place);
        all.addView(look.even(click("Left", BTN_LEFT), click("Right", BTN_RIGHT)), look.wide(8));
        all.addView(look.even(press("Esc", "Escape"), press("Tab", "Tab"), modifier("Ctrl"), modifier("Alt"), modifier("Super")), look.wide(8));
        all.addView(look.even(press("←", "Left"), press("↓", "Down"), press("↑", "Up"), press("→", "Right"), press("Del", "Delete")), look.wide(8));

        int side = look.dp(10);
        all.setOnApplyWindowInsetsListener((view, insets) -> {
            Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            view.setPadding(side + bars.left, side + bars.top, side + bars.right, side + bars.bottom);
            return WindowInsets.CONSUMED;
        });
        setContentView(all);
        pad.requestFocus();
    }

    @Override
    protected void onStart() {
        super.onStart();
        // The size of the glass has to be known first.
        pad.post(this::connect);
    }

    @Override
    protected void onStop() {
        super.onStop();
        ready = false;
        if (line != null) {
            line.interrupt();
            line = null;
        }
        Lane.close(socket);
    }

    private void tell(String text) {
        runOnUiThread(() -> state.setText(text));
    }

    // The line of the hands. The same as link/steer.rs of the shell.

    /** What the touchpad can do. The glass is that of the whole phone, as the keyboard takes a part of the pad. */
    private JSONArray shapes() {
        DisplayMetrics glass = getResources().getDisplayMetrics();
        int wide = pad.wide();
        int tall = pad.tall();
        int across = Math.round(glass.xdpi / 25.4f);
        int down = Math.round(glass.ydpi / 25.4f);
        JSONArray axes = new JSONArray()
            .put(axis(0, wide, across))
            .put(axis(1, tall, down))
            .put(axis(SLOT, FINGERS - 1, 0))
            .put(axis(ACROSS, wide, across))
            .put(axis(DOWN, tall, down))
            .put(axis(TRACK, 0xffff, 0));
        JSONArray keys = new JSONArray().put(BTN_LEFT).put(BTN_RIGHT).put(BTN_TOUCH);
        for (int i = 1; i < TOOLS.length; i++) {
            keys.put(TOOLS[i]);
        }
        // A device that is made by a program, and points.
        JSONObject shape = Wire.of(
            "name", "Phone touchpad",
            "id", new JSONArray().put(6).put(0x4348).put(1).put(1),
            "keys", keys,
            "ways", new JSONArray(),
            "axes", axes,
            "marks", new JSONArray().put(0),
            "notes", new JSONArray());
        return new JSONArray().put(shape);
    }

    private static JSONArray axis(int code, int most, int resolution) {
        return new JSONArray().put(code).put(new JSONArray().put(0).put(most).put(0).put(0).put(resolution));
    }

    private void connect() {
        if (line != null || isFinishing()) {
            return;
        }
        tell("Calling it...");
        pad.begin();
        JSONObject hello = Wire.of("hello", "hands", "version", Wire.VERSION, "token", lane.friend.token, "shapes", shapes(), "tablet", false, "part", JSONObject.NULL);
        Thread thread = new Thread(() -> {
            String end = "It has let the phone go";
            while (line == Thread.currentThread() || line == null) {
                try (Socket hands = Wire.reach(lane.friend.address, hello)) {
                    socket = hands;
                    Wire.expect(hands, "ready");
                    hands.setSoTimeout(LOST);
                    moves.clear();
                    ready = true;
                    tell("Touchpad");
                    follow(hands);
                } catch (InterruptedException error) {
                    return;
                } catch (IOException error) {
                    end = String.valueOf(error.getMessage());
                } finally {
                    ready = false;
                }
                if (line != Thread.currentThread()) {
                    return;
                }
                tell(end);
                try {
                    Thread.sleep(2_000);
                } catch (InterruptedException error) {
                    return;
                }
            }
        }, "hands");
        thread.setDaemon(true);
        line = thread;
        thread.start();
    }

    private void follow(Socket hands) throws IOException, InterruptedException {
        Thread beats = new Thread(() -> {
            try {
                DataInputStream in = new DataInputStream(hands.getInputStream());
                // Anything but a beat sends the hands home.
                while (Float.isNaN(in.readFloat())) {
                    continue;
                }
            } catch (IOException error) {
                // The line is lost, and is closed below.
            }
            Lane.close(hands);
        }, "beats");
        beats.setDaemon(true);
        beats.start();
        while (true) {
            byte[] next = moves.poll(AWAKE, TimeUnit.MILLISECONDS);
            hands.getOutputStream().write(next == null ? new byte[3] : next);
        }
    }

    /** Events of one moment: the kind, the code and the value of each. */
    private void play(List<int[]> events) {
        if (!ready || events.isEmpty()) {
            return;
        }
        ByteBuffer bytes = ByteBuffer.allocate(3 + events.size() * 8);
        bytes.put((byte) 0).putShort((short) events.size());
        for (int[] event : events) {
            bytes.putShort((short) event[0]).putShort((short) event[1]).putInt(event[2]);
        }
        moves.offer(bytes.array());
    }

    @SuppressLint("ClickableViewAccessibility")
    private TextView click(String words, int button) {
        TextView view = look.button(words, () -> { });
        view.setOnTouchListener((v, event) -> {
            int action = event.getActionMasked();
            if (action == MotionEvent.ACTION_DOWN) {
                v.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                v.setPressed(true);
                play(List.of(new int[] {KEY, button, 1}));
            } else if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
                v.setPressed(false);
                play(List.of(new int[] {KEY, button, 0}));
            }
            return true;
        });
        return view;
    }

    // The keys.

    private TextView press(String words, String key) {
        TextView view = look.button(words, () -> type(List.of(key)));
        view.setPadding(0, 0, 0, 0);
        return view;
    }

    /** It is held for the next key. */
    private TextView modifier(String words) {
        String name = words.toLowerCase(java.util.Locale.ROOT);
        TextView[] view = new TextView[1];
        view[0] = look.button(words, () -> {
            boolean on = held.remove(name) == null;
            if (on) {
                held.put(name, view[0]);
            }
            look.burn(view[0], on);
        });
        view[0].setPadding(0, 0, 0, 0);
        return view[0];
    }

    private void type(List<String> keys) {
        if (keys.isEmpty()) {
            return;
        }
        JSONArray all = new JSONArray();
        for (String key : keys) {
            all.put(Wire.of("key", key, "action", "tap", "mods", new JSONArray(held.keySet())));
            for (TextView view : held.values()) {
                look.burn(view, false);
            }
            held.clear();
        }
        if (!lane.say(Wire.of("word", "keys", "keys", all))) {
            // The line may have been made anew.
            Lane now = core.lane(lane.friend.address);
            if (now != null) {
                lane = now;
                lane.say(Wire.of("word", "keys", "keys", all));
            }
        }
    }

    private static List<String> letters(String text) {
        List<String> keys = new ArrayList<>();
        text.codePoints().forEach(point -> keys.add(point == '\n' ? "Return" : point == '\t' ? "Tab" : new String(Character.toChars(point))));
        return keys;
    }

    /** What the keyboard has shown so far becomes this. */
    private void replace(String old, String text) {
        int same = 0;
        while (same < old.length() && same < text.length() && old.charAt(same) == text.charAt(same)) {
            same++;
        }
        if (same > 0 && Character.isHighSurrogate(old.charAt(same - 1))) {
            same--;
        }
        List<String> keys = new ArrayList<>();
        for (int i = old.codePointCount(same, old.length()); i > 0; i--) {
            keys.add("BackSpace");
        }
        keys.addAll(letters(text.substring(same)));
        type(keys);
    }

    /** The glass for the fingers. */
    private final class Pad extends View {
        private final Paint dots = new Paint(Paint.ANTI_ALIAS_FLAG);
        /** The pointers of Android by their slots, or -1. */
        private final int[] slots = new int[FINGERS];
        private int next;
        private int down;
        private int wide = 1;
        private int tall = 1;

        Pad(Context context) {
            super(context);
            setFocusable(true);
            setFocusableInTouchMode(true);
            dots.setColor(look.edge);
            java.util.Arrays.fill(slots, -1);
        }

        void begin() {
            wide = Math.max(1, getWidth() - 1);
            tall = Math.max(1, getHeight() - 1);
            java.util.Arrays.fill(slots, -1);
            down = 0;
        }

        int wide() {
            return wide;
        }

        int tall() {
            return tall;
        }

        @Override
        protected void onDraw(Canvas canvas) {
            float step = look.dp(24);
            float size = look.dp(1);
            for (float y = step; y < getHeight(); y += step) {
                for (float x = step; x < getWidth(); x += step) {
                    canvas.drawCircle(x, y, size, dots);
                }
            }
        }

        private int slot(int pointer) {
            for (int i = 0; i < FINGERS; i++) {
                if (slots[i] == pointer) {
                    return i;
                }
            }
            return -1;
        }

        @Override
        @SuppressLint("ClickableViewAccessibility")
        public boolean onTouchEvent(MotionEvent event) {
            int action = event.getActionMasked();
            int index = event.getActionIndex();
            List<int[]> events = new ArrayList<>();
            int before = down;
            if (action == MotionEvent.ACTION_DOWN) {
                requestUnbufferedDispatch(event);
            }
            if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_POINTER_DOWN) {
                int slot = slot(-1);
                if (slot >= 0) {
                    slots[slot] = event.getPointerId(index);
                    down++;
                    next = (next + 1) & 0xffff;
                    events.add(new int[] {AXIS, SLOT, slot});
                    events.add(new int[] {AXIS, TRACK, next});
                }
            }
            if (action != MotionEvent.ACTION_CANCEL) {
                for (int i = 0; i < event.getPointerCount(); i++) {
                    int slot = slot(event.getPointerId(i));
                    if (slot < 0) {
                        continue;
                    }
                    int x = Math.max(0, Math.min(wide, Math.round(event.getX(i))));
                    int y = Math.max(0, Math.min(tall, Math.round(event.getY(i))));
                    events.add(new int[] {AXIS, SLOT, slot});
                    events.add(new int[] {AXIS, ACROSS, x});
                    events.add(new int[] {AXIS, DOWN, y});
                    if (i == 0) {
                        events.add(new int[] {AXIS, 0, x});
                        events.add(new int[] {AXIS, 1, y});
                    }
                }
            }
            boolean all = action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL;
            if (all || action == MotionEvent.ACTION_POINTER_UP) {
                for (int slot = 0; slot < FINGERS; slot++) {
                    if (slots[slot] >= 0 && (all || slots[slot] == event.getPointerId(index))) {
                        slots[slot] = -1;
                        down--;
                        events.add(new int[] {AXIS, SLOT, slot});
                        events.add(new int[] {AXIS, TRACK, -1});
                    }
                }
            }
            if (down != before) {
                if (before > 0) {
                    events.add(new int[] {KEY, TOOLS[before], 0});
                }
                if (down > 0) {
                    events.add(new int[] {KEY, TOOLS[down], 1});
                }
                if (before == 0 || down == 0) {
                    events.add(new int[] {KEY, BTN_TOUCH, down > 0 ? 1 : 0});
                }
            }
            play(events);
            return true;
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            // No guesses: every letter goes as it is typed.
            info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD;
            info.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_ACTION_NONE;
            return new Letters(this);
        }
    }

    /** Hears the keyboard, and keeps nothing. */
    private final class Letters extends BaseInputConnection {
        /** Some keyboards change the word until it is done. */
        private String word = "";

        Letters(View view) {
            super(view, false);
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            replace(word, text.toString());
            word = "";
            return true;
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            replace(word, text.toString());
            word = text.toString();
            return true;
        }

        @Override
        public boolean finishComposingText() {
            word = "";
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            List<String> keys = new ArrayList<>();
            for (int i = 0; i < Math.min(before, 200); i++) {
                keys.add("BackSpace");
            }
            type(keys);
            return true;
        }

        @Override
        public boolean performEditorAction(int action) {
            type(List.of("Return"));
            return true;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                keyed(event);
            }
            return true;
        }
    }

    /** Also of a real keyboard. */
    private boolean keyed(KeyEvent event) {
        String key = switch (event.getKeyCode()) {
            case KeyEvent.KEYCODE_DEL -> "BackSpace";
            case KeyEvent.KEYCODE_FORWARD_DEL -> "Delete";
            case KeyEvent.KEYCODE_ENTER -> "Return";
            case KeyEvent.KEYCODE_TAB -> "Tab";
            case KeyEvent.KEYCODE_ESCAPE -> "Escape";
            case KeyEvent.KEYCODE_DPAD_LEFT -> "Left";
            case KeyEvent.KEYCODE_DPAD_RIGHT -> "Right";
            case KeyEvent.KEYCODE_DPAD_UP -> "Up";
            case KeyEvent.KEYCODE_DPAD_DOWN -> "Down";
            default -> event.getUnicodeChar() > 0 ? new String(Character.toChars(event.getUnicodeChar())) : null;
        };
        if (key != null) {
            type(List.of(key));
        }
        return key != null;
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        return code != KeyEvent.KEYCODE_BACK && keyed(event) || super.onKeyDown(code, event);
    }
}
