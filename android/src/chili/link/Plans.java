package chili.link;

import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/** The plans on their shelf, by days. */
final class Plans {
    /** One that is on a day. */
    record Seen(String id, Plan plan, LocalDate day) {
        long start() {
            return Plan.moment(day, plan.minute == null ? 0 : plan.minute);
        }

        long end() {
            return plan.minute == null ? Plan.moment(day, plan.days * Plan.DAY) : start() + plan.length * 60L;
        }

        boolean over(long now) {
            return plan.done != null || !plan.kind.equals(Plan.TODO) && end() <= now && start() < now;
        }
    }

    /** It is time to tell of this. The key is the same on all the devices. */
    record Bell(String key, long at, Seen seen) {}

    final Shelf shelf;
    private final Map<String, Plan> read = new LinkedHashMap<>();
    private final Map<String, String> texts = new LinkedHashMap<>();

    Plans(Shelf shelf) {
        this.shelf = shelf;
    }

    static LocalDate today() {
        return LocalDate.now();
    }

    /** Each is read once, as long as its words stay the same. */
    private synchronized Map<String, Plan> live() {
        Map<String, Plan> live = new LinkedHashMap<>();
        for (Shelf.Item item : shelf.live()) {
            if (!item.text().equals(texts.get(item.id()))) {
                texts.put(item.id(), item.text());
                read.put(item.id(), Plan.read(item.text()));
            }
            Plan plan = read.get(item.id());
            if (plan != null) {
                live.put(item.id(), plan);
            }
        }
        return live;
    }

    /** One of its own to change. */
    Plan get(String id) {
        Shelf.Item item = shelf.get(id);
        return item == null ? null : Plan.read(item.text());
    }

    void put(String id, Plan plan) {
        // A new schedule takes the place of the old one from its first day.
        if (id == null && plan.kind.equals(Plan.SHIFTS)) {
            for (Map.Entry<String, Plan> each : live().entrySet()) {
                Plan old = each.getValue();
                boolean same = old.kind.equals(Plan.SHIFTS) && old.title.toLowerCase(Locale.ROOT).equals(plan.title.toLowerCase(Locale.ROOT));
                if (same && old.day.isBefore(plan.day) && (old.last == null || !old.last.isBefore(plan.day))) {
                    Plan before = Plan.read(old.write());
                    before.last = plan.day.minusDays(1);
                    before.extra.removeIf(day -> !day.isBefore(plan.day));
                    shelf.put(each.getKey(), before.write());
                }
            }
        }
        shelf.put(id, plan.write());
    }

    void done(String id, boolean done) {
        Plan plan = get(id);
        if (plan != null) {
            plan.done = done ? today() : null;
            shelf.put(id, plan.write());
        }
    }

    void shift(String id, LocalDate day) {
        Plan plan = get(id);
        if (plan != null) {
            plan.shift(day);
            shelf.put(id, plan.write());
        }
    }

    /** All that touches these days, by the time. */
    List<Seen> between(LocalDate from, LocalDate to) {
        LocalDate today = today();
        long first = Plan.moment(from, 0);
        List<Seen> all = new ArrayList<>();
        live().forEach((id, plan) -> {
            int night = plan.minute != null && plan.minute + plan.length > Plan.DAY ? (plan.minute + plan.length) / Plan.DAY : 0;
            for (LocalDate day : plan.starts(from.minusDays(plan.days - 1L + night), to, today)) {
                Seen seen = new Seen(id, plan, day);
                if (!day.isBefore(from) || seen.end() > first) {
                    all.add(seen);
                }
            }
        });
        all.sort(Comparator.comparingLong(Seen::start).thenComparing(seen -> seen.plan.minute != null).thenComparing(seen -> seen.plan.title));
        return all;
    }

    List<Seen> on(LocalDate day) {
        return between(day, day);
    }

    /** Things to do without a day; those that were done are seen on that day only. */
    List<Seen> someday() {
        LocalDate today = today();
        List<Seen> all = new ArrayList<>();
        live().forEach((id, plan) -> {
            if (plan.kind.equals(Plan.TODO) && plan.day == null && (plan.done == null || plan.done.equals(today))) {
                all.add(new Seen(id, plan, today));
            }
        });
        all.sort(Comparator.comparing(seen -> seen.plan.done != null));
        return all;
    }

    /** The schedules that go on this day. */
    List<Seen> schedules(LocalDate day) {
        List<Seen> all = new ArrayList<>();
        live().forEach((id, plan) -> {
            if (plan.goes(day)) {
                all.add(new Seen(id, plan, day));
            }
        });
        return all;
    }

    /** Every bell that has not rung, the next one first. */
    List<Bell> bells(long now, Set<String> rung) {
        LocalDate today = Instant.ofEpochSecond(now).atZone(ZoneId.systemDefault()).toLocalDate();
        List<Bell> all = new ArrayList<>();
        live().forEach((id, plan) -> {
            Shelf.Item item = shelf.get(id);
            if (item == null || plan.done != null || plan.remind.isEmpty() || plan.day == null) {
                return;
            }
            // One that is late has rung on its day already.
            List<LocalDate> days = plan.kind.equals(Plan.TODO) ? List.of(plan.day) : plan.starts(today.minusDays(1), today.plusDays(70), today);
            for (LocalDate day : days) {
                Seen seen = new Seen(id, plan, day);
                long base = plan.minute == null ? Plan.moment(day, Plan.MORNING) : seen.start();
                long until = plan.minute == null ? Plan.moment(day, Plan.DAY) : seen.start() + 300;
                for (int before : plan.remind) {
                    long at = base - before * 60L;
                    String key = id + "@" + day + "@" + before;
                    // What was already late when it was written is known to the one who wrote it.
                    if (until > now && at > item.edited() && !rung.contains(key)) {
                        all.add(new Bell(key, at, seen));
                    }
                }
            }
        });
        all.sort(Comparator.comparingLong(Bell::at));
        return all;
    }
}
