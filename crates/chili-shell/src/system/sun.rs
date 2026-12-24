//! Where the sun stands over the Earth, well enough for a picture: to a part of a degree.

/// The latitude and the longitude over which it stands, in radians, at this many seconds since 1970.
pub fn over(seconds: f64) -> [f32; 2] {
    // Days since the noon of the first day of 2000.
    let days = (seconds - 946_728_000.0) / 86_400.0;
    let mean = (280.460 + 0.985_647_4 * days).to_radians();
    let turn = (357.528 + 0.985_600_3 * days).to_radians();
    let along = mean + (1.915 * turn.sin() + 0.020 * (2.0 * turn).sin()).to_radians();
    let lean = 23.439_f64.to_radians();
    let up = (lean.sin() * along.sin()).asin();
    let right = (lean.cos() * along.sin()).atan2(along.cos());
    // The turn of the Earth against the stars.
    let stars = (280.460_618 + 360.985_647_4 * days).to_radians();
    [up as f32, around((right - stars) as f32)]
}

/// The same angle between -π and π.
pub fn around(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_where_the_almanac_says() {
        // The solstice of 2026 at the noon of Greenwich, and the equinox of March at 18:00.
        let [north, east] = over(1_797_854_400.0).map(f32::to_degrees);
        assert!((north + 23.44).abs() < 0.05 && east.abs() < 1.5, "{north} {east}");
        let [north, east] = over(1_774_029_600.0).map(f32::to_degrees);
        assert!(north.abs() < 0.3 && (east + 88.0).abs() < 1.5, "{north} {east}");
    }
}
