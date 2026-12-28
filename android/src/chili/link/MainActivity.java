package chili.link;

import android.Manifest;
import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.PowerManager;
import android.provider.Settings;
import android.text.InputType;
import android.view.View;
import android.view.WindowInsets;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

import org.json.JSONObject;

/** The calendar, the notes, and the computers: how they are, and what can be done with them. */
public final class MainActivity extends Activity {
    private static final int PICK = 1;
    private static final int PICTURE = 2;
    private static final long LOOK = 3_000;
    /** A second tap has to come in this time. */
    private static final long SURE = 4_000;

    /** What changes in a card without a new one. */
    private record Card(String address, TextView state, LinearLayout health, TextView title, TextView artist, TextView play, View player) {}

    private final Runnable watcher = this::refresh;
    private final Runnable looks = this::look;
    private final Set<String> open = new HashSet<>();
    private final List<Card> cards = new ArrayList<>();
    private Core core;
    private Look look;
    private LinearLayout list;
    private LinearLayout adding;
    private EditText where;
    private TextView failed;
    private TextView power;
    private String shape = "";
    private String sure = "";
    private String picking;
    private boolean calling;
    /** The pages, and which one is seen. */
    private final View[] pages = new View[3];
    private final TextView[] tabs = new TextView[3];
    private DaysPage days;
    private NotesPage notes;
    private int page;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        core = Core.get(this);
        look = new Look(this);
        picking = state == null ? null : state.getString("picking");

        LinearLayout all = look.column();
        int side = look.dp(16);
        all.setPadding(side, side, side, side);

        TextView mark = look.icon("chili", 26, look.accent);
        TextView name = look.line("CHILI LINK", 17, look.text);
        name.setPadding(look.dp(10), 0, 0, 0);
        power = look.button("", () -> {
            core.enable(!core.enabled());
            refresh();
        });
        LinearLayout head = look.row(mark);
        head.addView(name, Look.rest());
        head.addView(power);
        all.addView(head);

        list = look.column();
        all.addView(list, look.wide(8));

        adding = look.column();
        where = new EditText(this);
        where.setHint("Its name in Tailscale");
        where.setTypeface(name.getTypeface());
        where.setTextSize(15);
        where.setTextColor(look.text);
        where.setHintTextColor(look.dull);
        where.setSingleLine(true);
        where.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        where.setImeOptions(EditorInfo.IME_ACTION_GO);
        where.setBackground(look.box(look.surface, look.edge));
        where.setPadding(look.dp(12), 0, look.dp(12), 0);
        where.setMinHeight(look.dp(46));
        where.setOnEditorActionListener((view, action, event) -> {
            pair();
            return true;
        });
        LinearLayout ask = look.row();
        ask.addView(where, Look.rest());
        LinearLayout.LayoutParams beside = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        beside.leftMargin = look.dp(8);
        ask.addView(look.button("Pair", this::pair), beside);
        failed = look.words("", 13, look.dull);
        adding.addView(look.line("ADD A COMPUTER", 13, look.dull));
        adding.addView(ask, look.wide(8));
        adding.addView(failed, look.wide(8));
        all.addView(adding, look.wide(24));

        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(all);
        days = new DaysPage(this, core, look);
        notes = new NotesPage(this, core, look);
        pages[0] = days.view;
        pages[1] = notes.view;
        pages[2] = scroll;
        FrameLayout middle = new FrameLayout(this);
        for (View each : pages) {
            middle.addView(each);
        }
        tabs[0] = tab(0, "calendar_month", "Calendar");
        tabs[1] = tab(1, "edit_note", "Notes");
        tabs[2] = tab(2, "computer", "Computers");
        LinearLayout foot = look.even(tabs);
        foot.setPadding(look.dp(16), look.dp(8), look.dp(16), look.dp(8));
        LinearLayout whole = look.column();
        whole.addView(middle, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1));
        whole.addView(foot);
        whole.setOnApplyWindowInsetsListener((view, insets) -> {
            Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return WindowInsets.CONSUMED;
        });
        getWindow().setDecorFitsSystemWindows(false);
        setContentView(whole);
        turn(state != null ? state.getInt("page") : getPreferences(MODE_PRIVATE).getInt("page", core.lanes().isEmpty() ? 2 : 0));
        follow(getIntent());

        if (core.enabled()) {
            LinkService.start(this);
        }
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 0);
        }
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putString("picking", picking);
        state.putInt("page", page);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        follow(intent);
    }

    /** A reminder and the widget open their day. */
    private void follow(Intent intent) {
        String day = intent.getStringExtra("day");
        if (day != null) {
            days.show(java.time.LocalDate.parse(day));
            turn(0);
            intent.removeExtra("day");
        }
    }

    private TextView tab(int number, String icon, String meaning) {
        TextView tab = look.key(icon, meaning, () -> turn(number));
        tab.setTooltipText(meaning);
        return tab;
    }

    private void turn(int to) {
        page = to;
        getPreferences(MODE_PRIVATE).edit().putInt("page", to).apply();
        for (int i = 0; i < pages.length; i++) {
            pages[i].setVisibility(i == to ? View.VISIBLE : View.GONE);
            tabs[i].setTextColor(i == to ? look.accent : look.dull);
            tabs[i].setSelected(i == to);
        }
        getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(pages[to].getWindowToken(), 0);
        refresh();
    }

    @Override
    protected void onResume() {
        super.onResume();
        core.seen = true;
        core.watch(watcher);
        core.wake();
        shape = "";
        refresh();
        look();
    }

    @Override
    protected void onPause() {
        super.onPause();
        core.seen = false;
        core.unwatch(watcher);
        core.main.removeCallbacks(looks);
    }

    private void look() {
        for (Lane lane : core.online()) {
            lane.say(Wire.of("word", "look"));
        }
        core.main.removeCallbacks(looks);
        core.main.postDelayed(looks, LOOK);
    }

    private void pair() {
        String text = where.getText().toString().trim();
        if (text.isEmpty() || calling) {
            return;
        }
        if (!core.enabled()) {
            failed.setText("Turn the link on first");
            return;
        }
        calling = true;
        failed.setText("Calling it...");
        core.pair(text, why -> {
            calling = false;
            failed.setText(why == null ? "" : why);
            if (why == null) {
                where.setText("");
            }
        });
    }

    // The list. It is made anew only when there is something else in it, so that a tap is not lost.

    private void refresh() {
        days.refresh();
        notes.refresh();
        Core.Pairing pairing = core.pairing;
        List<Lane> lanes = core.lanes();
        boolean rests = getSystemService(PowerManager.class).isIgnoringBatteryOptimizations(getPackageName());
        StringBuilder now = new StringBuilder().append(core.enabled()).append(core.trouble).append(rests).append(sure).append(open);
        if (pairing != null) {
            now.append(pairing.code).append(pairing.agreed);
        }
        for (Lane lane : lanes) {
            now.append('|').append(lane.friend.address).append(lane.friend.token).append(lane.online).append(lane.friend.rights());
        }
        if (!shape.contentEquals(now)) {
            shape = now.toString();
            power.setText(core.enabled() ? "ON" : "OFF");
            look.burn(power, core.enabled());
            list.removeAllViews();
            cards.clear();
            if (core.enabled() && !core.trouble.isEmpty()) {
                list.addView(look.words(core.trouble, 14, look.error), look.wide(12));
            }
            if (pairing != null) {
                list.addView(pairing(pairing), look.wide(12));
            }
            for (Lane lane : lanes) {
                list.addView(card(lane), look.wide(12));
            }
            if (lanes.isEmpty() && pairing == null) {
                String help = "Press Pair at this phone in the settings of chili-shell, on the page Devices, or type the name of the computer here. Both need Tailscale with the same account.";
                list.addView(look.words(help, 14, look.dull), look.wide(16));
            }
            if (!rests && !lanes.isEmpty()) {
                list.addView(look.button("Let it work in the background", this::unleash), look.wide(12));
            }
            adding.setVisibility(pairing == null ? View.VISIBLE : View.GONE);
        }
        for (Card card : cards) {
            Lane lane = core.lane(card.address);
            if (lane != null) {
                fill(card, lane);
            }
        }
    }

    private void unleash() {
        startActivity(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:" + getPackageName())));
    }

    private LinearLayout plate() {
        LinearLayout plate = look.column();
        int room = look.dp(14);
        plate.setPadding(room, room, room, room);
        plate.setBackground(look.box(look.plate, look.edge));
        return plate;
    }

    private View pairing(Core.Pairing pairing) {
        LinearLayout plate = plate();
        plate.addView(look.line("Pair with " + pairing.name, 15, look.text));
        plate.addView(look.words(pairing.agreed ? "Agree on the computer too" : "Is the same code on both screens?", 13, look.dull), look.wide(4));
        plate.addView(look.line(pairing.code, 40, look.accent), look.wide(8));
        if (!pairing.agreed) {
            TextView yes = look.button("Same", () -> pairing.decide(true));
            look.burn(yes, true);
            plate.addView(look.even(yes, look.button("No", () -> pairing.decide(false))), look.wide(8));
        }
        return plate;
    }

    private View card(Lane lane) {
        Friend friend = lane.friend;
        LinearLayout plate = plate();
        TextView state = look.line("", 13, look.dull);
        LinearLayout names = look.column();
        names.setPadding(look.dp(12), 0, 0, 0);
        names.addView(look.line(friend.name.toUpperCase(java.util.Locale.ROOT), 16, lane.online ? look.text : look.dull));
        names.addView(state);
        boolean more = open.contains(friend.address);
        LinearLayout head = look.row(look.icon("computer", 28, lane.online ? look.accent : look.dull));
        head.addView(names, Look.rest());
        head.addView(look.key(more ? "expand_less" : "expand_more", "What it may do", () -> {
            if (!open.remove(friend.address)) {
                open.add(friend.address);
            }
            refresh();
        }));
        plate.addView(head);

        LinearLayout health = look.column();
        plate.addView(health);
        TextView title = look.line("", 14, look.text);
        TextView artist = look.line("", 13, look.dull);
        LinearLayout song = look.column();
        song.addView(title);
        song.addView(artist);
        TextView play = look.key("pause", "Play or pause", () -> act(friend, "play"));
        LinearLayout player = look.row();
        player.addView(song, Look.rest());
        player.addView(look.key("skip_previous", "Previous", () -> act(friend, "previous")));
        player.addView(play);
        player.addView(look.key("skip_next", "Next", () -> act(friend, "next")));
        player.setVisibility(View.GONE);
        plate.addView(player, look.wide(10));

        if (lane.online) {
            plate.addView(look.even(
                look.button("Touchpad", () -> startActivity(new Intent(this, PadActivity.class).putExtra("to", friend.address))),
                look.button("Send a file", () -> pick(friend))), look.wide(12));
            plate.addView(look.even(
                look.button("Clipboard", () -> startActivity(new Intent(this, SendActivity.class).setAction(SendActivity.CLIPBOARD).putExtra("to", friend.address))),
                look.button("Copy a picture", () -> pickPicture(friend))), look.wide(8));
            plate.addView(look.even(
                look.button("Lock", () -> act(friend, "lock")),
                risky("Sleep", friend, () -> act(friend, "sleep"))), look.wide(8));
        }
        if (more) {
            for (String[] right : Friend.RIGHTS) {
                boolean on = friend.may(right[0]);
                TextView words = look.words(right[1], 14, on ? look.text : look.dull);
                LinearLayout row = look.row();
                row.addView(words, Look.rest());
                row.addView(look.icon(on ? "check_box" : "check_box_outline_blank", 24, on ? look.accent : look.dull));
                row.setMinimumHeight(look.dp(46));
                row.setContentDescription(right[1] + (on ? ", on" : ", off"));
                row.setBackground(look.touched(null));
                row.setOnClickListener(view -> core.allow(friend, right[0], !on));
                plate.addView(row, look.wide(plate.getChildCount() == 0 ? 0 : 2));
            }
            plate.addView(risky("Forget", friend, () -> core.forget(friend)), look.wide(8));
        }
        cards.add(new Card(friend.address, state, health, title, artist, play, player));
        return plate;
    }

    /** A button that wants a second tap. */
    private TextView risky(String words, Friend friend, Runnable action) {
        String key = words + friend.address;
        boolean ready = sure.equals(key);
        TextView button = look.button(ready ? "Sure?" : words, () -> {
            if (sure.equals(key)) {
                sure = "";
                action.run();
            } else {
                sure = key;
                core.main.postDelayed(() -> {
                    if (sure.equals(key)) {
                        sure = "";
                        refresh();
                    }
                }, SURE);
            }
            refresh();
        });
        if (ready) {
            button.setTextColor(look.error);
        }
        return button;
    }

    private void act(Friend friend, String act) {
        Lane lane = core.lane(friend.address);
        if (lane != null) {
            lane.say(Wire.of("word", "act", "act", act));
            // What it did is seen sooner.
            core.main.removeCallbacks(looks);
            core.main.postDelayed(looks, 400);
        }
    }

    private void fill(Card card, Lane lane) {
        JSONObject health = lane.health;
        String state;
        if (!core.enabled()) {
            state = "Turned off";
        } else if (lane.online) {
            state = "Connected" + (lane.ping > 0 ? ", " + lane.ping + " ms" : "") + (health != null && health.optBoolean("locked") ? ", locked" : "");
        } else {
            state = lane.trouble.isEmpty() ? "Calling it..." : lane.trouble;
        }
        card.state.setText(state);
        card.health.removeAllViews();
        String title = health == null ? "" : health.optString("title");
        card.player.setVisibility(title.isEmpty() ? View.GONE : View.VISIBLE);
        if (health == null) {
            return;
        }
        card.title.setText(title);
        card.artist.setText(health.optString("artist"));
        card.play.setText(health.optBoolean("playing") ? "pause" : "play_arrow");
        List<View> cells = new ArrayList<>();
        cells.add(cell(health.isNull("temperature") ? "CPU" : "CPU " + health.optInt("temperature") + "°", health.optInt("cpu"), health.optInt("cpu") > 90, ""));
        cells.add(cell("Memory", health.optInt("memory"), health.optInt("memory") > 90, ""));
        if (!health.isNull("gpu")) {
            cells.add(cell("GPU", health.optInt("gpu"), health.optInt("gpu") > 90, ""));
        }
        if (!health.isNull("battery")) {
            boolean charging = health.optBoolean("charging");
            cells.add(cell("Battery", health.optInt("battery"), health.optInt("battery") < 15 && !charging, charging ? "+" : ""));
        }
        card.health.addView(look.even(cells.toArray(new View[0])), look.wide(12));
    }

    private View cell(String name, int percent, boolean bad, String more) {
        LinearLayout cell = look.column();
        cell.addView(look.line(name, 12, look.dull));
        cell.addView(look.line(percent + "%" + more, 18, bad ? look.error : look.text));
        LinearLayout meter = new LinearLayout(this);
        View full = new View(this);
        full.setBackgroundColor(bad ? look.error : look.accent);
        View rest = new View(this);
        rest.setBackgroundColor(look.edge);
        int part = Math.max(0, Math.min(100, percent));
        meter.addView(full, new LinearLayout.LayoutParams(0, look.dp(3), part));
        meter.addView(rest, new LinearLayout.LayoutParams(0, look.dp(3), 100 - part));
        cell.addView(meter, look.wide(4));
        return cell;
    }

    // Files.

    private void pick(Friend friend) {
        picking = friend.address;
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        startActivityForResult(intent, PICK);
    }

    /** One from the phone, for the clipboard of the computer. */
    private void pickPicture(Friend friend) {
        picking = friend.address;
        startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), PICTURE);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        Lane lane = core.lane(picking);
        if (result != RESULT_OK || data == null || lane == null) {
            return;
        }
        if (request == PICTURE && data.getData() != null) {
            Uri uri = data.getData();
            Toast.makeText(core.context, "Sending the picture...", Toast.LENGTH_SHORT).show();
            Core.background(() -> {
                String told = core.picture(lane, uri);
                core.main.post(() -> Toast.makeText(core.context, told, Toast.LENGTH_SHORT).show());
            });
            return;
        }
        if (request != PICK) {
            return;
        }
        List<Uri> files = new ArrayList<>();
        ClipData some = data.getClipData();
        if (some != null) {
            for (int i = 0; i < some.getItemCount(); i++) {
                files.add(some.getItemAt(i).getUri());
            }
        } else if (data.getData() != null) {
            files.add(data.getData());
        }
        Core.background(() -> {
            String told = files.size() == 1 ? "Offered, agree on " + lane.friend.name : files.size() + " files are offered";
            try {
                for (Uri file : files) {
                    core.offer(lane, file);
                }
            } catch (IOException | RuntimeException error) {
                told = "Not sent: " + error.getMessage();
            }
            String text = told;
            core.main.post(() -> Toast.makeText(core.context, text, Toast.LENGTH_SHORT).show());
        });
    }
}
