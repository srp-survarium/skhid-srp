//! Comparison of two live composites over the same scene. A thin HUD
//! can be missing and still score well over all two million pixels. Also
//! measure where either implementation actually changed the target.
#![forbid(unsafe_code)]

pub(crate) mod alignment;

type Pixel = [u8; 4];

#[derive(Default, Debug)]
pub(crate) struct Difference {
    pub pixels: usize,
    pub outside: usize,
    pub sum: u64,
    pub peak: u8,
    pub active: usize,
    pub active_sum: u64,
    pub original_only: usize,
    pub rust_only: usize,
    pub large: usize,
}

fn visible(before: Pixel, after: Pixel) -> bool {
    (0..3).any(|k| before[k].abs_diff(after[k]) > 8)
}

impl Difference {
    pub fn measure(before: &[Pixel], original: &[Pixel], rust: &[Pixel]) -> Option<Self> {
        if before.len() != original.len() || before.len() != rust.len() {
            return None;
        }
        let mut stats = Self {
            pixels: before.len(),
            ..Default::default()
        };
        for ((&base, &a), &b) in before.iter().zip(original).zip(rust) {
            let mut peak = 0;
            let mut sum = 0u64;
            for k in 0..3 {
                let delta = a[k].abs_diff(b[k]);
                sum += u64::from(delta);
                peak = peak.max(delta);
            }
            stats.peak = stats.peak.max(peak);
            stats.outside += usize::from(peak > 8);
            stats.large += usize::from(peak > 64);
            stats.sum += sum;
            let old = visible(base, a);
            let new = visible(base, b);
            if old || new {
                stats.active += 1;
                stats.active_sum += sum;
                stats.original_only += usize::from(!new);
                stats.rust_only += usize::from(!old);
            }
        }
        Some(stats)
    }

    pub fn mean(&self) -> f64 {
        self.sum as f64 / (3. * self.pixels.max(1) as f64)
    }

    pub fn active_mean(&self) -> f64 {
        self.active_sum as f64 / (3. * self.active.max(1) as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_and_alpha_do_not_hide_missing_controls() {
        let scene = [[10, 10, 10, 255]; 100];
        let mut old = scene;
        let mut new = scene;
        old[0] = [10, 100, 10, 255];
        new[1] = [10, 10, 100, 255];
        old[2] = [10, 10, 10, 0];
        old[3] = [90, 10, 10, 255];
        new[3] = [98, 10, 10, 255];
        new[4] = [11, 10, 10, 255];
        let stats = Difference::measure(&scene, &old, &new).unwrap();
        assert_eq!((stats.peak, stats.outside, stats.large), (90, 2, 2));
        assert_eq!(
            (stats.active, stats.original_only, stats.rust_only),
            (3, 1, 1)
        );
        assert_eq!(stats.mean(), 189. / 300.);
        assert_eq!(stats.active_mean(), 188. / 9.);
        assert!(Difference::measure(&scene, &old[..99], &new).is_none());
    }

    #[test]
    fn matching_empty_layers_have_no_visible_error() {
        let blank = [[12; 4]; 10];
        let stats = Difference::measure(&blank, &blank, &blank).unwrap();
        assert_eq!(stats.active, 0);
        assert_eq!(stats.mean(), 0.);
        assert_eq!(stats.active_mean(), 0.);
    }
}
