//! The danger of the map's regions to a side ([`RegionField`]): stamped by losses, heavy hits and known enemies, fading with time,
//! and each side's presence there.

use mapdata::Vec3;

use super::Loss;
use super::super::view::Place;

/// Half-life of per-region combat danger decay, seconds.
pub(super) const REGION_DANGER_HALF_LIFE_S: f32 = 20.0;
const REGION_TRACK_WINDOW_MS: u32 = 12_000;
const REGION_TRACK_STAMP_INTERVAL_MS: u32 = 1_000;
const REGION_DANGER_CAP: f32 = 8.0;

/// Compact per-region tactical field maintained on each 500 ms commander tick (`~1–2 KB`).
/// `enemy_danger` decays exponentially (~20 s half-life) and stamps teammate losses, heavy hits,
/// and fresh `Track::own` contacts; `friendly_presence` & `enemy_presence` rebuild each tick
/// with 1-hop neighbor bleed and zero raycasts.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RegionField {
    pub(crate) enemy_danger: Vec<f32>,
    pub(super) friendly_presence: Vec<f32>,
    pub(super) enemy_presence: Vec<f32>,
    last_decay_ms: Option<u32>,
    last_loss_ms: Option<u32>,
    last_hit_ms: Option<u32>,
    stamped_tracks: Vec<(Place, u32)>,
}

fn stamp_region(
    field: &mut [f32],
    regions: &mapdata::regions::Regions,
    region: u32,
    direct: f32,
    bleed: f32,
    cap: Option<f32>,
) {
    let add = |slot: &mut f32, delta: f32| {
        let next = *slot + delta;
        *slot = cap.map_or(next, |c| next.min(c));
    };
    if let Some(slot) = field.get_mut(region as usize) {
        add(slot, direct);
    }
    if bleed <= 0.0 {
        return;
    }
    let out = regions.out(region);
    for (i, &(nbr, _)) in out.iter().enumerate() {
        if nbr == region || out[..i].iter().any(|&(prev, _)| prev == nbr) {
            continue;
        }
        if let Some(slot) = field.get_mut(nbr as usize) {
            add(slot, bleed);
        }
    }
}

impl RegionField {
    /// Decayed enemy combat danger in `region_id` (O(1)).
    pub(super) fn region_danger(&self, region_id: u32) -> f32 {
        self.enemy_danger.get(region_id as usize).copied().unwrap_or(0.0)
    }

    /// Weak-side score (`enemy_danger - 0.5 * friendly_presence`) in `region_id` (O(1)).
    pub(super) fn weak_side_score(&self, region_id: u32) -> f32 {
        let danger = self.region_danger(region_id);
        let friendly = self.friendly_presence.get(region_id as usize).copied().unwrap_or(0.0);
        danger - 0.5 * friendly
    }

    /// Decay `enemy_danger`, rebuild `friendly_presence` & `enemy_presence`, and stamp new
    /// losses, heavy hits, and fresh enemy `Track::own` contacts with 1-hop neighbor bleed.
    pub(crate) fn update(
        &mut self,
        tactics: &super::super::tactics::Tactics,
        now: u32,
        friendlies: &[Vec3],
        tracks: &[(Place, Vec3, u32)],
        losses: &[Loss],
        heavy_hits: &[(Vec3, u32)],
    ) {
        let regions = tactics.regions();
        let n = regions.len();
        if n == 0 {
            return;
        }
        if self.enemy_danger.len() != n {
            self.enemy_danger.resize(n, 0.0);
            self.friendly_presence.resize(n, 0.0);
            self.enemy_presence.resize(n, 0.0);
        }
        if let Some(prev) = self.last_decay_ms
            && now > prev
        {
            let dt_s = (now - prev) as f32 / 1000.0;
            let decay = 0.5_f32.powf(dt_s / REGION_DANGER_HALF_LIFE_S);
            for d in &mut self.enemy_danger {
                *d *= decay;
            }
        }
        self.last_decay_ms = Some(now);
        self.friendly_presence.fill(0.0);
        self.enemy_presence.fill(0.0);

        let region_of = |at: Vec3| tactics.world.grid.locate(at, 3.0).map(|node| regions.of(node));
        for &at in friendlies {
            if let Some(r) = region_of(at) {
                stamp_region(&mut self.friendly_presence, regions, r, 1.0, 0.35, None);
            }
        }
        self.stamped_tracks
            .retain(|&(_, t)| now.saturating_sub(t) <= 15_000);
        for &(who, at, time) in tracks {
            if time > now || now.saturating_sub(time) > REGION_TRACK_WINDOW_MS {
                continue;
            }
            let Some(r) = region_of(at) else {
                continue;
            };
            stamp_region(&mut self.enemy_presence, regions, r, 1.0, 0.35, None);
            let should_stamp = match self.stamped_tracks.iter().position(|&(p, _)| p == who) {
                Some(idx) => {
                    let prev = self.stamped_tracks[idx].1;
                    if time > prev && time >= prev.saturating_add(REGION_TRACK_STAMP_INTERVAL_MS) {
                        self.stamped_tracks[idx].1 = time;
                        true
                    } else {
                        false
                    }
                }
                None => {
                    self.stamped_tracks.push((who, time));
                    true
                }
            };
            if should_stamp {
                stamp_region(&mut self.enemy_danger, regions, r, 0.6, 0.2, Some(REGION_DANGER_CAP));
            }
        }
        let mut max_loss = self.last_loss_ms;
        for loss in losses {
            if loss.time <= now && self.last_loss_ms.is_none_or(|prev| loss.time > prev) {
                if let Some(r) = region_of(loss.at) {
                    stamp_region(&mut self.enemy_danger, regions, r, 1.5, 0.5, Some(REGION_DANGER_CAP));
                }
                max_loss = Some(max_loss.map_or(loss.time, |m| m.max(loss.time)));
            }
        }
        self.last_loss_ms = max_loss;

        let mut max_hit = self.last_hit_ms;
        for &(at, time) in heavy_hits {
            if time <= now && self.last_hit_ms.is_none_or(|prev| time > prev) {
                if let Some(r) = region_of(at) {
                    stamp_region(&mut self.enemy_danger, regions, r, 0.9, 0.3, Some(REGION_DANGER_CAP));
                }
                max_hit = Some(max_hit.map_or(time, |m| m.max(time)));
            }
        }
        self.last_hit_ms = max_hit;
    }
}
