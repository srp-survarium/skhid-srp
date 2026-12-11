//! Timed batteries (mode 3): which charging stations are in play and where each battery comes, as the 0.26g game draws
//! them (`match_time_vi_spawn_rule`; `docs/notes/rules_and_score.md`, the stations). Every game computes this itself at
//! the rule's start, from the match's options; the server and the bench compute the same.
//!
//! - The rule's generator starts at the options' match id (the rule's constructor 0x3139DF). A step is
//!   `g = g * 0x08088405 + 1`; a draw below `n` is the high half of `g * n` (64 bits).
//! - The draw (0x315250, from the rule's cook 0x2F3D4E): `spawn_points_count` rounds of one step each. A round draws `r`
//!   below the weights (`spawners_weight`) of the stations not in play yet and walks those in the project's order: `r` not
//!   above a station's weight puts it in play, else `r` drops by that weight. The stations in play then switch their props
//!   on and are the minimap's station icons (`on_match_ready` 0x315450, `fill_match_hud_state` 0x315F70): what every
//!   player sees from the match's start.
//! - The batteries' places (0x314D50, then the rule's slot 20 at 0x315130): the spawners of the stations in play, station
//!   after station in the project's order, each station's in its own order; shuffled (0x3175C0: for each place `i` from
//!   the second, one step and a swap with the place drawn below `i + 1`); then walked again and again from the start,
//!   taking each spawner not taken yet whose station, counted with it, leaves the stations in play at most 2 apart, until
//!   every battery has one. Battery `k` comes at the `k`-th (the rule's tick 0x314957).

use crate::project::Station;

/// The game's generator of the rule (`m_spawner_random`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Generator(u32);

impl Generator {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    pub fn state(self) -> u32 {
        self.0
    }

    fn step(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(0x0808_8405).wrapping_add(1);
        self.0
    }

    /// One step, then a number below `n`.
    pub fn below(&mut self, n: u32) -> u32 {
        ((u64::from(self.step()) * u64::from(n)) >> 32) as u32
    }
}

/// What a match's draw gives: each station in play or not, battery `k`'s spawner, and the generator after the draw (what
/// the match's first worlds hold before a battery is due).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// By station, in the project's order.
    pub in_play: Vec<bool>,
    /// By battery, its spawner: an index into the map's battery spawners.
    pub spawners: Vec<u32>,
    pub generator: Generator,
}

/// The draw of a match whose options' match id is `match_id`, with `count` stations in play (`spawn_points_count`) and
/// `batteries` batteries (`victory_items_count`). `None` when a station's draw data is not known (a map data file older
/// than version 9), or when the stations in play cannot place every battery (no map does).
pub fn draw(stations: &[Station], match_id: u32, count: u32, batteries: usize) -> Option<Drawn> {
    let draws: Vec<_> = stations.iter().map(|station| station.draw.as_ref()).collect::<Option<_>>()?;
    let mut generator = Generator::new(match_id);
    let mut in_play = vec![false; stations.len()];
    // The game sums and takes away in 32 bits; no map's weights come near the wrap.
    let mut total: u32 = draws.iter().fold(0u32, |total, d| total.wrapping_add(d.weight));
    for _ in 0..count {
        let mut r = generator.below(total);
        for (index, draw) in draws.iter().enumerate() {
            if in_play[index] {
                continue;
            }
            if r <= draw.weight {
                in_play[index] = true;
                total = total.wrapping_sub(draw.weight);
                break;
            }
            r -= draw.weight;
        }
    }
    let mut pool: Vec<(usize, u32)> = draws
        .iter()
        .enumerate()
        .filter(|&(index, _)| in_play[index])
        .flat_map(|(index, draw)| draw.spawners.iter().map(move |&spawner| (index, spawner)))
        .collect();
    for i in 1..pool.len() {
        let j = generator.below(i as u32 + 1) as usize;
        pool.swap(i, j);
    }
    let mut counts = vec![0u32; stations.len()];
    let mut taken = vec![false; pool.len()];
    let mut spawners = Vec::with_capacity(batteries);
    while spawners.len() < batteries {
        let before = spawners.len();
        for (k, &(station, spawner)) in pool.iter().enumerate() {
            if spawners.len() == batteries {
                break;
            }
            if taken[k] {
                continue;
            }
            counts[station] += 1;
            let live = || counts.iter().zip(&in_play).filter(|&(_, &on)| on).map(|(&n, _)| n);
            let (most, least) = (live().max().unwrap_or(0), live().min().unwrap_or(0));
            if most - least <= 2 {
                spawners.push(spawner);
                taken[k] = true;
            } else {
                counts[station] -= 1;
            }
        }
        if spawners.len() == before {
            return None;
        }
    }
    Some(Drawn { in_play, spawners, generator })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;
    use crate::project::StationDraw;

    fn stations(weights: &[u32], spawners_each: u32) -> Vec<Station> {
        weights
            .iter()
            .enumerate()
            .map(|(i, &weight)| Station {
                position: Vec3::new(i as f32 * 10.0, 0.0, 0.0),
                draw: Some(StationDraw {
                    weight,
                    spawners: (0..spawners_each).map(|k| i as u32 * spawners_each + k).collect(),
                }),
            })
            .collect()
    }

    /// The step and the draw below `n` are the exe's (0x3153B0: `imul 0x8088405; inc; mul`, the high half).
    #[test]
    fn the_generator_is_the_games() {
        let mut g = Generator::new(1);
        assert_eq!(g.below(100), (((1u64 * 0x0808_8405 + 1) * 100) >> 32) as u32);
        assert_eq!(g.state(), 0x0808_8406);
        let mut wrap = Generator::new(u32::MAX);
        wrap.below(7);
        assert_eq!(wrap.state(), u32::MAX.wrapping_mul(0x0808_8405).wrapping_add(1));
    }

    /// Every station's batteries: `count` distinct stations in play, every battery at a spawner of one of them, none
    /// twice, the stations in play at most 2 batteries apart, and the generator stepped once a round and once a shuffle
    /// place.
    #[test]
    fn a_draw_puts_count_stations_in_play_and_places_every_battery_there() {
        for (weights, count) in [(&[5, 5, 10, 10][..], 3), (&[1, 1, 1][..], 3), (&[1, 1, 1, 1, 1][..], 3), (&[1, 1][..], 2)] {
            let map = stations(weights, 6);
            for seed in [0u32, 1, 0xDEAD_BEEF, 123_456_789, u32::MAX] {
                let drawn = draw(&map, seed, count, 10).unwrap();
                assert_eq!(drawn.in_play.iter().filter(|&&on| on).count(), count as usize, "{weights:?} {seed}");
                assert_eq!(drawn.spawners.len(), 10);
                let mut seen = drawn.spawners.clone();
                seen.sort_unstable();
                seen.dedup();
                assert_eq!(seen.len(), 10, "no spawner twice");
                let mut per = vec![0u32; weights.len()];
                for &spawner in &drawn.spawners {
                    let station = (spawner / 6) as usize;
                    assert!(drawn.in_play[station], "{weights:?} {seed}: a battery at a station not in play");
                    per[station] += 1;
                }
                let live: Vec<u32> = per.iter().zip(&drawn.in_play).filter(|&(_, &on)| on).map(|(&n, _)| n).collect();
                assert!(live.iter().max().unwrap() - live.iter().min().unwrap() <= 2, "{per:?}");
                let mut g = Generator::new(seed);
                for _ in 0..count + 6 * count - 1 {
                    g.below(1);
                }
                assert_eq!(drawn.generator, g, "one step a round and one a shuffle place");
            }
        }
    }

    /// The weights count: on many seeds a station of weight 10 is in play more often than one of 5.
    #[test]
    fn heavier_stations_are_in_play_more_often() {
        let map = stations(&[5, 5, 10, 10], 6);
        let mut times = [0u32; 4];
        for seed in 0..4000u32 {
            let drawn = draw(&map, seed.wrapping_mul(2_654_435_761), 3, 10).unwrap();
            for (i, &on) in drawn.in_play.iter().enumerate() {
                times[i] += u32::from(on);
            }
        }
        assert!(times[2] > times[0] && times[3] > times[1], "{times:?}");
    }

    /// No draw without every station's data (an older map file).
    #[test]
    fn no_draw_without_the_data() {
        let mut map = stations(&[1, 1, 1], 6);
        map[1].draw = None;
        assert_eq!(draw(&map, 7, 3, 10), None);
    }
}
