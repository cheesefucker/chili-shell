package chili.link;

import java.io.IOException;
import java.net.Socket;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

import org.json.JSONObject;

/** The line to a paired computer. Each end holds one of its own and speaks only there. */
final class Lane extends Thread {
    private static final long RETRY = 5_000;
    private static final long RETRY_MOST = 120_000;
    /** The other end lets go after fifty seconds of silence. */
    private static final long PING = 20_000;

    final Friend friend;
    volatile boolean online;
    volatile String trouble = "";
    volatile int ping;
    volatile JSONObject health;

    private final Core core;
    private final LinkedBlockingQueue<JSONObject> words = new LinkedBlockingQueue<>();
    private final Object bell = new Object();
    private boolean rung;
    private volatile boolean stopped;
    private volatile Socket socket;
    private volatile long asked;

    Lane(Core core, Friend friend) {
        super("lane");
        this.core = core;
        this.friend = friend;
        setDaemon(true);
    }

    boolean say(JSONObject word) {
        return online && words.offer(word);
    }

    /** It may be there again, so it is tried at once. */
    void wake() {
        synchronized (bell) {
            rung = true;
            bell.notifyAll();
        }
    }

    void end() {
        stopped = true;
        close(socket);
        wake();
    }

    @Override
    public void run() {
        long pause = RETRY;
        while (!stopped) {
            long since = System.nanoTime();
            try {
                speak();
            } catch (IOException error) {
                trouble = String.valueOf(error.getMessage());
            } catch (InterruptedException error) {
                return;
            } finally {
                close(socket);
            }
            if (online) {
                online = false;
                health = null;
                ping = 0;
                pause = RETRY;
            }
            core.changed();
            try {
                if (rest(pause)) {
                    // It calls, so it is there; but not in circles.
                    Thread.sleep(Math.max(0, 1000 - (System.nanoTime() - since) / 1_000_000));
                    pause = RETRY;
                } else {
                    pause = Math.min(pause * 2, RETRY_MOST);
                }
            } catch (InterruptedException error) {
                return;
            }
        }
    }

    private boolean rest(long pause) throws InterruptedException {
        long until = System.nanoTime() + pause * 1_000_000;
        synchronized (bell) {
            while (!rung && !stopped) {
                long left = (until - System.nanoTime()) / 1_000_000;
                if (left <= 0) {
                    return false;
                }
                bell.wait(left);
            }
            rung = false;
            return true;
        }
    }

    private void speak() throws IOException, InterruptedException {
        Socket line = Wire.reach(friend.address, Wire.of("hello", "link", "version", Wire.VERSION, "token", friend.token));
        socket = line;
        Wire.expect(line, "welcome");
        line.setSoTimeout(Wire.SILENCE);
        // What was said to nobody is late now.
        words.clear();
        trouble = "";
        online = true;
        core.linked(this);
        core.changed();
        // An empty word is never said, and tells that this very line is over.
        JSONObject over = new JSONObject();
        Thread pongs = new Thread(() -> {
            try {
                while (true) {
                    Wire.read(line.getInputStream(), Wire.SHORT);
                    ping = (int) Math.max(1, (System.nanoTime() - asked) / 1_000_000);
                    core.changed();
                }
            } catch (IOException error) {
                words.offer(over);
            }
        }, "pongs");
        pongs.setDaemon(true);
        pongs.start();
        ask(line);
        while (!stopped) {
            JSONObject word = words.poll(PING, TimeUnit.MILLISECONDS);
            if (word == over) {
                throw new IOException("the connection is lost");
            }
            if (word != null && word.length() > 0) {
                Wire.write(line.getOutputStream(), word);
            }
            if (word == null || word.optString("word").equals("look")) {
                ask(line);
            }
        }
    }

    private void ask(Socket line) throws IOException {
        asked = System.nanoTime();
        Wire.write(line.getOutputStream(), Wire.of("word", "ping"));
    }

    static void close(Socket socket) {
        if (socket != null) {
            try {
                socket.close();
            } catch (IOException ignored) {
                // It is closed anyway.
            }
        }
    }
}
