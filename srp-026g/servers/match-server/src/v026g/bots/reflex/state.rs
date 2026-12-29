//! [`super::Reflex`]'s state, by what it is about: each struct is one field of `Reflex`.

use mapdata::Vec3;

use super::super::alert::Mark;
use super::super::guns::{Arms, GunReads, Hands, Kept, LoopEnd, ModCounts};
use super::super::plays::heal::Wish as HealWish;
use super::super::recoil::{Cadence, Recoil};
use super::super::view::{Heard, Place};
use super::super::worth::{Known, WorthStats};
use super::CombatTempo;
use super::aim::{FireAim, Lapse, SightsUp, SightsYield};
use super::cover::{Cover, HealNote, ReloadCover};
use super::gates::Gates;
use super::grenade::{HeldFragShare, Throw};
use super::gun::ReloadNote;
use super::legs::Push;
use super::matchup::{HitBy, LatestHit, OutrangedBy};
use super::smoke::{CloudHolding, PincerEnd, PincerHolding, SmokeThrowing};
use super::stats::{
    BurstStats, EmptyReloads, FiredBurst, GrenadeStats, OpenBurst, OutrangedStats, ReloadCoverStats, StrafeStats,
    ThroughStats,
};
use super::target::{Camp, Threat};
#[cfg(test)]
use super::smoke::CrossingWatch;

/// Whom it fights: the target, when it took or lost him, when an enemy was last seen. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexEngage {
    pub(super) target: Option<Place>,
    /// When it took the target.
    pub(super) since: u32,
    /// No shot at the target before this: noticed + the reaction delay.
    pub(super) first_shot_at: u32,
    /// [measure] The target whose sights were last up; the last target
    /// lost and when; whether the present one was taken again within
    /// [`LOST_MS`] of losing it.
    pub(super) aimed_target: Option<Place>,
    pub(super) lost: Option<(Place, u32)>,
    pub(super) reacquired: bool,
    /// An enemy last seen (a seen track) at.
    pub(super) last_seen: u32,
}

/// What the enemies it knows of are worth shooting first. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexWorth {
    /// What the team's knowledge made of each enemy at the last think ([`Known`]).
    pub(super) known: Vec<Known>,
    /// [measure] What the worth and the push did this life, and the bot notes owed
    /// ([`Reflex::take_worth_notes`]).
    pub(super) worth_stats: WorthStats,
    pub(super) worth_notes: Vec<String>,
}

/// The enemies it does not shoot at: [Gap 8] those who cannot be hurt now, and those it is not to wake. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexProtection {
    /// [Gap 8] Enemies that cannot be hurt and until when (exclusive), as the last world gave them.
    pub(super) protected: Vec<(Place, u32)>,
    /// [Gap 8] [measure] Ticks a shot was held off a protected target.
    pub(super) protected_held: u32,
    /// Enemies whom it must not wake, with a shot or a grenade: they have noticed nobody.
    pub(super) unaware: Vec<Place>,
    /// [patch 179] [measure] Its protected enemies that truly fired in their life (the bench's count only).
    #[cfg(test)]
    pub(super) shooters: Vec<Place>,
}

/// The aim at the target: its error and wander, the sights, the parts of him that show. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexAim {
    /// The error drawn for this target, radians (yaw, pitch).
    pub(super) error: (f32, f32),
    /// Optional multiplier on aim error and wander (`None`: 1.0).
    pub(super) spread: Option<super::super::tuning::Positive>,
    /// Enables brief hit-induced panic bloom on aim spread (mission enemies only).
    pub(super) panic_bloom: bool,
    /// [measure] Its own numbers at its last shot ([`FireAim`], A228).
    pub(super) fire_aim: Option<FireAim>,
    /// [measure] [A241] Its ticks with the trigger held and the aim sway taken back (`aim_sway_counter`; an automatic fires at
    /// its own cadence, about every other tick), and the degrees taken back in all.
    pub(super) sway_taken: (u32, f32),
    /// [A241] Whether the client sways its aimed automatic shots, as its host says ([`Reflex::set_client_sway`]).
    pub(super) client_sway: super::super::recoil::ClientSway,
    /// [A302 camper calibration, bench only] Since when the stand-in camper holds his scope (`SRP_BENCH_CAMPER_SCOPED`).
    #[cfg(test)]
    pub(super) bench_scoped_since: Option<u32>,
    /// The aim's slow wander about the target, radians (yaw, pitch).
    pub(super) wander: (f32, f32),
    /// Drawn per target: it aims down the sights nearer than `ads_near_m`.
    pub(super) ads_near: bool,
    /// Since when its aim is pressed (`CombatTuning::aim_in_first`).
    pub(super) aim_since: Option<u32>,
    /// [aimpoint] The target's parts that show, the view's line
    /// ([`Reflex::look`]).
    pub(super) sight: super::super::aimpoint::Sight,
    /// The last tick's lapse of the target's sight, if it was one
    /// ([`Reflex::take_lapse`]).
    pub(super) lapse: Option<Lapse>,
}

/// The bursts: how long it fires and pauses, and their counts and records. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexBurst {
    pub(super) burst_until: u32,
    pub(super) pause_until: u32,
    /// [measure] [range-fire] Its bursts begun this life ([`BurstStats`]), and the last one's note for the trace.
    pub(super) burst_stats: BurstStats,
    pub(super) burst_note: Option<serde_json::Value>,
    /// [measure] [range-fire] The burst begun last, until the next begins: its class and band, its first tick and the tick it
    /// last pressed the trigger (`BurstStats::realised_ms`).
    pub(super) burst_open: Option<OpenBurst>,
    /// [TR2] [measure] With `tracing`: the burst being fired now ([`FiredBurst`]), and the records of those that ended,
    /// for the trace ([`Reflex::take_fired_notes`]).
    pub(super) fired_burst: Option<FiredBurst>,
    pub(super) fired_notes: Vec<serde_json::Value>,
}

/// The trigger: the press under way, the shots counted, whom they went at and whom it held fire for. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexShot {
    /// The last tick it fired, and at whom: a spray into smoke is only fire already going ([`SPRAY_FIRING_MS`]).
    pub(super) last_fire: Option<(Place, u32)>,
    /// [accuracy] The target of its last trigger press (by any path), and the rounds its shots fired at each target, by
    /// tick, until [`Reflex::take_rounds_at`]: counts only, nothing decides by them (`accuracy.rs`).
    pub(super) fire_target: Option<Place>,
    pub(super) rounds_at: super::super::accuracy::RoundsAt,
    /// The enemy and the time it last fired at him: the team's hit marker on him
    /// ([`Reflex::fired_at`]).
    pub(super) last_fired: Option<(Place, u32)>,
    /// An automatic weapon: the trigger held this long without a break,
    /// ms (its shots, [`super::super::guns::Gun::shots_held`]).
    pub(super) held_ms: u32,
    /// A one-round-a-press weapon: the present press is held until this;
    /// the next press not before `next_press`.
    pub(super) press_until: u32,
    pub(super) next_press: u32,
    /// The rounds the trigger counted and when ([`Reflex::hold_fire`]).
    pub(super) fired: (u32, u32),
    /// [friends] The teammate it held fire for at its last tick.
    pub(super) held_for: Option<super::super::friends::Held>,
}

/// The short bursts at the edge an enemy was last seen at (`suppress_edge`). Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexSuppress {
    /// `suppress_edge` state per `(enemy_place, last_seen_at)` episode (`<= 2` short bursts).
    pub(super) suppress_episode: Option<(Place, u32)>,
    pub(super) suppress_bursts: u8,
    pub(super) suppress_burst: Option<(u32, u32)>,
    pub(super) suppress_next_at: u32,
}

/// The fire through cover. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexThrough {
    /// The bullet the bot's cover tests go by, as the last think had it (`Situation::cover`): fire through cover asks the
    /// share of a shot's damage that reaches a place.
    pub(super) cover_rule: Option<super::super::tuning::CoverRule>,
    /// When the last burst of fire through cover began ([`CombatTuning::fire_through_gap_ms`] between two); none yet this life.
    pub(super) through_at: Option<u32>,
    /// [measure] What fire through cover did this life.
    pub(super) through_stats: ThroughStats,
}

/// Where it looks besides its target: sounds, threats, callouts, watched angles. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexLook {
    /// A heard shot to turn to, and until when.
    pub(super) sound: Option<(Vec3, u32)>,
    /// A threat looked at even with a target, and when the next may come.
    pub(super) threat: Option<Threat>,
    pub(super) next_threat: u32,
    /// Play 6: the next turn to a heard shot not before this.
    pub(super) next_sound: u32,
    /// A glance with no target (a callout), and until when; the next not
    /// before `next_told`; the team's "shot from there" callouts up to
    /// this time were weighed.
    pub(super) glance: Option<(Vec3, u32)>,
    pub(super) next_told: u32,
    pub(super) told_until: u32,
    /// Enemies seen holding an angle: who, where, when.
    pub(super) held: Vec<(Place, Vec3, u32)>,
    pub(super) camps: Vec<Camp>,
    /// The partner's death spot to watch, until when.
    pub(super) trade: Option<(Vec3, u32)>,
    /// The thing that a mission's order has it destroy by fire ([`Reflex::set_mark`]).
    pub(super) mark: Option<Mark>,
}

/// [A393] The sights up at a heard or told enemy. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexSightsUp {
    /// [A393] Sights up at a heard or told enemy: the last tick they were (a new start logs a line when a second has
    /// gone since), and the debug lines ([`Reflex::take_debug_notes`]).
    pub(super) sights_up_last: Option<u32>,
    /// [A393, fix-move] The enemy the think picked for the sights up ([`Reflex::set_sights_up`]); none: none at the last corner.
    pub(super) sights_up_pick: Option<SightsUp>,
    /// [fix-move] Why the sights-up aim yields this tick ([`Reflex::set_sights_yield`]); none: it does not.
    pub(super) sights_yield: Option<SightsYield>,
}

/// The smokes: the throw under way, what this life threw, the aim at a target lost behind one. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexSmoke {
    /// The aim's last fresh look found its target behind smoke, or the senses lost him to leaves; the aim sprays at the last point seen now (each
    /// a note when it begins); the notes not yet taken.
    pub(super) smoke_lost: bool,
    pub(super) spraying: bool,
    pub(super) smoke_notes: Vec<String>,
    /// [smoke] The quick-use key that throws a smoke from the kit now, where the pockets are known; the smoke throw
    /// under way.
    pub(super) smoke_key: Option<u32>,
    pub(super) smoke_throw: Option<SmokeThrowing>,
    /// Cooldown after a pre-press smoke re-verification abort so `think` does not immediately restart
    /// the same blocked smoke and stall the bot in a stop-abort loop.
    pub(super) smoke_abort_until: u32,
    /// [A208, the bench's] The last thrown smoke's crossing.
    #[cfg(test)]
    pub(super) crossing_watch: Option<CrossingWatch>,
    /// [smoke] The lane smokes and the sniper smokes begun this life (`smoke.lanes_a_life`, `smoke.snipers_a_life`; the
    /// reflex is made anew each life).
    pub(super) lane_smokes: u32,
    pub(super) sniper_smokes: u32,
    /// Team smoke tuning cached by [`Reflex::look_through`] so [`Reflex::fire_through`] checks live smoke clouds.
    pub(super) smoke_tuning: super::super::tuning::SmokeTuning,
}

/// The holds it stands at: for a cloud, at a pincer's stage. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexWait {
    /// [A208] A hold for a cloud under way.
    pub(super) cloud_hold: Option<CloudHolding>,
    /// [A208] The crossing of the last hold that ended and when: a mate's cloud holds it there no second time.
    pub(super) hold_ended: Option<(Vec3, u32)>,
    /// [patch 180] Cloud holds ended because the bot stood in a toxic cloud (`smoke::HoldEnd::Toxic`), for the match-end
    /// smoke line.
    pub(super) toxic_hold_ends: u32,
    /// [pincer] A hold at a pincer's stage under way (`lane_draw::pincer`).
    pub(super) pincer_hold: Option<PincerHolding>,
    /// [pincer] How the last hold at a stage ended and how long it held, ms, not yet taken by the drive.
    pub(super) pincer_ended: Option<(PincerEnd, u32)>,
}

/// The matchup of its weapon with the enemy's: who outranges it, and the band it fights in. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexOutrange {
    /// [smoke] The enemy that outranges its weapon (play 11's matchup: a sniper by his kind, [FT1] any by the fact),
    /// retained for [`OUTRANGED_MEMORY_MS`] with the posture sensed when seen.
    pub(super) outranged_by: Option<OutrangedBy>,
    /// [FT1] No break of sight for the outranged rule before this think, ms ([`OUTRANGED_AGAIN_MS`]).
    pub(super) next_outranged: u32,
    pub(super) band: Option<(f32, f32)>,
    /// A step into the band.
    pub(super) range_step: Option<Vec3>,
    /// [measure] What the outranged rule saw and did this life.
    pub(super) outranged_stats: OutrangedStats,
}

/// The hits it took and its health. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexHit {
    /// Hit with no shooter sensed: where it stood and the marker's
    /// direction, for its team's callout ([`Reflex::take_hit_note`]).
    pub(super) hit_note: Option<(Vec3, f32)>,
    /// [threat.concede, item 15] Its last hit from a shooter it sensed ([`Reflex::last_hit`]).
    pub(super) last_hit: Option<super::super::concede::Hit>,
    /// [FT1] The shooter sensed at its last hit ([`Reflex::threats`]).
    pub(super) hit_by: Option<HitBy>,
    /// [FT2] The shooter sensed at its latest hit, a graze too ([`Reflex::keep_hit`]).
    pub(super) latest_hit: Option<LatestHit>,
    /// Its health at the last think.
    pub(super) health: Option<f32>,
    /// [FT1] Its pools at the last think ([`Situation::pools`], or the body pool alone).
    pub(super) pools: Option<(u32, super::super::pools::Pools)>,
    /// Last enemy hit timestamp (`HitSource::EnemyOnly`) already acted on in `think_with`.
    pub(super) seen_enemy_hit_at: Option<u32>,
    /// The last think that saw its health drop ([`CombatTuning::hit_drop`]):
    /// for `hit_shot_ms` after it the trigger's range is the ceiling, not
    /// the weapon class's ([`CombatTuning::range_by_weapon`]), so a bot hit
    /// from beyond its range may answer.
    pub(super) hit_at: Option<u32>,
    /// The time of the last bullet that hit it, a limb's too (the world's `m_last_hit_time_ms`): `hit_at` sees only a fall of the
    /// body's health.
    pub(super) bullet_hit_at: Option<u32>,
}

/// What its legs do in the duel: the push on a hurt or busy enemy, the hide and the peek. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexManeuver {
    pub(super) duel_until: u32,
    /// The sounds it has weighed for one that tells of a busy man ([`Reflex::punish`]).
    pub(super) weighed: Heard,
    pub(super) push: Option<Push>,
    pub(super) cover: Cover,
    /// The spot it last fought from (play 7: not again next).
    pub(super) last_peek: Option<Vec3>,
}

/// Its body while it fires: the side step and the crouch, the sprint and the jump it last sent. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexFootwork {
    /// [`CombatTuning::gate_from_client`] The last tick it sent the sprint, ms.
    pub(super) sprinted_at: Option<u32>,
    /// [`CombatTuning::gate_from_client`] The tick it last pressed the jump, ms.
    pub(super) jumped_at: Option<u32>,
    pub(super) strafe_stats: StrafeStats,
    /// Drawn per target: it crouches to fire (`FireTuning::crouch_chance`).
    pub(super) crouch_fire: bool,
    /// Brief off-head-level crouch-peek window on first contact against an active `HeldLine` shooter.
    pub(super) anti_preaim_until: Option<u32>,
    /// Drawn per target: it side-steps while it fires (`FireTuning::strafe_chance`).
    pub(super) strafe_fire: bool,
    /// The side step: the key held (0: still) and until when.
    pub(super) strafe: u32,
    pub(super) strafe_until: u32,
    /// The last way it stepped, to step the other way next.
    pub(super) strafe_last: u32,
}

/// The enemies it calls out with the spot key. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexSpotting {
    /// He is one who presses no spot key (set by the think before each reflex think).
    pub(super) keeps_quiet: bool,
    pub(super) spot_pending: Option<Place>,
    pub(super) last_spot: Option<u32>,
    pub(super) spotted: Vec<(Place, u32)>,
}

impl ReflexSpotting {
    /// Whether it presses the key at `who`, who is in its crosshair: it has him to call out, and its last press is `cooldown_ms` past.
    pub(super) fn calls_out(&mut self, who: Place, now: u32, cooldown_ms: u32) -> bool {
        let may = !self.keeps_quiet && self.last_spot.is_none_or(|last| now >= last + cooldown_ms);
        if !may || self.spot_pending != Some(who) {
            return false;
        }
        self.last_spot = Some(now);
        self.spotted.retain(|&(spotted, _)| spotted != who);
        self.spotted.push((who, now));
        self.spot_pending = None;
        true
    }
}

/// The fragmentation grenades: the throw under way, the rolls, the orders and the claims. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexGrenade {
    /// [fix-team 5 T7] The held-spot frag's share (set by the think before each reflex think).
    pub(super) held_frag_share: HeldFragShare,
    /// Nothing is thrown now ([`Reflex::hold_throws`], set by the think before each reflex think).
    pub(super) on_hold: bool,
    pub(super) throw: Option<Throw>,
    pub(super) thrown: u8,
    pub(super) next_grenade_roll: u32,
    /// The fragmentation grenades the kit holds now, where known (`Throws::frags_left`, set each poll); none where not.
    pub(super) frags_left: Option<u16>,
    /// The kit's grenade throw power (modifier 27's sum, `Throws::throw_power`, set each poll; 0 where not read): its throws
    /// fly at `throw_power x max(0, 1 + this)` ([`super::Reflex::frag_grenade`]).
    pub(super) throw_power: f32,
    /// Rolls for a grenade refused because the kit held no frag (`grenade_kit_cap`), this life.
    pub(super) refused_no_frag: u32,
    /// [measure] What the grenade logic did this life ([`GrenadeStats`]).
    pub(super) grenade_stats: GrenadeStats,
    /// A grenade decided on at this place, for the team's claim
    /// ([`Reflex::take_throw_claim`]).
    pub(super) throw_claim: Option<Vec3>,
    /// [A170] The shooters of the held spots the last roll offered as places (the note of a throw at one names its shooter).
    pub(super) spot_shooters: Vec<(Vec3, Place, u32)>,
    /// When the last grenade was let go.
    pub(super) last_throw: Option<u32>,
    /// The place of the grenade let go since the last think, for the match's counts ([`Reflex::take_let_go`]).
    pub(super) let_go_at: Option<Vec3>,
    /// [play 20] Throws made and given up since the last think, for the
    /// bot's notes ([`Reflex::take_throw_notes`]).
    pub(super) throw_notes: Vec<String>,
    /// [A391] Until when a Breach's go asked this crosser to throw first: its grenade roll is not paced meanwhile, so the
    /// A170 held-spot throw (`grenade_at_held`) goes at the go, not at the next paced roll ([`Reflex::throw_first_at`]).
    pub(super) breach_throw_until: Option<u32>,
    /// Explicit frag execute target and deadline set by [`Reflex::throw_first_at`].
    pub(super) throw_order: Option<(Vec3, u32)>,
    /// Frag released toward a held spot or position: `(spot_id, target_at, blast_at)`, taken by `think::react`.
    pub(super) flushed_frag: Option<(Option<u32>, Vec3, u32)>,
}

/// The heal habit. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(crate) struct ReflexHeal {
    /// The heal habit ([`super::super::plays::heal::wish`]): what `drive` asked for
    /// this tick, taken by [`Reflex::tick`], which presses the key.
    pub(super) heal_wish: Option<HealWish>,
    /// The cover walk owed to the press just made, and when it was made:
    /// begun at the next think (the item's delay is the walking time).
    pub(super) heal_walk: Option<(HealWish, u32)>,
    /// When the last heal walk began (for the bench's situations).
    pub(super) heal_walk_at: Option<u32>,
    /// Why the last heal press's walk was or was not made.
    pub(super) heal_note: Option<HealNote>,
    /// The bench's counts: heal presses made, cover walks begun.
    pub(super) heal_presses: u32,
    pub(crate) heal_walks: u32,
    /// [A217] The bench's counts: holds begun, and presses made at the end of a hold.
    #[cfg(test)]
    pub(crate) heal_holds: u32,
    #[cfg(test)]
    pub(crate) heal_held_presses: u32,
}

/// What it carries and the gun ledger: its rounds, the reload or switch under way, the worlds laid against it. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexGun {
    /// What it carries (its role's; `None`: [`Arms::fallback`]), kept
    /// from life to life; and this life's rounds, from the first tick or
    /// think of the life.
    pub(super) arms: Option<&'static Arms>,
    /// The rounds of weapon 1 at this life's spawn: what the kit has left
    /// (a place's ammo lasts the match, a spawn does not refill it);
    /// `None`: the arms' whole count.
    pub(super) carried: Option<u32>,
    pub(super) hands: Option<Hands>,
    /// [measure] The last reload ([`Reflex::reload_note`]).
    pub(super) reload_note: Option<ReloadNote>,
    /// [measure] What the weapon mods did to the reloads of this life.
    pub(super) mod_counts: ModCounts,
    /// No shot before this (a reload or the switch to the pistol under
    /// way).
    pub(super) busy_until: u32,
    /// [A277] The end of the last shot's fire clip (and a bolt's chamber after it, a round left), ms: no reload key goes in
    /// before it ([`CombatTuning::empty_reload`]).
    pub(super) clip_end: u32,
    /// [A277] That end for the shot that emptied the weapon by its count, while its reload is still to come
    /// ([`Reflex::keys_sent`]).
    pub(super) emptied: Option<u32>,
    /// [A277] [measure] This life's reloads at an emptying shot's clip end ([`EmptyReloads`]).
    pub(super) empty_reloads: EmptyReloads,
    /// The trigger or the sights were in the keys of the last tick: what the
    /// client's reload loop meets at its round-ends
    /// ([`Reflex::count_rounds`]).
    pub(super) held_keys: bool,
    /// [measure] The end of the last round-by-round reload's loop
    /// ([`Reflex::loop_end`]).
    pub(super) loop_end: Option<LoopEnd>,
    /// [Gap 3, F7] The gun ledger at each tick's keys since the last world laid against it ([`Reflex::keys_sent`]), oldest
    /// first: what a world of the bot's own weapon is read against ([`Reflex::gun_world`]).
    pub(super) journal: std::collections::VecDeque<Kept>,
    /// [Gap 3] [measure] What the worlds did to this life's ledger.
    pub(super) gun_reads: GunReads,
    /// The pressure of its gun's mechanism as the last world showed it, until it pumps ([`Reflex::pump`]). `None`: no
    /// mechanism, or none shown since its last stroke.
    pub(super) pressure: Option<u8>,
    /// Its last pump stroke ([`Reflex::pump`]).
    pub(super) stroke: Option<super::gun::Stroke>,
}

/// [reload in cover] Where it reloads. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexCoverReload {
    /// Empty with a target seen and no cover found: reload where it is.
    pub(super) reload_here: bool,
    /// [reload in cover] The nearest enemy the bot knows of whose place had a line of fire to it at the last think.
    pub(super) known_line: Option<(Place, Vec3)>,
    /// [reload in cover] Where a tactical reload due in such a line stands.
    pub(super) reload_cover: ReloadCover,
    /// [reload in cover] The start of the hide whose run was counted and noted, and of the reload whose hold was.
    pub(super) ran_hide: Option<u32>,
    pub(super) held_reload: Option<u32>,
    pub(super) reload_cover_stats: ReloadCoverStats,
}

/// [Gap 7] Its hands' wounds and what they keep back. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexBrokenHands {
    /// [Gap 7] Its hands as the last world showed them.
    pub(super) hands_world: super::super::hands::Hands,
    /// [Gap 7] [measure] Ticks its keys were gated by broken hands (aim, fire, a reload, a throw kept back).
    pub(super) hands_gated: u32,
}

/// [recoil] The mirror of the client's weapon: the kick and the shots it counts. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexMirror {
    /// [recoil] The kick of the weapon in hand, when its trigger fires,
    /// and how much the kick moved the view at this tick's weapon update.
    pub(super) recoil: Recoil,
    pub(super) cadence: Cadence,
    pub(super) kick_step: f32,
    /// The kick the view had at the start of this tick's weapon update (what [`Reflex::weapon_tick`] returned).
    pub(super) kick_before: f32,
    /// The mirror counts the shots the weapon can fire ([`CombatTuning::mirror_gated`], set each tick by [`Reflex::gate_mirror`]), and the
    /// earliest the client's weapon can fire again, ms: the last counted shot's fire clip, and the bolt after it.
    pub(super) gated: bool,
    pub(super) ready_at: f32,
    /// [bench] The mirror's kick after the tick's turn and before its shots (pitch units), and the shots it counted in the tick:
    /// what the stand-in's own kick is read against.
    #[cfg(test)]
    pub(super) seen: (f32, u8),
}

/// [measure] The fire gates and their notes. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(crate) struct ReflexGating {
    /// [measure] This tick's fire gates ([`Reflex::gates`]).
    pub(super) gates: Gates,
    /// [measure] The bench's gate tally: every gate is tested each tick,
    /// `clear_shot`'s rays too, though an earlier one failed (no decision
    /// changes; only the rays cost).
    pub(crate) gate_tally: bool,
    /// [measure] The source of the jump held ([`Reflex::jumped`]), a [`gate`] bit.
    pub(super) jump_by: u32,
    /// [measure] What keeps the weapon busy, a [`gate`] bit.
    pub(super) busy_why: u32,
    /// [measure] With `tracing`: since when the view is on the target with
    /// no shot; the last gate note, its target and time.
    pub(super) on_since: Option<(Place, u32)>,
    pub(super) gate_noted: Option<(Place, u32)>,
    pub(super) gate_note: Option<serde_json::Value>,
}

/// Its notes for the traces. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(crate) struct ReflexNote {
    pub(super) debug_notes: Vec<String>,
    /// [friends] The match traces: a shot fired or held near a teammate is
    /// noted ([`Reflex::take_friend_note`]) ...
    pub(crate) tracing: bool,
    /// ... at most every [`FRIEND_NOTE_MS`], the last at this.
    pub(super) friend_noted: u32,
    pub(super) friend_note: Option<serde_json::Value>,
}

/// The life and the tick it is at, and what it was told of the match then. Part of [`Reflex`].
#[derive(Clone, Debug, Default)]
pub(super) struct ReflexMoment {
    /// The life it counts for (`PlaceView::spawned`).
    pub(super) life: Option<u32>,
    /// Fair match-tempo & role cues copied from [`Situation::tempo`] at `think_with`.
    pub(super) tempo: CombatTempo,
    /// The last tick and the time since the one before, ms (the fire's
    /// time).
    pub(super) last_tick: Option<u32>,
    pub(super) tick_ms: u32,
    /// Whether what the bot carries filled its hands on the latest tick (gates [`Reflex::empty_reload_sent`]).
    pub(super) hands_full: bool,
}
