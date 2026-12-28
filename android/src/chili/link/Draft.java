package chili.link;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.List;

/** A plan that is made or changed, and what the ring and the knobs do with it. The same as parts/plans.rs of the shell. */
final class Draft {
    enum Turn { AGAIN, BELLS, YEAR, ON, OFF }

    /** The finger draws in quarters of an hour. */
    static final int SNAP = 15;
    private static final String[] AGAIN = {"never", "daily", "weekly", "monthly", "yearly"};
    private static final String[] AGAIN_TOLD = {"once", "day", "week", "month", "year"};
    /** Reminders to choose from, with an hour and without one. */
    private static final int[][][] BELLS = {
        {{}, {0}, {15}, {30}, {60}, {120}, {Plan.DAY}, {Plan.DAY, 120}, {7 * Plan.DAY, Plan.DAY}},
        {{}, {0}, {Plan.DAY}, {Plan.DAY, 0}, {3 * Plan.DAY}, {7 * Plan.DAY}, {7 * Plan.DAY, 0}, {14 * Plan.DAY, Plan.DAY}},
    };

    /** Nothing for a new one. */
    final String id;
    final Plan plan;

    Draft(String id, Plan plan) {
        this.id = id;
        this.plan = plan;
    }

    static Draft begin(String kind, LocalDate day) {
        Plan plan = new Plan();
        plan.day = day;
        plan.remind = new ArrayList<>(plan.usual());
        Draft draft = new Draft(null, plan);
        draft.make(kind, day);
        return draft;
    }

    static int snapped(float minute) {
        return Math.floorMod(Math.round(minute / SNAP) * SNAP, Plan.DAY);
    }

    static String length(int minutes) {
        int rest = minutes % 60;
        return minutes < 60 ? rest + "m" : rest == 0 ? minutes / 60 + "h" : String.format(java.util.Locale.ROOT, "%dh%02d", minutes / 60, rest);
    }

    /** Changes when it is; reminders that nobody chose go with it. */
    void when(Runnable change) {
        boolean usual = plan.usual().equals(plan.remind);
        change.run();
        if (usual) {
            plan.remind = new ArrayList<>(plan.usual());
        }
    }

    void make(String kind, LocalDate at) {
        when(() -> {
            plan.kind = kind;
            if (plan.day == null) {
                plan.day = at;
            }
            if (!kind.equals(Plan.EVENT)) {
                plan.repeat = "never";
                plan.days = 1;
            }
            if (kind.equals(Plan.BIRTHDAY) || kind.equals(Plan.TODO)) {
                plan.last = null;
                plan.length = 0;
            }
            if (kind.equals(Plan.BIRTHDAY)) {
                plan.minute = null;
                plan.yearless = plan.day.getYear() == at.getYear();
            }
            if (kind.equals(Plan.SHIFTS)) {
                if (plan.on < 1 || plan.on == 1 && plan.off == 0) {
                    plan.on = 2;
                    plan.off = 2;
                }
                if (plan.minute == null || plan.length < 60) {
                    plan.minute = 9 * 60;
                    plan.length = 12 * 60;
                }
            } else {
                plan.on = 0;
                plan.off = 0;
            }
        });
    }

    // The ring.

    void draw(int begin, int to) {
        when(() -> {
            plan.days = 1;
            if (plan.day == null) {
                plan.day = LocalDate.now();
            }
            if (plan.kind.equals(Plan.TODO)) {
                plan.minute = to;
                plan.length = 0;
                return;
            }
            int way = Math.floorMod(to - begin, Plan.DAY);
            // The finger may go either way, and a touch is an hour.
            boolean back = way > Plan.DAY - 3 * 60;
            plan.minute = back ? to : begin;
            plan.length = back ? Plan.DAY - way : way == 0 ? 60 : way;
        });
    }

    void from(int to) {
        int way = Math.floorMod(plan.minute + plan.length - to, Plan.DAY);
        if (way >= SNAP) {
            plan.minute = to;
            plan.length = way;
        }
    }

    void to(int to) {
        int way = Math.floorMod(to - plan.minute, Plan.DAY);
        plan.length = way == 0 ? SNAP : way;
    }

    void move(int to) {
        plan.minute = to;
    }

    /** With an hour, for the whole day, and some day. */
    void middle(LocalDate at) {
        if (plan.kind.equals(Plan.BIRTHDAY)) {
            return;
        }
        when(() -> {
            boolean todo = plan.kind.equals(Plan.TODO);
            if (plan.minute != null) {
                plan.minute = null;
                plan.length = 0;
            } else if (todo && plan.day != null) {
                plan.day = null;
            } else {
                plan.day = plan.day == null ? at : plan.day;
                plan.days = 1;
                plan.minute = 12 * 60;
                plan.length = todo ? 0 : 60;
            }
        });
    }

    // The days.

    void day(LocalDate at) {
        when(() -> {
            if (plan.kind.equals(Plan.BIRTHDAY) && !plan.yearless) {
                int length = java.time.YearMonth.of(plan.day.getYear(), at.getMonth()).lengthOfMonth();
                plan.day = LocalDate.of(plan.day.getYear(), at.getMonth(), Math.min(length, at.getDayOfMonth()));
            } else {
                plan.day = at;
            }
        });
    }

    void span(LocalDate from, LocalDate to) {
        when(() -> {
            plan.day = from;
            plan.minute = null;
            plan.length = 0;
            plan.days = (int) Math.min(366, to.toEpochDay() - from.toEpochDay() + 1);
            plan.repeat = "never";
            plan.last = null;
        });
    }

    boolean ends() {
        return plan.kind.equals(Plan.SHIFTS) || plan.kind.equals(Plan.EVENT) && !plan.repeat.equals("never");
    }

    // The knobs.

    List<Turn> knobs() {
        return switch (plan.kind) {
            case Plan.EVENT -> List.of(Turn.AGAIN, Turn.BELLS);
            case Plan.BIRTHDAY -> List.of(Turn.YEAR, Turn.BELLS);
            case Plan.SHIFTS -> List.of(Turn.ON, Turn.OFF, Turn.BELLS);
            default -> plan.day == null ? List.of() : List.of(Turn.BELLS);
        };
    }

    /** The choices of the reminders; an own one is among them. */
    private List<List<Integer>> bells() {
        List<List<Integer>> all = new ArrayList<>();
        for (int[] each : BELLS[plan.minute == null ? 1 : 0]) {
            all.add(java.util.Arrays.stream(each).boxed().toList());
        }
        if (!all.contains(plan.remind)) {
            all.add(plan.remind);
        }
        return all;
    }

    int count(Turn turn) {
        return switch (turn) {
            case AGAIN -> AGAIN.length;
            case BELLS -> bells().size();
            case YEAR -> 121;
            case ON -> 14;
            case OFF -> 15;
        };
    }

    int stands(Turn turn) {
        return switch (turn) {
            case AGAIN -> Math.max(0, List.of(AGAIN).indexOf(plan.repeat));
            case BELLS -> bells().indexOf(plan.remind);
            case YEAR -> plan.yearless ? 0 : Math.max(0, Math.min(120, LocalDate.now().getYear() - plan.day.getYear() + 1));
            case ON -> plan.on - 1;
            case OFF -> plan.off;
        };
    }

    void turn(Turn turn, int to) {
        switch (turn) {
            case AGAIN -> {
                plan.repeat = AGAIN[to];
                if (to == 0) {
                    plan.last = null;
                } else {
                    plan.days = 1;
                }
            }
            case BELLS -> plan.remind = new ArrayList<>(bells().get(to));
            case YEAR -> {
                plan.yearless = to == 0;
                plan.day = plan.day.withYear(LocalDate.now().getYear() - Math.max(0, to - 1));
            }
            case ON -> plan.on = to + 1;
            case OFF -> plan.off = to;
        }
    }

    String icon(Turn turn) {
        return switch (turn) {
            case AGAIN -> "repeat";
            case BELLS -> plan.remind.isEmpty() ? "notifications_off" : "notifications";
            case YEAR -> "cake";
            case ON -> "work";
            case OFF -> "bedtime";
        };
    }

    String told(Turn turn) {
        return switch (turn) {
            case AGAIN -> AGAIN_TOLD[stands(turn)];
            case BELLS -> {
                if (plan.remind.isEmpty()) {
                    yield "silent";
                }
                List<String> all = plan.remind.stream().map(b -> b == 0 ? "start" : Plan.before(b)).toList();
                yield all.equals(List.of("start")) ? "at start" : String.join(" ", all);
            }
            case YEAR -> plan.yearless ? "no year" : String.valueOf(plan.day.getYear());
            case ON -> plan.on + " on";
            case OFF -> plan.off + " off";
        };
    }

    // The words.

    /** `doctor @ Main street`. */
    void read(String text) {
        int at = text.startsWith("@") ? 0 : text.indexOf(" @");
        plan.title = (at < 0 ? text : text.substring(0, at)).strip();
        plan.place = at < 0 ? "" : text.substring(text.indexOf('@', at) + 1).strip();
    }

    String words() {
        return plan.place.isEmpty() ? plan.title : plan.title + " @" + plan.place;
    }
}
