// SPDX-License-Identifier: GPL-3.0-or-later
//! Colours for numbers.

use scene::draws::Level;

/// Red, green, blue and nothing, from the lowest byte. Neighbours are far apart, and none is near the magenta of what is
/// not drawn.
pub fn of_number(number: usize) -> u32 {
    // Steps of irrational length never come back to where they were.
    let part = |step: f64| (number as f64 * step).fract();
    // From red at 0 over green at 2 to blue at 4.
    let hue = part(0.618_033_988_749_894_9) * 4.2;
    let shares = [
        (hue - 3.0).abs() - 1.0,
        2.0 - (hue - 2.0).abs(),
        2.0 - (hue - 4.0).abs(),
    ];
    let paleness = 0.45 * part(0.754_877_666_246_692_7);
    let light = 0.5 + 0.5 * part(0.569_840_290_998_053_3);
    pack(shares.map(|share| light * (paleness + (1.0 - paleness) * share.clamp(0.0, 1.0))))
}

pub fn of_level(level: Level) -> u32 {
    pack(match level {
        Level::Zero => [0.25, 0.75, 0.35],
        Level::One => [0.95, 0.85, 0.2],
        Level::Two => [0.9, 0.25, 0.15],
    })
}

fn pack(shares: [f64; 3]) -> u32 {
    let [red, green, blue] = shares.map(|share| (share * 255.0).round() as u8);
    u32::from_le_bytes([red, green, blue, 255])
}
