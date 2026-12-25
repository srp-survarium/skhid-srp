//! A line through points that somebody drew, in the game's configs (0.26g `curve_line_points<float,0>`, 0x25F30).

/// One of its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub x: f32,
    pub value: f32,
    /// How the line goes where it comes to the point, and where it leaves it.
    pub comes: f32,
    pub leaves: f32,
    /// Whether the line bends next to it.
    pub bends: bool,
}

/// Two points at one place have no line between them.
const APART: f32 = 1e-5;

/// The line's height at `x`: as at its ends beyond them, and `without` when it has no points. They go from left to right.
pub fn at(keys: impl DoubleEndedIterator<Item = Key> + Clone, x: f32, without: f32) -> f32 {
    let (Some(first), Some(last)) = (keys.clone().next(), keys.clone().next_back()) else { return without };
    if first.x >= x {
        return first.value;
    }
    if x >= last.x {
        return last.value;
    }
    let on = |(a, b): &(Key, Key)| a.x <= x && x <= b.x && (b.x - a.x).abs() > APART;
    keys.clone().zip(keys.skip(1)).find(on).map_or(without, |(a, b)| between(&a, &b, x))
}

fn between(a: &Key, b: &Key, x: f32) -> f32 {
    let s = (x - a.x) / (b.x - a.x);
    if !a.bends && !b.bends {
        return (1.0 - s) * a.value + s * b.value;
    }
    let square = s * s;
    let cube = square * s;
    let (twice, thrice) = (cube * 2.0, square * 3.0);
    let bent = (cube - square * 2.0 + s) * a.leaves + (cube - square) * b.comes;
    bent + (twice - thrice + 1.0) * a.value + (thrice - twice) * b.value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(x: f32, value: f32) -> Key {
        Key { x, value, comes: 0.0, leaves: 0.0, bends: false }
    }

    #[test]
    fn it_is_level_beyond_its_points() {
        let keys = [key(1.0, 4.0), key(3.0, 8.0)];
        assert_eq!([0.0, 1.0, 2.0, 3.0, 9.0].map(|x| at(keys.into_iter(), x, 7.0)), [4.0, 4.0, 6.0, 8.0, 8.0]);
        assert_eq!(at([key(1.0, 4.0)].into_iter(), 9.0, 7.0), 4.0);
        assert_eq!(at([].into_iter(), 9.0, 7.0), 7.0);
    }

    #[test]
    fn it_bends_where_one_of_two_points_says_so() {
        let bent = [Key { bends: true, ..key(0.0, 0.0) }, key(1.0, 1.0)];
        assert_eq!([0.25, 0.5, 0.75].map(|x| at(bent.into_iter(), x, 0.0)), [0.15625, 0.5, 0.84375]);
        let steep = [Key { leaves: 1.0, bends: true, ..key(0.0, 0.0) }, Key { comes: 1.0, ..key(1.0, 1.0) }];
        assert_eq!(at(steep.into_iter(), 0.25, 0.0), 0.25);
    }
}
