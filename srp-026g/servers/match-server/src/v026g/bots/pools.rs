//! A bot's own health pools, as the HUD shows a player: the body, the head,
//! the legs, the hands, the pain and the infection of the world's
//! `Damage::part_health` (the body table's order, `fact-health-recovery.md`
//! §1.1: body 0, head 3, legs 6 and 7, hands 16 and 17, pain 18, infection
//! 19). The plays used the body alone (`PlaceView::health`, part 0); the
//! consumables (`plays/heal.rs`) treat the others too.
//!
//! Kept by the bot ([`super::Bot`]) from each trusted world ([`Pools::of_world`],
//! `game/driven.rs`), like its hurts ([`super::motor::Hurt`]): it is its own
//! state and nobody else's.

/// [Gap 4] A bot's own health for its decisions: with its pools known, the
/// lethal pool nearest its end ([`Pools::lethal_share`]); else `body`, the body pool alone (`PlaceView::health`).
pub(super) fn own_health(pools: Option<Pools>, body: f32) -> f32 {
    match pools {
        Some(pools) => pools.lethal_share(),
        None => body,
    }
}

/// The pools' most (`human_hit_params.options`, PROVEN).
pub(super) const BODY_MAX: f32 = 1.0;
pub(super) const HEAD_MAX: f32 = 0.4;
pub(super) const LIMB_MAX: f32 = 0.5;
pub(super) const PAIN_MAX: f32 = 1.0;
pub(super) const INFECTION_MAX: f32 = 1.0;

/// The world's `part_health` indexes.
const BODY: usize = 0;
const HEAD: usize = 3;
const LEGS: [usize; 2] = [6, 7];
const HANDS: [usize; 2] = [16, 17];
const PAIN: usize = 18;

/// What a world says is left of the pool that kills when it is empty, of a body's parts.
pub(crate) fn lethal_pool(part_health: &[f32]) -> Option<f32> {
    part_health.get(PAIN).copied()
}
const INFECTION: usize = 19;
/// The pools the body table has.
const PARTS: usize = 20;

/// A limb pool at or under this is broken (the worlds show 0, and 0.01-0.03
/// just after it mends, `motor::Hurt`).
pub(super) const LIMB_BROKEN: f32 = 0.005;

/// [Strong Bones] An arm's or a leg's most: the native [`LIMB_MAX`] and 10 % more a rank of 332 Strong Bones (the client's
/// `Skills::limb_health`, which `vostok/medical.rs` `initialize` applies to each limb pool's maximum and health at the body's
/// start; 0.75 at its five ranks). The world gives a pool's health, not its maximum: the bot's own kit says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LimbMax(f32);

impl LimbMax {
    /// No Strong Bones.
    pub(crate) const NATIVE: Self = Self(LIMB_MAX);
    /// Strong Bones' share of the native most a rank.
    const PER_RANK: f32 = 0.1;

    /// With Strong Bones at `rank`.
    pub(super) fn of_bones(rank: u32) -> Self {
        Self(LIMB_MAX * (1.0 + rank as f32 * Self::PER_RANK))
    }

    pub(super) fn get(self) -> f32 {
        self.0
    }

    /// [A313] A leg pool's term in the client's speed factor: -0.2 at exactly 0, -0.1 over 0 and under 20 % of this most, nothing
    /// above. The leg's speed node (`body_part::update_movement_speed_modifier` 0x32A9C0, PROVEN) takes the last threshold, in
    /// the config's order (20 %, 0), whose share of the pool's own most is over its health: the most (`medical_pool` +9Ch, which
    /// Strong Bones scales at the body's start) times the threshold at 0x32A9E8, against the health (+A0h) at 0x32A9EC; the 0
    /// threshold takes a health of exactly 0 (0x32A9F1..0x32AA01). At Strong Bones 5 a leg slows under 0.15, not 0.10.
    pub(super) fn leg_term(self, pool: f32) -> f32 {
        if pool <= 0.0 {
            -0.2
        } else if pool < Self::SLOWED_UNDER * self.0 {
            -0.1
        } else {
            0.0
        }
    }

    /// The leg's slowing threshold, a share of its most (`human_hit_params`, the movement node's 20 %).
    const SLOWED_UNDER: f32 = 0.2;
}

impl Default for LimbMax {
    fn default() -> Self {
        Self::NATIVE
    }
}

/// What a consumable treats; a limb group is both limbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pool {
    Body,
    Head,
    Legs,
    Hands,
    Pain,
    Infection,
}


#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pools {
    pub(super) body: f32,
    pub(super) head: f32,
    pub(super) legs: [f32; 2],
    pub(super) hands: [f32; 2],
    pub(super) pain: f32,
    pub(super) infection: f32,
    /// The limbs' most ([`LimbMax`]): what a whole arm or leg holds.
    pub(super) limb_max: LimbMax,
}

impl Pools {
    pub(super) const FULL: Self = Self {
        body: BODY_MAX,
        head: HEAD_MAX,
        legs: [LIMB_MAX; 2],
        hands: [LIMB_MAX; 2],
        pain: PAIN_MAX,
        infection: INFECTION_MAX,
        limb_max: LimbMax::NATIVE,
    };

    /// The body pool alone known (a bot whose world gave no more): the
    /// rest whole.
    pub(super) fn of_body(body: f32) -> Self {
        Self { body, ..Self::FULL }
    }

    /// From a world's `part_health`, the limbs' most `limb_max` (the body's own skills); none if it has not the pools.
    pub(crate) fn of_world(part_health: &[f32], limb_max: LimbMax) -> Option<Self> {
        if part_health.len() < PARTS {
            return None;
        }
        Some(Self {
            body: part_health[BODY],
            head: part_health[HEAD],
            legs: LEGS.map(|i| part_health[i]),
            hands: HANDS.map(|i| part_health[i]),
            pain: part_health[PAIN],
            infection: part_health[INFECTION],
            limb_max,
        })
    }

    /// A pool's most.
    fn max(&self, pool: Pool) -> f32 {
        match pool {
            Pool::Body => BODY_MAX,
            Pool::Head => HEAD_MAX,
            Pool::Legs | Pool::Hands => self.limb_max.get(),
            Pool::Pain => PAIN_MAX,
            Pool::Infection => INFECTION_MAX,
        }
    }

    /// Whether nothing is missing of any pool.
    pub(super) fn is_full(&self) -> bool {
        self.by_part().iter().all(|&(part, _)| {
            let pool = match part {
                BODY => Pool::Body,
                HEAD => Pool::Head,
                PAIN => Pool::Pain,
                INFECTION => Pool::Infection,
                part if LEGS.contains(&part) => Pool::Legs,
                _ => Pool::Hands,
            };
            self.missing(pool) == 0.0
        })
    }

    /// The missing share of a pool, `[0, 1]`: of a pair of limbs, the worse
    /// one's.
    pub(super) fn missing(&self, pool: Pool) -> f32 {
        let value = match pool {
            Pool::Body => self.body,
            Pool::Head => self.head,
            Pool::Legs => self.legs[0].min(self.legs[1]),
            Pool::Hands => self.hands[0].min(self.hands[1]),
            Pool::Pain => self.pain,
            Pool::Infection => self.infection,
        };
        (1.0 - value / self.max(pool)).clamp(0.0, 1.0)
    }

    /// [Gap 4] How far the body is from death: the least share left of the four lethal pools, the body (1.0), the head
    /// (0.4), the pain (1.0) and the infection (1.0), each of its most (`damage_model.md` "The 20 parts": a lethal pool
    /// at 0 is death, the death affect's only setter `on_affect` 0x2DA480). Every hit on any box takes from the pain
    /// pool, and the pain alone killed 3,491 of 5,994 bots (the body and the head not empty): the body pool alone is not
    /// the body's health.
    pub(super) fn lethal_share(&self) -> f32 {
        [
            self.body / BODY_MAX,
            self.head / HEAD_MAX,
            self.pain / PAIN_MAX,
            self.infection / INFECTION_MAX,
        ]
        .into_iter()
        .fold(1.0f32, f32::min)
        .clamp(0.0, 1.0)
    }

    /// [FT1] Each pool with its index in the body table (the world's `part_health`, the body data's
    /// `human_hit_params` order): the names the data's hit boxes feed are those parts' names.
    pub(super) fn by_part(&self) -> [(usize, f32); 8] {
        [
            (BODY, self.body),
            (HEAD, self.head),
            (LEGS[0], self.legs[0]),
            (LEGS[1], self.legs[1]),
            (HANDS[0], self.hands[0]),
            (HANDS[1], self.hands[1]),
            (PAIN, self.pain),
            (INFECTION, self.infection),
        ]
    }

    /// A limb of the pair is broken (its pool at 0).
    #[cfg(test)]
    fn limb_broken(&self) -> bool {
        self.legs
            .iter()
            .chain(&self.hands)
            .any(|&pool| pool <= LIMB_BROKEN)
    }

    /// `amount` added to a pool (each limb of a pair), up to its most.
    pub(super) fn add(&mut self, pool: Pool, amount: f32) {
        let most = self.max(pool);
        let up = |value: &mut f32| *value = (*value + amount).clamp(0.0, most);
        match pool {
            Pool::Body => up(&mut self.body),
            Pool::Head => up(&mut self.head),
            Pool::Legs => self.legs.iter_mut().for_each(up),
            Pool::Hands => self.hands.iter_mut().for_each(up),
            Pool::Pain => up(&mut self.pain),
            Pool::Infection => up(&mut self.infection),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [Gap 4] The health is the lethal pool nearest its end, each of its most: a full body with a low pain pool is
    /// that low; a head at half its 0.4 is 0.5; a broken limb is no lethal pool.
    #[test]
    fn the_health_is_the_lethal_pool_nearest_its_end() {
        assert_eq!(Pools::FULL.lethal_share(), 1.0);
        assert_eq!(Pools { pain: 0.25, ..Pools::FULL }.lethal_share(), 0.25);
        assert_eq!(Pools { head: 0.2, body: 0.8, ..Pools::FULL }.lethal_share(), 0.5);
        assert_eq!(Pools { infection: 0.1, ..Pools::FULL }.lethal_share(), 0.1);
        assert_eq!(Pools { legs: [0.0, 0.0], hands: [0.0, 0.5], ..Pools::FULL }.lethal_share(), 1.0);
        assert_eq!(Pools { body: 0.0, ..Pools::FULL }.lethal_share(), 0.0);
        // A decision's health: the pools' with the switch on and the pools known, else the body pool.
        let pained = Some(Pools { pain: 0.3, ..Pools::FULL });
        assert_eq!(own_health(pained, 0.9), 0.3);
        assert_eq!(own_health(None, 0.9), 0.9);
    }

    #[test]
    fn the_world_gives_the_pools_by_the_body_tables_order() {
        let mut parts = vec![1.0; PARTS];
        parts[BODY] = 0.6;
        parts[HEAD] = 0.1;
        parts[6] = 0.0;
        parts[7] = 0.25;
        parts[17] = 0.4;
        parts[PAIN] = 0.5;
        parts[INFECTION] = 0.9;
        let pools = Pools::of_world(&parts, LimbMax::NATIVE).unwrap();
        assert_eq!(pools.body, 0.6);
        assert!((pools.missing(Pool::Body) - 0.4).abs() < 1e-6);
        assert!((pools.missing(Pool::Head) - 0.75).abs() < 1e-6);
        assert_eq!(pools.missing(Pool::Legs), 1.0, "the worse leg");
        assert!((pools.missing(Pool::Hands) - 0.2).abs() < 1e-6);
        assert!(pools.limb_broken());
        assert!((pools.missing(Pool::Pain) - 0.5).abs() < 1e-6);
        assert!((pools.missing(Pool::Infection) - 0.1).abs() < 1e-6);
        assert_eq!(Pools::of_world(&parts[..19], LimbMax::NATIVE), None);
        assert!(!Pools::FULL.limb_broken());
        assert_eq!(Pools::FULL.missing(Pool::Body), 0.0);
    }

    #[test]
    fn adding_stops_at_the_pools_most() {
        let mut pools = Pools::of_body(0.4);
        pools.legs = [0.1, 0.5];
        pools.add(Pool::Body, 0.9);
        pools.add(Pool::Legs, 0.3);
        pools.add(Pool::Head, 0.2);
        assert_eq!(pools.body, 1.0);
        assert_eq!(pools.legs, [0.4, 0.5]);
        assert_eq!(pools.head, HEAD_MAX);
    }

    /// [Strong Bones] With 332 at five ranks a limb holds 0.75: a leg at 0.5 misses a third, a medicine's health fills it
    /// to 0.75; without the skill 0.5 is whole.
    #[test]
    fn strong_bones_raise_the_limbs_most() {
        assert_eq!(LimbMax::of_bones(0), LimbMax::NATIVE);
        let bones = LimbMax::of_bones(5);
        assert!((bones.get() - 0.75).abs() < 1e-6);
        let mut parts = vec![1.0; PARTS];
        parts[6] = 0.5;
        parts[7] = 0.75;
        parts[16] = 0.75;
        parts[17] = 0.75;
        let pools = Pools::of_world(&parts, bones).unwrap();
        assert!((pools.missing(Pool::Legs) - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(pools.missing(Pool::Hands), 0.0);
        let mut healed = pools;
        healed.add(Pool::Legs, 0.5);
        assert_eq!(healed.legs, [bones.get(); 2]);
        let native = Pools::of_world(&parts, LimbMax::NATIVE).unwrap();
        assert_eq!(native.missing(Pool::Legs), 0.0);
    }
}
