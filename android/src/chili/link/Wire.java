package chili.link;

import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.Arrays;
import java.util.Locale;

import org.json.JSONException;
import org.json.JSONObject;

/** What two ends say to each other: the length in four bytes, and JSON. The same as link/wire.rs of the shell. */
final class Wire {
    static final int PORT = 47110;
    static final int VERSION = 1;
    /** A greeting is short; until it is over nobody is known. */
    static final int SHORT = 4 * 1024;
    /** A picture of the clipboard fits, also as letters. */
    static final int LONG = 30 * 1024 * 1024;
    static final int GREET = 5_000;
    static final int REACH = 6_000;
    /** Without a word for so long the other one is gone. */
    static final int SILENCE = 50_000;

    private Wire() {}

    static JSONObject read(InputStream from, int most) throws IOException {
        DataInputStream data = new DataInputStream(from);
        int length = data.readInt();
        if (length < 0 || length > most) {
            throw new IOException("too much is said at once");
        }
        // Not all at once: the length is only what the other one says.
        byte[] bytes = new byte[Math.min(length, SHORT)];
        int got = 0;
        while (got < length) {
            if (got == bytes.length) {
                bytes = Arrays.copyOf(bytes, (int) Math.min(length, bytes.length * 2L));
            }
            int count = from.read(bytes, got, bytes.length - got);
            if (count < 0) {
                throw new EOFException("it was cut off");
            }
            got += count;
        }
        try {
            return new JSONObject(new String(bytes, StandardCharsets.UTF_8));
        } catch (JSONException error) {
            throw new IOException("it says something else", error);
        }
    }

    static void write(OutputStream to, JSONObject what) throws IOException {
        byte[] bytes = what.toString().getBytes(StandardCharsets.UTF_8);
        if (bytes.length > LONG) {
            throw new IOException("too much for one word");
        }
        to.write(ByteBuffer.allocate(4 + bytes.length).putInt(bytes.length).put(bytes).array());
        to.flush();
    }

    /** An object of the given names and values, one after the other. */
    static JSONObject of(Object... pairs) {
        JSONObject object = new JSONObject();
        try {
            for (int i = 0; i < pairs.length; i += 2) {
                object.put((String) pairs[i], pairs[i + 1]);
            }
        } catch (JSONException error) {
            throw new IllegalArgumentException(error);
        }
        return object;
    }

    static Socket reach(String address, JSONObject hello) throws IOException {
        Socket socket = new Socket();
        try {
            socket.connect(new InetSocketAddress(InetAddress.getByName(address), PORT), REACH);
            socket.setTcpNoDelay(true);
            socket.setSoTimeout(GREET);
            write(socket.getOutputStream(), hello);
            return socket;
        } catch (IOException error) {
            socket.close();
            throw new IOException("chili-shell does not answer there", error);
        }
    }

    static void refuse(Socket socket, String why) throws IOException {
        write(socket.getOutputStream(), of("answer", "refused", "why", why));
        socket.shutdownOutput();
    }

    /** Throws the reason if the answer is another one. */
    static JSONObject expect(Socket socket, String answer) throws IOException {
        JSONObject said = read(socket.getInputStream(), SHORT);
        String kind = said.optString("answer");
        if (kind.equals("refused")) {
            throw new IOException(said.optString("why", "it does not want it"));
        }
        if (!kind.equals(answer)) {
            throw new IOException("it says something else");
        }
        return said;
    }

    static String random() {
        byte[] bytes = new byte[32];
        new SecureRandom().nextBytes(bytes);
        return hex(bytes);
    }

    static String hex(byte[] bytes) {
        StringBuilder text = new StringBuilder();
        for (byte one : bytes) {
            text.append(String.format(Locale.ROOT, "%02x", one));
        }
        return text.toString();
    }

    private static byte[] mix(String what, String first, String second) {
        try {
            return MessageDigest.getInstance("SHA-256").digest((what + "|" + first + "|" + second).getBytes(StandardCharsets.UTF_8));
        } catch (java.security.NoSuchAlgorithmException error) {
            throw new IllegalStateException(error);
        }
    }

    /** The code that both screens show, of the halves of the one who asked and the other. */
    static String code(String first, String second) {
        long number = (ByteBuffer.wrap(mix("chili-shell code", first, second)).getInt() & 0xffffffffL) % 1_000_000;
        return String.format(Locale.ROOT, "%03d %03d", number / 1000, number % 1000);
    }

    static String token(String first, String second) {
        return hex(mix("chili-shell token", first, second));
    }

    /** Takes the same time however much of it is right. */
    static boolean same(String a, String b) {
        return MessageDigest.isEqual(a.getBytes(StandardCharsets.UTF_8), b.getBytes(StandardCharsets.UTF_8));
    }

    /** Only what a browser opens. */
    static boolean isLink(String text) {
        boolean page = text.startsWith("https://") || text.startsWith("http://");
        return page && text.length() > 8 && text.length() < 4096 && text.chars().noneMatch(c -> Character.isWhitespace(c) || Character.isISOControl(c));
    }
}
