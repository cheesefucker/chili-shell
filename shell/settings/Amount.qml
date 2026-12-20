import QtQuick
import qs.components
import qs.services

// A number on a slider: between two ends, or one of the stops.
Item {
    id: root

    required property var row
    required property real now
    readonly property var stops: row.stops ?? null
    readonly property real step: row.step ?? 1
    // While it is held it goes with the hand, and not with the answers.
    property real held: 0
    readonly property real shown: slider.pressed ? held : now
    readonly property real level: {
        if (!stops)
            return (shown - row.from) / (row.to - row.from);
        const after = stops.findIndex(stop => stop >= shown);
        if (after <= 0)
            return after < 0 ? 1 : 0;
        const before = stops[after - 1];
        return (after - 1 + (shown - before) / (stops[after] - before)) / (stops.length - 1);
    }
    signal picked(real next)

    function set(next: real): void {
        held = next;
        if (next !== now)
            picked(next);
    }

    function at(part: real): real {
        const inside = Math.max(0, Math.min(1, part));
        if (stops)
            return stops[Math.round(inside * (stops.length - 1))];
        return tidy(row.from + inside * (row.to - row.from));
    }

    // 1.05, and not 1.0500000000000003.
    function tidy(number: real): real {
        const whole = Math.round(number / step) * step;
        return Number(Math.max(row.from, Math.min(row.to, whole)).toFixed(3));
    }

    function turn(way: int): void {
        if (!stops) {
            set(tidy(now + way * step));
            return;
        }
        const next = way > 0 ? stops.find(stop => stop > now) : stops.filter(stop => stop < now).pop();
        if (next !== undefined)
            set(next);
    }

    implicitHeight: 36

    Slider {
        id: slider

        width: parent.width - 84
        level: root.level
        onMoved: part => root.set(root.at(part))
        onTurned: way => root.turn(way)
    }

    Words {
        x: parent.width - 76
        width: 76
        height: parent.height
        horizontalAlignment: Text.AlignRight
        text: root.row.show ? root.row.show(root.shown) : `${root.shown}${root.row.unit ? ` ${root.row.unit}` : ""}`
        font.capitalization: Font.MixedCase
    }
}
