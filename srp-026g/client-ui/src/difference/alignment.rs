//! Locate a displaced control without capturing screenshots or text.
//! For the four cells with the most high-error pixels, compare the UI's
//! contribution above the game scene in a small range of translations.
//! An offset is the displacement of Rust relative to the original.
#![forbid(unsafe_code)]

use super::Pixel;

const COLUMNS: usize = 6;
const ROWS: usize = 4;
const CELLS: usize = COLUMNS * ROWS;
const RADIUS: usize = 6;
const BUDGET: usize = 2048;

#[derive(Clone, Debug)]
pub(crate) struct Alignment {
    pub cell: (usize, usize),
    pub large: usize,
    pub all: Shift,
    pub bright: Shift,
    pub amount: (u64, u64),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Shift {
    pub offset: (i32, i32),
    pub improvement: usize,
}

struct Scene<'a> {
    base: &'a [Pixel],
    old: &'a [Pixel],
    rust: &'a [Pixel],
}

impl Scene<'_> {
    fn difference(&self, i: usize, j: usize) -> u64 {
        let mut sum = 0;
        for k in 0..3 {
            let a = i16::from(self.old[i][k]) - i16::from(self.base[i][k]);
            let b = i16::from(self.rust[j][k]) - i16::from(self.base[j][k]);
            sum += u64::from(a.abs_diff(b));
        }
        sum
    }

    fn active(&self, i: usize) -> bool {
        (0..3).any(|k| {
            self.old[i][k].abs_diff(self.base[i][k]) > 18
                || self.rust[i][k].abs_diff(self.base[i][k]) > 18
        })
    }
}

fn align(selected: &[usize], width: usize, diff: impl Fn(usize, usize) -> u64) -> Shift {
    let original = selected.iter().map(|&p| 2 * diff(p, p)).sum::<u64>();
    if original == 0 {
        return Shift::default();
    }
    let mut best = original;
    let mut offset = (0, 0);
    // Use the two directions to charge for missing features on
    // either side. Testing only mismatching pixels favours shifting
    // even a correctly aligned antialiased edge.
    for dy in -(RADIUS as i32)..=RADIUS as i32 {
        for dx in -(RADIUS as i32)..=RADIUS as i32 {
            let delta = dy as isize * width as isize + dx as isize;
            let mut score = 0;
            for &p in selected {
                score +=
                    diff(p, p.wrapping_add_signed(delta)) + diff(p.wrapping_add_signed(-delta), p);
                if score >= best {
                    break;
                }
            }
            if score < best {
                best = score;
                offset = (dx, dy);
            }
        }
    }

    Shift {
        offset,
        improvement: ((original - best) * 100 / original) as usize,
    }
}

fn highlight(background: Pixel, pixel: Pixel) -> u8 {
    if super::visible(background, pixel) {
        pixel[0].max(pixel[1]).max(pixel[2]).saturating_sub(96)
    } else {
        0
    }
}

pub(crate) fn measure(
    base: &[Pixel],
    old: &[Pixel],
    rust: &[Pixel],
    width: usize,
) -> Vec<Alignment> {
    if width <= 2 * RADIUS
        || base.len() != old.len()
        || base.len() != rust.len()
        || !base.len().is_multiple_of(width)
        || base.len() / width <= 2 * RADIUS
    {
        return Vec::new();
    }
    let scene = Scene { base, old, rust };
    let height = base.len() / width;
    let ink = base
        .iter()
        .enumerate()
        .map(|(i, &bg)| [highlight(bg, old[i]), highlight(bg, rust[i])])
        .collect::<Vec<_>>();
    let mut counts = [0usize; CELLS];
    for (pos, (x, y)) in old.iter().zip(rust).enumerate() {
        if (0..3).any(|k| x[k].abs_diff(y[k]) > 64) {
            let cell = (pos / width * ROWS / height) * COLUMNS + (pos % width) * COLUMNS / width;
            counts[cell] += 1;
        }
    }
    let mut cells = std::array::from_fn::<_, CELLS, _>(|i| i);
    cells.sort_by_key(|i| std::cmp::Reverse(counts[*i]));
    let mut results = Vec::new();
    for index in cells.into_iter().take(4) {
        if counts[index] < 32 {
            break;
        }
        let col = index % COLUMNS;
        let row = index / COLUMNS;
        let x = (width * col).div_ceil(COLUMNS).max(RADIUS)
            ..(width * (col + 1)).div_ceil(COLUMNS).min(width - RADIUS);
        let y = (height * row).div_ceil(ROWS).max(RADIUS)
            ..(height * (row + 1)).div_ceil(ROWS).min(height - RADIUS);
        let points = || {
            y.clone()
                .flat_map(|j| x.clone().map(move |i| j * width + i))
                .filter(|&p| scene.active(p))
        };
        let stride = points().count().div_ceil(BUDGET).max(1);
        let selected = points().step_by(stride).collect::<Vec<_>>();
        let all = align(&selected, width, |a, b| scene.difference(a, b));
        // A button can be exactly in place and still have the wrong
        // text metrics. Measure light marks over dark surfaces separately.
        let mut amount = (0, 0);
        let highlights = points()
            .filter(|&p| {
                let (a, b) = (ink[p][0], ink[p][1]);
                amount.0 += u64::from(a);
                amount.1 += u64::from(b);
                a != 0 || b != 0
            })
            .collect::<Vec<_>>();
        let step = highlights.len().div_ceil(BUDGET).max(1);
        let selection = highlights.into_iter().step_by(step).collect::<Vec<_>>();
        let bright = align(&selection, width, |a, b| {
            u64::from(ink[a][0].abs_diff(ink[b][1]))
        });
        results.push(Alignment {
            cell: (col, row),
            large: counts[index],
            all,
            bright,
            amount,
        });
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offset_uses_scene_subtraction_and_preserves_sign() {
        let (w, h) = (320, 180);
        let base = (0..w * h).map(|p| [(p % 83) as u8; 4]).collect::<Vec<_>>();
        let mut old = base.clone();
        let mut rust = base.clone();
        for row in 61..74 {
            for col in 268..287 {
                let i = row * w + col;
                if col % 3 == 0 || row % 5 == 1 {
                    old[i][1] += 160;
                    rust[i + 3 * w - 2][1] += 160;
                }
            }
        }
        let result = measure(&base, &old, &rust, w);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].cell, (5, 1));
        assert!(result[0].large > 100);
        assert_eq!(result[0].all.offset, (-2, 3));
        assert_eq!(result[0].all.improvement, 100);
        assert_eq!(result[0].bright.offset, (-2, 3));
        assert!(result[0].amount.0 > 0);
        assert!(measure(&base, &old, &old, w).is_empty());
        assert!(measure(&base, &old, &rust, 0).is_empty());
        assert!(measure(&base, &old[..32], &rust, w).is_empty());
    }
}
