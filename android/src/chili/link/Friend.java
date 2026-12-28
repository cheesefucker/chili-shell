package chili.link;

import org.json.JSONObject;

/** A computer that was paired. */
final class Friend {
    /** What it may do here, as it is kept and as it is shown. */
    static final String[][] RIGHTS = {
        {"clipboard", "What is copied there comes here"},
        {"plans", "The calendar is the same on both"},
        {"notes", "The notes are the same on both"},
        {"notices", "Its notifications are seen here"},
        {"files", "It can offer files"},
        {"links", "Its links open here"},
        {"look", "It sees the battery"},
        {"control", "It plays and pauses"},
    };

    final String name;
    final String address;
    final String token;
    private final JSONObject rights;

    Friend(String name, String address, String token, JSONObject rights) {
        this.name = name;
        this.address = address;
        this.token = token;
        this.rights = rights == null ? new JSONObject() : rights;
    }

    static Friend read(JSONObject from) {
        return new Friend(from.optString("name"), from.optString("address"), from.optString("token"), from.optJSONObject("rights"));
    }

    JSONObject write() {
        return Wire.of("name", name, "address", address, "token", token, "rights", rights);
    }

    synchronized boolean may(String right) {
        return rights.optBoolean(right, true);
    }

    synchronized void allow(String right, boolean on) {
        try {
            rights.put(right, on);
        } catch (org.json.JSONException error) {
            throw new IllegalArgumentException(error);
        }
    }

    JSONObject rights() {
        return rights;
    }
}
