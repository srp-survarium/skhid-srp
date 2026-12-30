// SPDX-License-Identifier: GPL-3.0-or-later
//! Numbers that look random and are the same in every run (SplitMix64).

pub struct Random(u64);

impl Random {
    /// Its own row of numbers for each `name`.
    pub fn of(name: &str) -> Self {
        // FNV-1a.
        Self(name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        }))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// From 0, which it can be, to 1, which it cannot.
    pub fn share(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + self.share() * (high - low)
    }

    /// Below `count`.
    pub fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }

    pub fn one_of<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }

    pub fn coin(&mut self) -> bool {
        self.next() >> 63 == 1
    }

    /// What a byte of a texture or a vertex is read as.
    pub fn byte(&mut self) -> f32 {
        self.below(256) as f32 / 255.0
    }

    /// The axes of a frame turned any way: three rows of length 1, square to each other.
    pub fn turn(&mut self) -> [[f64; 3]; 3] {
        loop {
            let q: [f64; 4] = std::array::from_fn(|_| self.between(-1.0, 1.0));
            let square: f64 = q.iter().map(|x| x * x).sum();
            if !(0.01..=1.0).contains(&square) {
                continue;
            }
            let [w, x, y, z] = q.map(|part| part / square.sqrt());
            return [
                [
                    1.0 - 2.0 * (y * y + z * z),
                    2.0 * (x * y - z * w),
                    2.0 * (x * z + y * w),
                ],
                [
                    2.0 * (x * y + z * w),
                    1.0 - 2.0 * (x * x + z * z),
                    2.0 * (y * z - x * w),
                ],
                [
                    2.0 * (x * z - y * w),
                    2.0 * (y * z + x * w),
                    1.0 - 2.0 * (x * x + y * y),
                ],
            ];
        }
    }

    /// Axes turned by quarters. It only changes the order and the signs of a vector's numbers, so nothing is rounded.
    pub fn quarter_turn(&mut self) -> [[f64; 3]; 3] {
        let first = self.below(3);
        let second = (first + 1 + self.below(2)) % 3;
        let mut along = |axis: usize| {
            let mut row = [0.0; 3];
            row[axis] = if self.coin() { 1.0 } else { -1.0 };
            row
        };
        let (x, y) = (along(first), along(second));
        [x, y, cross(x, y)]
    }
}

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Coordinate `i` of the result is `rows[i] · v`.
pub fn turned(rows: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    rows.map(|row| dot(row, v))
}

pub fn transposed(rows: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| rows[j][i]))
}
