package chili.link;

import java.time.DayOfWeek;
import java.time.LocalDate;
import java.time.YearMonth;
import java.time.ZoneId;
import java.time.format.TextStyle;
import java.time.temporal.ChronoUnit;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.TreeSet;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** An event, a birthday, shifts or a thing to do. The same as system/plans.rs of the shell, which counts the days in the same way. */
final class Plan {
    static final String EVENT = "event";
    static final String BIRTHDAY = "birthday";
    static final String SHIFTS = "shifts";
    static final String TODO = "todo";
    static final int DAY = 24 * 60;
    /** What has no hour is told of at this one. */
    static final int MORNING = 9 * 60;

    String kind = EVENT;
    String title = "";
    String place = "";
    /** Where the place is: degrees to the north and to the east, in parts of a hundred thousand. */
    int[] point;
    /** Of many lines. */
    String notes = "";
    /** A page: the tickets, or a call. */
    String link = "";
    /** Only a thing to do may be without a day. */
    LocalDate day;
    /** Since midnight; nothing for the whole day. */
    Integer minute;
    /** In minutes. */
    int length;
    /** So many whole days. */
    int days = 1;
    String repeat = "never";
    LocalDate last;
    boolean yearless;
    int on;
    int off;
    /** Days it is not on, though it should be, and the other way. */
    final TreeSet<LocalDate> skip = new TreeSet<>();
    final TreeSet<LocalDate> extra = new TreeSet<>();
    /** Minutes before; what has no hour counts from nine in the morning. */
    List<Integer> remind = new ArrayList<>();
    /** So many of them a plan can have. */
    static final int MOST = 20;
    LocalDate done;

    /** Nothing if it is no plan. */
    static Plan read(String text) {
        try {
            JSONObject from = new JSONObject(text);
            Plan plan = new Plan();
            plan.kind = from.optString("kind", EVENT);
            plan.title = from.optString("title");
            plan.place = from.optString("place");
            plan.notes = from.optString("notes");
            plan.link = from.optString("link");
            JSONArray point = from.optJSONArray("point");
            if (point != null && point.length() == 2 && Math.abs(point.getInt(0)) <= 85 * 100_000 && Math.abs(point.getInt(1)) <= 180 * 100_000) {
                plan.point = new int[] {point.getInt(0), point.getInt(1)};
            }
            plan.day = date(from, "day");
            plan.minute = from.isNull("minute") ? null : Math.floorMod(from.getInt("minute"), DAY);
            plan.length = within(from.optInt("long"), 0, 7 * DAY);
            plan.days = within(from.optInt("days", 1), 1, 366);
            plan.repeat = from.optString("repeat", "never");
            plan.last = date(from, "last");
            plan.yearless = from.optBoolean("yearless");
            plan.on = within(from.optInt("on"), 0, 60);
            plan.off = within(from.optInt("off"), 0, 60);
            dates(from.optJSONArray("skip"), plan.skip);
            dates(from.optJSONArray("extra"), plan.extra);
            JSONArray remind = from.optJSONArray("remind");
            for (int i = 0; remind != null && i < Math.min(MOST, remind.length()); i++) {
                plan.remind.add(within(remind.getInt(i), 0, 60 * DAY));
            }
            plan.done = date(from, "done");
            return plan.day == null && !plan.kind.equals(TODO) ? null : plan;
        } catch (JSONException | java.time.DateTimeException error) {
            return null;
        }
    }

    /** Whether it is the address of a page, and nothing else that a program would open. */
    static boolean isPage(String text) {
        return text.matches("https?://[^\\s\\p{Cntrl}]+");
    }

    private static int within(int number, int least, int most) {
        return Math.max(least, Math.min(most, number));
    }

    private static LocalDate date(JSONObject from, String name) {
        return from.isNull(name) ? null : LocalDate.parse(from.optString(name));
    }

    private static void dates(JSONArray from, TreeSet<LocalDate> to) {
        for (int i = 0; from != null && i < from.length(); i++) {
            to.add(LocalDate.parse(from.optString(i)));
        }
    }

    private static Object text(Object date) {
        return date == null ? JSONObject.NULL : date.toString();
    }

    private static JSONArray texts(TreeSet<LocalDate> dates) {
        JSONArray all = new JSONArray();
        dates.forEach(date -> all.put(date.toString()));
        return all;
    }

    String write() {
        return Wire.of(
            "kind", kind, "title", title, "place", place, "point", point == null ? JSONObject.NULL : new JSONArray(List.of(point[0], point[1])), "notes", notes, "link", link, "day", text(day), "minute", minute == null ? JSONObject.NULL : minute, "long", length, "days", days,
            "repeat", repeat, "last", text(last), "yearless", yearless, "on", on, "off", off, "skip", texts(skip), "extra", texts(extra),
            "remind", new JSONArray(remind), "done", text(done)).toString();
    }

    /** What it reminds of by itself. */
    List<Integer> usual() {
        return switch (kind) {
            case EVENT -> List.of(DAY, minute == null ? 0 : 120);
            case BIRTHDAY -> List.of(7 * DAY, 0);
            case TODO -> day == null ? List.of() : List.of(0);
            default -> List.of();
        };
    }

    /** The days it begins on, from one to another, both of them too. A thing to do waits for its day, and then goes with today until it is done. */
    List<LocalDate> starts(LocalDate from, LocalDate to, LocalDate today) {
        List<LocalDate> all = new ArrayList<>();
        if (day == null) {
            return all;
        }
        LocalDate until = last != null && last.isBefore(to) ? last : to;
        LocalDate begin = from.isAfter(day) ? from : day;
        if (kind.equals(TODO)) {
            LocalDate at = done != null ? done : day.isAfter(today) ? day : today;
            if (!at.isBefore(from) && !at.isAfter(to)) {
                all.add(at);
            }
            return all;
        }
        if (kind.equals(SHIFTS)) {
            int turn = Math.max(1, on + off);
            for (LocalDate at = from; !at.isAfter(to); at = at.plusDays(1)) {
                boolean works = !at.isBefore(day) && !at.isAfter(until) && !skip.contains(at) && ChronoUnit.DAYS.between(day, at) % turn < on;
                if (works || extra.contains(at)) {
                    all.add(at);
                }
            }
            return all;
        }
        if (kind.equals(BIRTHDAY)) {
            for (int year = from.getYear(); year <= to.getYear(); year++) {
                if (yearless || year >= day.getYear()) {
                    add(all, later(day, (year - day.getYear()) * 12), from, until);
                }
            }
            return all;
        }
        switch (repeat) {
            case "daily" -> {
                for (LocalDate at = begin; !at.isAfter(until); at = at.plusDays(1)) {
                    add(all, at, from, until);
                }
            }
            case "weekly" -> {
                long past = Math.floorMod(-ChronoUnit.DAYS.between(day, begin), 7);
                for (LocalDate at = begin.plusDays(past); !at.isAfter(until); at = at.plusWeeks(1)) {
                    add(all, at, from, until);
                }
            }
            case "monthly", "yearly" -> {
                int step = repeat.equals("monthly") ? 1 : 12;
                int number = (int) ChronoUnit.MONTHS.between(YearMonth.from(day), YearMonth.from(begin)) / step;
                for (LocalDate at = later(day, number * step); !at.isAfter(until); at = later(day, ++number * step)) {
                    add(all, at, from, until);
                }
            }
            default -> add(all, day, from, until);
        }
        return all;
    }

    private void add(List<LocalDate> all, LocalDate at, LocalDate from, LocalDate until) {
        if (!at.isBefore(from) && !at.isAfter(until) && !skip.contains(at)) {
            all.add(at);
        }
    }

    /** The same day of another month, or its last one. */
    private static LocalDate later(LocalDate day, int months) {
        YearMonth month = YearMonth.from(day).plusMonths(months);
        return month.atDay(Math.min(day.getDayOfMonth(), month.lengthOfMonth()));
    }

    /** Off on a day of work, or the other way. */
    void shift(LocalDate at) {
        if (starts(at, at, at).isEmpty()) {
            if (!skip.remove(at)) {
                extra.add(at);
            }
        } else if (!extra.remove(at)) {
            skip.add(at);
        }
    }

    boolean goes(LocalDate at) {
        return kind.equals(SHIFTS) && !day.isAfter(at) && (last == null || !last.isBefore(at));
    }

    /** Seconds since 1970. */
    static long moment(LocalDate day, int minute) {
        LocalDate at = day.plusDays(Math.floorDiv(minute, DAY));
        int rest = Math.floorMod(minute, DAY);
        return at.atTime(rest / 60, rest % 60).atZone(ZoneId.systemDefault()).toEpochSecond();
    }

    // How it is told.

    String told(LocalDate at) {
        boolean counted = kind.equals(BIRTHDAY) && !yearless && at.getYear() > day.getYear();
        return counted ? title + ", " + (at.getYear() - day.getYear()) : title;
    }

    static String hour(int minute) {
        return String.format(Locale.ROOT, "%02d:%02d", Math.floorMod(minute, DAY) / 60, Math.floorMod(minute, 60));
    }

    String hours() {
        if (minute == null) {
            return days > 1 ? days + " days" : "All day";
        }
        return length > 0 ? hour(minute) + " - " + hour(minute + length) : hour(minute);
    }

    /** Under the title. */
    String about() {
        String first = switch (kind) {
            case BIRTHDAY -> "Birthday";
            case TODO -> done != null ? "Done" : minute == null ? "To do" : hours();
            default -> hours();
        };
        return place.isEmpty() ? first : first + "  " + place;
    }

    static String weekday(DayOfWeek day) {
        return day.getDisplayName(TextStyle.FULL, Locale.ENGLISH);
    }

    static String month(LocalDate day) {
        return day.getMonth().getDisplayName(TextStyle.FULL, Locale.ENGLISH);
    }

    static String name(LocalDate at, LocalDate today) {
        long away = ChronoUnit.DAYS.between(today, at);
        if (away == 0) {
            return "Today";
        }
        if (away == 1) {
            return "Tomorrow";
        }
        return weekday(at.getDayOfWeek()) + ", " + at.getDayOfMonth() + " " + month(at);
    }

    /** `1w`, `2h`. */
    static String before(int minutes) {
        if (minutes > 0 && minutes % (7 * DAY) == 0) {
            return minutes / (7 * DAY) + "w";
        }
        if (minutes > 0 && minutes % DAY == 0) {
            return minutes / DAY + "d";
        }
        if (minutes <= 0) {
            return minutes + "m";
        }
        int days = minutes / DAY;
        int hours = minutes % DAY / 60;
        int rest = minutes % 60;
        return (days > 0 ? days + "d" : "") + (hours > 0 ? hours + "h" : "") + (rest > 0 ? rest + "m" : "");
    }
}
