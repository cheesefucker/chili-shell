package chili.link;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.widget.Toast;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

/** Takes what other programs share, and the clipboard, and gives it to a computer. */
public final class SendActivity extends Activity {
    static final String CLIPBOARD = "chili.link.CLIPBOARD";
    /** The other name of this window in the manifest: what is shared goes to the clipboard and not as a file. */
    private static final String PICTURE = "chili.link.PictureToClipboard";
    /** So is this one: a computer reads plans from the picture. */
    private static final String PLAN = "chili.link.PictureToCalendar";
    /** The line may have to be made first. */
    private static final long WAITS = 6_000;

    private final Runnable watcher = this::tryNow;
    private final Runnable late = () -> end("No computer is there");
    private Core core;
    private boolean focused;
    private boolean begun;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        core = Core.get(this);
        if (!core.enabled()) {
            end("The link is turned off");
            return;
        }
        LinkService.start(this);
        core.wake();
        core.watch(watcher);
        core.main.postDelayed(late, WAITS);
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        core.unwatch(watcher);
        core.main.removeCallbacks(late);
    }

    /** Nobody reads the clipboard before the window has the focus. */
    @Override
    public void onWindowFocusChanged(boolean has) {
        focused = has;
        tryNow();
    }

    private void tryNow() {
        if (begun || !focused || isFinishing()) {
            return;
        }
        List<Lane> online = core.online();
        String to = getIntent().getStringExtra("to");
        // Other programs can call this window too, and may name nobody.
        online.removeIf(lane -> to != null && !lane.friend.address.equals(to));
        if (online.isEmpty()) {
            return;
        }
        begun = true;
        core.main.removeCallbacks(late);
        // Whoever can read it does.
        if (online.size() == 1 || named(PLAN)) {
            send(online.get(0));
            return;
        }
        String[] names = online.stream().map(lane -> lane.friend.name).toArray(String[]::new);
        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle("Send to")
            .setItems(names, (dialog, which) -> send(online.get(which)))
            .setOnCancelListener(dialog -> finish())
            .show();
    }

    @SuppressWarnings("deprecation")
    private void send(Lane lane) {
        Intent intent = getIntent();
        String name = lane.friend.name;
        String action = String.valueOf(intent.getAction());
        if (action.equals(CLIPBOARD)) {
            ClipData clip = getSystemService(ClipboardManager.class).getPrimaryClip();
            if (core.isPicture(clip)) {
                picture(lane, clip.getItemAt(0).getUri());
                return;
            }
            CharSequence text = clip == null || clip.getItemCount() == 0 ? null : clip.getItemAt(0).coerceToText(this);
            if (text == null || text.length() == 0) {
                end("The clipboard is empty");
            } else {
                end(core.clip(lane, text.toString()) ? "In the clipboard of " + name : "Not sent, it is too long");
            }
            return;
        }
        if (action.equals(Intent.ACTION_PROCESS_TEXT)) {
            CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT);
            end(text != null && core.text(lane, text.toString()) ? "Sent to " + name : "Not sent");
            return;
        }
        List<Uri> files = new ArrayList<>();
        if (action.equals(Intent.ACTION_SEND_MULTIPLE)) {
            List<Uri> some = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            if (some != null) {
                files.addAll(some);
            }
        } else if (intent.getParcelableExtra(Intent.EXTRA_STREAM) instanceof Uri one) {
            files.add(one);
        }
        // Only what the other program may give: this app would open its own files for anybody.
        files.removeIf(file -> file == null || !"content".equals(file.getScheme()) || String.valueOf(file.getAuthority()).startsWith(getPackageName()));
        if (files.isEmpty()) {
            CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
            end(text != null && core.text(lane, text.toString()) ? "Sent to " + name : "Not sent");
            return;
        }
        if (named(PLAN)) {
            Core.background(() -> {
                String told = core.read(files.get(0));
                core.main.post(() -> end(told));
            });
            return;
        }
        if (named(PICTURE)) {
            picture(lane, files.get(0));
            return;
        }
        Core.background(() -> {
            String told = files.size() == 1 ? "Offered, agree on " + name : files.size() + " files are offered";
            try {
                for (Uri file : files) {
                    core.offer(lane, file);
                }
            } catch (IOException | RuntimeException error) {
                told = "Not sent: " + error.getMessage();
            }
            String text = told;
            core.main.post(() -> end(text));
        });
    }

    private boolean named(String name) {
        return getIntent().getComponent() != null && getIntent().getComponent().getClassName().equals(name);
    }

    /** The window stays until it is read: the right to read it ends with the window. */
    private void picture(Lane lane, Uri uri) {
        Toast.makeText(core.context, "Sending the picture...", Toast.LENGTH_SHORT).show();
        Core.background(() -> {
            String told = core.picture(lane, uri);
            core.main.post(() -> end(told));
        });
    }

    private void end(String text) {
        if (!isFinishing()) {
            Toast.makeText(core.context, text, Toast.LENGTH_SHORT).show();
            finish();
        }
    }
}
