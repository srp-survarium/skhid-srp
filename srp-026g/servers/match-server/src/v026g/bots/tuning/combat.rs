use super::{Deserialize, FireTuning, Serialize};
use crate::v026g::bots::arc;
use crate::v026g::bots::guns::{Gun, WeaponClass};
use crate::v026g::bots::reflex::{
    ClientGate, HUMAN_SMOKE_HOLD_MS, HoldDraw, LOST_MS, SightsUpWindow, WeaponKind, players_hit_reach_m,
};

/// The reflex's numbers besides the aim (`AimTuning::combat`). None of
/// them is mixed by skill but the pull against the kick (`recoil_pull_low`
/// to `recoil_pull`): play 23 changes only aim and reaction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct CombatTuning {
    /// Play 10: between seen targets, one at no health counts this much
    /// nearer (half health, half of it), metres.
    pub(crate) wounded_bonus_m: f32,
    /// A duel lasts this long after the last target or hit, ms.
    pub(crate) duel_ms: u32,
    /// Play 5: a reload or switch seen within `punish_m`, or heard within
    /// `punish_heard_m` (the sense's reload range × the hearing cheat),
    /// at most `punish_window_ms` old, sends the legs at the enemy for
    /// `punish_ms`, with this chance.
    pub(crate) punish_m: f32,
    pub(crate) punish_heard_m: f32,
    pub(crate) punish_window_ms: u32,
    pub(crate) punish_ms: u32,
    pub(crate) punish_chance: f32,
    /// Play 7: a health drop of at least this since the last think is a
    /// hit.
    pub(crate) hit_drop: f32,
    /// A hiding spot this far from the bot, metres.
    pub(crate) hide_m: (f32, f32),
    /// Waited there, ms (drawn).
    pub(crate) hide_wait_ms: (u32, u32),
    /// Not there by this, ms: given up.
    pub(crate) hide_give_up_ms: u32,
    /// The re-peek spot this far from the hiding spot, metres.
    pub(crate) peek_m: (f32, f32),
    /// Another angle than the last peek's: its bearing from the enemy
    /// differs by `repeek_min_deg`, or it lies `repeek_min_m` from it.
    pub(crate) repeek_min_deg: f32,
    pub(crate) repeek_min_m: f32,
    /// Going to it at most this long, ms.
    pub(crate) peek_ms: u32,
    /// Play 11: the distance band each weapon wants, metres. The SMG's, the
    /// rifle's, the sniper's and the shotgun's from where the top players
    /// fight with them (matches of 6+ players, 2026-10-16..22: SMG 17/26/38
    /// m, rifle 21/33/45, bolt action 45/65/85, shotgun 12/19/27, the
    /// quartiles; `docs/notes/player_bots_weapons.md`).
    pub(crate) band_pistol: (f32, f32),
    pub(crate) band_smg: (f32, f32),
    pub(crate) band_shotgun: (f32, f32),
    pub(crate) band_rifle: (f32, f32),
    pub(crate) band_sniper: (f32, f32),
    /// [iron sights] A team's bot takes the rifles' band with a gun of the snipers' classes that has iron sights
    /// (`WeaponKind::IronSniper`), as a bot that plays alone always does. Its own gun alone: the others' are read by their sights
    /// only where every player is alone (`Bots::set_weapon`). Only Faction Wars deals such guns to a team. Off until
    /// its bench there: `SRP_BENCH_TUNING={"aim":{"combat":{"band_by_sights":true}}}`.
    pub(crate) band_by_sights: bool,
    /// Keep an enemy shotgun at least this far; close on an enemy sniper
    /// to at most this, metres.
    pub(crate) keep_from_shotgun_m: f32,
    pub(crate) close_on_sniper_m: f32,
    /// Out of the band by more than this, it steps `band_step_m` back in.
    pub(crate) band_slack_m: f32,
    pub(crate) band_step_m: f32,
    /// Play 19: the bots' own spacing of spots, ms (the stock game's 3 s
    /// cooldown; client patch 38 has none); the same enemy is spotted
    /// again only after `spot_again_ms`; spotted once the view is within
    /// `spot_within_deg` of him; with this chance per new enemy.
    pub(crate) spot_cooldown_ms: u32,
    pub(crate) spot_again_ms: u32,
    pub(crate) spot_within_deg: f32,
    pub(crate) spot_chance: f32,
    /// Play 20: grenades in the kit per life (`loadouts::BOT_GRENADE`).
    pub(crate) grenades: u8,
    /// A throw is weighed this often while nothing is seen, and made with
    /// this chance.
    pub(crate) grenade_roll_ms: u32,
    pub(crate) grenade_chance: f32,
    /// At a place this far, metres. The least is the landing's floor too:
    /// the RGD-5's blast reaches 10 m (`splash_radius`, PROVEN) and the
    /// thrower is to stand 2 m outside it. The most is under the longest
    /// throw ([`arc::max_range`], about 30 m from the eye). The throw is
    /// aimed at the place ([`arc::pitch_for`]), and not made where no pitch
    /// lands it.
    pub(crate) grenade_m: (f32, f32),
    /// The key's hold once the view is on the throw, ms: drawn as the live humans hold it ([`HoldDraw`]), at the roll, and
    /// the throw planned with it (its launch, [`arc::launch_after_ms`]).
    pub(crate) grenade_hold: HoldDraw,
    /// A smoke's key hold, ms: the live humans' median ([`HUMAN_SMOKE_HOLD_MS`]; no draw, the smoke's plan is made with
    /// it).
    pub(crate) smoke_hold_ms: u32,
    pub(crate) grenade_within_deg: f32,
    /// Not with a teammate's feet this near where the grenade may land and go
    /// off, metres: its landing zone by the usual spread
    /// ([`arc::Spread::Usual`], [`arc::Landing::blast_distance`]): the slide
    /// from the first contact to the flown rest, and along the heading from
    /// [`arc::REST_BEHIND_M`] short of the rest to [`arc::REST_AHEAD_M`]
    /// past it, widened by [`arc::REST_ACROSS_M`] across it (the flown rest's
    /// measured P10, P90 and across P90; a rectangle on the ground with
    /// square ends. One landing in four falls outside it in some direction,
    /// one in ten past its far end: an accepted risk, as P95's 8.92 m would
    /// hold back throws at held spots, where a teammate is often near). The
    /// client's blast measures to a body's transform origin
    /// (0x3396D3..0x33971A), the player's `m_transform` (+40Ch, given to the
    /// hit body at 0x2D948A..0x2D94A9 and 0x2DACC3..0x2DACD5), whose
    /// translation is his feet
    /// (`client_patch.md`, "A player's transform is his feet"). A hurt
    /// teammate dies farther out than a whole one (one at half health
    /// within this distance). The default is where the
    /// bots' grenade's blast falls to half a body's health
    /// ([`arc::Grenade::half_health_m`]: the client's law is linear from the
    /// middle to the edge, 0x339736..0x339750, PROVEN; the RGD-5's
    /// `splash_radius` 10 m, damage 1.3 to 0.05 give 6.4 m). Half a body's
    /// health is the rule's own line, as the live record asks for one: the
    /// bots' frags killed more teammates (470) than enemies (367) in 4,286
    /// (`thrown_and_placed.md`).
    pub(crate) grenade_friend_m: f32,
    /// How far ahead a teammate's velocity is followed, s: to the blast,
    /// 4 s after the press (`ttl_ms`, PROVEN: 80 of 82 recorded blasts at
    /// the press + 4000 ms), where the bots know a teammate by his place
    /// and velocity alone (a bot's route is not shared). The whole line
    /// counts, as he may stop on it. GUESS: a straight walk of 4 s is a
    /// cautious reading (it was 1.5 s, when the blast was thought to follow
    /// the let-go by 4 s).
    pub(crate) grenade_lead_s: f32,
    /// The look is held, and the legs stand, this long after the launch,
    /// ms. GUESS: the fit's error and a tick more.
    pub(crate) grenade_look_after_ms: u32,
    /// The first contact is at least this far from the thrower, metres
    /// (his chest; or the rest point). The blast's 10 m (PROVEN) and 2 m
    /// more (GUESS: the hand's place, the guessed 0.3 m under the eye, and
    /// the view's error are metres of range).
    pub(crate) grenade_land_m: f32,
    /// A first contact on a steep wall ([`arc::Contact::is_wall`]) beyond
    /// `grenade_land_m` and nearer than this to the thrower: not thrown,
    /// metres (a wall or a ceiling within `grenade_land_m` is the
    /// thrower's blast already). GUESS: the grenade falls at a wall's foot
    /// (restitution 0, PROVEN), it does not come back as in YaPB, which
    /// refuses a steep wall hit outright; kept as a margin for the model's
    /// hand and edge errors. In the smoke it decided none of 19 refused
    /// places (17 were the thrower's blast, 1 the place, 1 a floor);
    /// `grenade_wall_m=0` turns it off for a paired bench.
    pub(crate) grenade_wall_m: f32,
    /// The first contact farther than this from the place the throw is at:
    /// not thrown, metres (the arc met something on its way). GUESS: the
    /// blast's lethal reach is 2.4 m and its 10 m splash is wide, the
    /// roll's median is 2 m.
    pub(crate) grenade_off_m: f32,
    /// How many places a roll weighs, nearest first, before it gives the
    /// throw up: the first that passes every check is thrown at, none that
    /// fails is loosened. One arc trace a weighing. GUESS: the places are
    /// few (a held angle and a camp or two) and the nearest is often
    /// behind a wall or a ceiling near the thrower (18 of 31 in a smoke);
    /// YaPB tries up to 12 predicted places for the same reason. 1: the
    /// nearest only.
    pub(crate) grenade_places: u32,
    /// ... sensed no longer ago than this, ms: 4 s. H, LIKELY: of the
    /// aimed human throws whose aimed-at enemy had been seen in the
    /// previous 5 s, 90 % saw him within 3 s (record 9); Half-Life 2's
    /// Combine soldiers flush up to 3 s. Swept: 3 s and 6 s arms.
    pub(crate) grenade_track_ms: u32,
    /// ... no nearer than this, ms: 500. G: `Memory::seen` takes 400 ms, so
    /// a sensed place younger than that is a sight, not a place. Not
    /// swept: it only separates a target from a place by a tick or two.
    pub(crate) grenade_track_gap_ms: u32,
    /// ... with an error of at most this, metres: 8. G: inside the blast's
    /// 10 m (C, PROVEN); a track's error grows 0.5 m a step once it fades
    /// (`Memory::update`). Swept: 5 m and 12 m arms (the bench's
    /// `places` and refusals by source say what it admits).
    pub(crate) grenade_track_error_m: f32,
    /// ... within 3 m of a held angle or a camp is that place already:
    /// `camp_m`, the camp's own radius (C: the existing 3 m).
    ///
    /// The chance of a roll whose nearest place is such a track
    /// (`grenade_chance` 0.15 for a held angle or a camp): 0.08. H,
    /// LIKELY: humans threw 1.0-1.3 grenades a minute with an enemy within
    /// 8-30 m, 0.067-0.087 a 4 s roll with a place always at hand; kept at
    /// the top because a bot has a place only part of the time. Swept:
    /// 0.04 and 0.15 arms.
    pub(crate) grenade_track_chance: f32,
    /// [A170] A grenade at a held threat spot (`threat::HeldLine`): chance at a roll.
    pub(crate) grenade_at_held: f32,
    /// ... the landing within this of the place, metres: 5. G: the blast
    /// is linear, 0.68 of a body's health at 5 m, 0.30 at 8 m, lethal
    /// within 2.4 m (C, PROVEN); the flat arc's own limit is `grenade_off_m`
    /// 8 (the existing one). The recordings have no per-throw target, so
    /// there is no human figure. Swept: 8 m and 3 m arms.
    pub(crate) grenade_search_off_m: f32,
    /// ... at most this many traces a place: 64. G, a CPU cap: the full
    /// pitch x yaw scan took ~10 ms (release, the analysis probe); 64 is
    /// ~3 ms. Swept: 32 and 128 arms, with ms/s and poll tails paired.
    pub(crate) grenade_search_traces: u32,
    /// ... 8 m: C, PROVEN: the blast's damage at 8 m is 0.3 of a body's
    /// health (linear to 10 m). G for the exact value; swept: 5 m and 12 m.
    pub(crate) grenade_claim_m: f32,
    /// ... 6 s: C, PROVEN: the fuse is 4 s from the press; G: 2 s for the
    /// flush that follows. Swept: 4 s and 10 s.
    pub(crate) grenade_claim_ms: u32,
    /// The view not on the throw by this, ms: given up.
    pub(crate) grenade_give_up_ms: u32,
    /// After a throw, the legs go at the place from/until this, ms.
    pub(crate) grenade_push_ms: (u32, u32),
    /// ... and this long after the blast, ms. GUESS: the blast's own
    /// moment and a tick.
    pub(crate) grenade_push_after_ms: u32,
    /// An enemy seen crouched, aiming and slower than this (m/s) holds an
    /// angle; remembered this long, ms.
    pub(crate) held_speed: f32,
    pub(crate) held_memory_ms: u32,
    /// An enemy sensed this long within `camp_m` (plus the sense's error)
    /// of one place camps there, ms.
    pub(crate) camp_ms: u32,
    pub(crate) camp_m: f32,
    /// Play 21: the partner's death spot is looked at this long, ms.
    pub(crate) trade_ms: u32,
    /// ... if it lies within this, metres (farther, the bot could do
    /// nothing there; a shot heard, play 6, comes first).
    pub(crate) trade_m: f32,
    /// A tactical reload: no enemy seen for `reload_idle_ms` and at least
    /// this share of the magazine fired (one round at least). The reload
    /// of an empty weapon needs no number: its rounds are counted
    /// ([`super::guns`]), and it comes at the first moment with no seen
    /// target or out of sight (breaking sight first when a target is
    /// seen); its time is the weapon's. The top players reload soon after
    /// a burst (41 % of their SMG bursts within 3 s, a median 300 ms after;
    /// 1.6 reloads a minute against 1.0 of the others).
    pub(crate) reload_idle_ms: u32,
    pub(crate) reload_some_share: f32,
    /// A weapon that fires one round a press: the trigger held this long,
    /// ms, and never past half its shot (so it is up before the fire state
    /// is over, [`super::guns`]); the next press after the weapon's cycle
    /// and `press_gap_ms` more.
    pub(crate) press_ms: u32,
    pub(crate) press_gap_ms: u32,
    /// The kick ([`super::recoil`]): while it aims at a target, this share
    /// of the view's rise its weapon's kick will give it this tick (or of
    /// the fall as the kick comes back) is taken back by the tick's turn,
    /// as the best players pull the mouse down against it; any weapon.
    pub(crate) recoil_pull: f32,
    pub(crate) recoil_pull_low: f32,
    /// Aiming down the sights at a seen target: always from `ads_near_m`
    /// on, nearer with this chance (drawn per target); with a bolt action
    /// always.
    pub(crate) ads_near_m: f32,
    pub(crate) ads_near_chance: f32,
    pub(crate) aim_in_margin_ms: u32,
    pub(crate) hip_cone_share: f32,
    pub(crate) aim_carry_ms: u32,
    /// The players' range by weapon class, metres: no bot shoots farther
    /// than the players land hits. The pistols and the machine guns had too few runs for a measured one
    /// (`docs/notes/player_bots_weapons.md`, "the fire range by weapon"). ESTIMATE: a machine gun's is the rifles', whose bursts and
    /// band it has too; a pistol's is 1.6 times the 22 m under which three quarters of its hits land, as the measured classes'
    /// ranges are of theirs (1.4 for the rifles, 1.8 for the shotguns).
    pub(crate) range_floor_rifle_m: f32,
    pub(crate) range_floor_smg_m: f32,
    pub(crate) range_floor_shotgun_m: f32,
    pub(crate) range_floor_pistol_m: f32,
    pub(crate) range_floor_mg_m: f32,
    pub(crate) range_floor_marksman_m: f32,
    pub(crate) range_floor_bolt_m: f32,
    pub(crate) body_half_m: f32,
    /// Standing to aim at a seen target, the legs step side to side: runs
    /// of `strafe_run_ms` one way then the other, a still moment of
    /// `strafe_still_ms` between with `strafe_still_chance`; a hit turns
    /// the step at once.
    pub(crate) strafe_run_ms: (u32, u32),
    pub(crate) strafe_still_chance: f32,
    pub(crate) strafe_still_ms: (u32, u32),
    /// With a bolt-action weapon, it crouches to fire at a target with
    /// this chance (drawn per target); other weapons: `fire.crouch_*`.
    pub(crate) sniper_crouch_chance: f32,
    /// How each kind of weapon is fired ([`FireTuning`]).
    pub(crate) fire: FireTuning,
    /// What a seen enemy is worth shooting first beyond his distance, and the push on a hurt one who broke
    /// sight ([`super::worth`]).
    pub(crate) worth: super::worth::WorthTuning,
    /// The target kept while seen gives way to another seen enemy nearer
    /// than `switch_share` of its distance, or nearer than
    /// `switch_near_m` and `switch_margin_m` nearer than it.
    pub(crate) switch_share: f32,
    pub(crate) switch_near_m: f32,
    pub(crate) switch_margin_m: f32,
    /// [A393] Sights up at the last corner ([`SightsUpWindow`]).
    pub(crate) sights_up: SightsUpWindow,
    /// [fx-grid aim gates] The client's gates on the sights ([`ClientGate`]).
    pub(crate) gate_from_client: ClientGate,
    /// The lead's most, ms (a view older than that is not led on).
    pub(crate) lead_most_ms: u32,
    /// The settle policy's number (`settle_k` at skill 1, `settle_k_low` at skill 0) and cap.
    pub(crate) settle_k: f32,
    pub(crate) settle_k_low: f32,
    pub(crate) settle_max_wait_ms: u32,
    /// The turn to a threat, even with a target: hit, at the nearest enemy
    /// it sensed firing in the last `threat_shot_ms` (seen, or heard: where
    /// it heard him); not hit, at a shot heard within `threat_heard_m`
    /// more than `threat_off_deg` off its view and nearer than its target.
    /// It looks there `threat_ms`, and not again for `threat_again_ms`
    /// after (unless hit); an enemy seen within `threat_match_m` (and the
    /// place's error) of the threat is the shooter and its target. Only
    /// what a player gets: its own sight and hearing (no damage record of
    /// the world names the shooter).
    pub(crate) threat_shot_ms: u32,
    pub(crate) threat_heard_m: f32,
    pub(crate) threat_off_deg: f32,
    pub(crate) threat_ms: u32,
    pub(crate) threat_again_ms: u32,
    pub(crate) threat_match_m: f32,
    /// Play 6 (no target): a heard shot is looked at `sound_ms`, and no
    /// other before `sound_again_ms` more.
    pub(crate) sound_ms: u32,
    pub(crate) sound_again_ms: u32,
    /// A glance at a fresh heard track of any sound (a sprint, a jump, a
    /// reload, a use: match 0x15aa5b99, a bot aimed at a bot 80 m away
    /// with the owner sprinting up 4-11 m behind it) within
    /// `glance_heard_m`, from outside the view, nearer than
    /// `glance_heard_share` of the target's distance (any, with no
    /// target): a threat not made by a hit, looked at `glance_ms`.
    pub(crate) glance_heard_m: f32,
    pub(crate) glance_heard_share: f32,
    /// No target: a teammate's "shot from there" callout (`hit_told_m`) at most
    /// `glance_told_fresh_ms` old, from outside the view, is glanced at for
    /// `glance_ms`, at most once every `glance_told_every_ms`.
    pub(crate) glance_told_fresh_ms: u32,
    pub(crate) glance_told_every_ms: u32,
    pub(crate) glance_ms: u32,
    /// `hit_shot_ms` is how long after a hit the trigger's range is the ceiling,
    /// not the weapon class's ([`Self::range_by_weapon`]).
    pub(crate) hit_bearing_error_deg: f32,
    pub(crate) hit_shot_ms: u32,
    pub(crate) hit_aim_deg: f32,
    /// A seen enemy within this of the marker's direction is the shooter.
    pub(crate) hit_match_deg: f32,
    /// Cover from the marker's direction: a spot whose rays from the standing
    /// eyes along it meet cover within `hit_cover_m`, metres.
    pub(crate) hit_cover_m: f32,
    /// Fire through cover (P4b; the owner, 2026-10-28: "yes, but capped").
    pub(crate) fire_through_ms: u32,
    pub(crate) fire_through_share: f32,
    pub(crate) fire_through_gap_ms: u32,
    /// The look along the marker's direction is at a point this far,
    /// metres (a fixed one: no distance is known).
    pub(crate) hit_look_m: f32,
    /// A teammate's "shot from there" callout made within this of the bot,
    /// metres, is glanced along once (no target), while
    /// `glance_told_fresh_ms` old.
    pub(crate) hit_told_m: f32,
    /// A hide with no re-peek (from a marker's direction, or outranged)
    /// waits this long there, ms (drawn).
    pub(crate) still_wait_ms: (u32, u32),
    pub(crate) outranged_aimed_deg: f32,
    /// [FT1] A hit from beyond the reach players of the bot's weapon class land hits at ([`CombatTuning::hit_reach_m`])
    /// outranges it ([`OutrangedFact::HitMe`]) when it took at least this share of
    /// the shooter's full shot at that distance through the bot's armour on the box it met ([`EnemyShot::share_of`]). One
    /// third: a shotgun's blast is 10 pellets in the game data, so a third is four of them landed, a blast that reaches;
    /// one or two pellets at the cone's edge is a graze the bot closes on. A rifle's or a bolt's single bullet is its whole
    /// shot (1).
    pub(crate) outranged_hit_share: f32,
}

impl Default for CombatTuning {
    fn default() -> Self {
        Self {
            wounded_bonus_m: 20.0,
            duel_ms: 3_000,
            punish_m: 25.0,
            punish_heard_m: 12.5,
            punish_window_ms: 1_500,
            punish_ms: 1_500,
            punish_chance: 0.8,
            hit_drop: 0.03,
            hide_m: (2.0, 10.0),
            hide_wait_ms: (1_000, 2_000),
            hide_give_up_ms: 4_000,
            peek_m: (2.0, 8.0),
            repeek_min_deg: 15.0,
            repeek_min_m: 4.0,
            peek_ms: 4_000,
            band_pistol: (0.0, 20.0),
            band_smg: (10.0, 35.0),
            band_shotgun: (5.0, 25.0),
            band_rifle: (15.0, 50.0),
            band_sniper: (40.0, 95.0),
            band_by_sights: false,
            keep_from_shotgun_m: 15.0,
            close_on_sniper_m: 30.0,
            band_slack_m: 3.0,
            band_step_m: 6.0,
            spot_cooldown_ms: 3_000,
            spot_again_ms: 15_000,
            spot_within_deg: 8.0,
            spot_chance: 1.0,
            grenades: 2,
            grenade_roll_ms: 4_000,
            // The habit of the live players (A159, "Measure, then match"): the bots with a frag throw 42 per 100 carrying
            // lives, the players 54.5; with the old 0.15 / 4.0 s / 12 m / 18 m they threw 8 (bench, v5, 56 pairs).
            grenade_chance: 0.6,
            grenade_m: (12.0, 27.0),
            grenade_hold: HoldDraw::humans(),
            smoke_hold_ms: HUMAN_SMOKE_HOLD_MS,
            grenade_within_deg: 6.0,
            grenade_friend_m: arc::Grenade::bots().half_health_m(),
            grenade_lead_s: 2.5,
            grenade_look_after_ms: 300,
            grenade_land_m: 10.0,
            grenade_wall_m: 10.0,
            grenade_off_m: 8.0,
            grenade_places: 3,
            grenade_track_ms: 4_000,
            grenade_track_gap_ms: 500,
            grenade_track_error_m: 8.0,
            grenade_track_chance: 0.45,
            grenade_at_held: 1.0,
            grenade_search_off_m: 5.0,
            grenade_search_traces: 12,
            grenade_claim_m: 8.0,
            grenade_claim_ms: 6_000,
            grenade_give_up_ms: 1_500,
            grenade_push_ms: (1_500, 3_500),
            grenade_push_after_ms: 300,
            held_speed: 0.3,
            held_memory_ms: 5_000,
            camp_ms: 8_000,
            camp_m: 3.0,
            trade_ms: 3_000,
            trade_m: 40.0,
            reload_idle_ms: 400,
            reload_some_share: 0.4,
            press_ms: 100,
            press_gap_ms: 50,
            recoil_pull: 1.0,
            recoil_pull_low: 0.78,
            ads_near_m: 10.0,
            ads_near_chance: 0.85,
            aim_in_margin_ms: 50,
            hip_cone_share: 0.58,
            aim_carry_ms: LOST_MS,
            range_floor_rifle_m: 65.0,
            range_floor_smg_m: 40.0,
            range_floor_shotgun_m: 49.0,
            range_floor_pistol_m: 35.0,
            range_floor_mg_m: 65.0,
            range_floor_marksman_m: 74.0,
            range_floor_bolt_m: 105.0,
            body_half_m: 0.25,
            strafe_run_ms: (250, 700),
            strafe_still_chance: 0.5,
            strafe_still_ms: (150, 450),
            sniper_crouch_chance: 0.25,
            fire: FireTuning::default(),
            worth: super::worth::WorthTuning::default(),
            switch_share: 0.65,
            switch_near_m: 25.0,
            switch_margin_m: 5.0,
            sights_up: SightsUpWindow::default(),
            gate_from_client: ClientGate { sprint_out_ms: 300, jump_ms: 1_200 },
            lead_most_ms: 300,
            settle_k: 1.0,
            settle_k_low: 2.0,
            settle_max_wait_ms: 5_000,
            threat_shot_ms: 1_000,
            threat_heard_m: 25.0,
            // Half the sense's view (`SenseTuning::view_deg`).
            threat_off_deg: 45.0,
            threat_ms: 1_000,
            threat_again_ms: 1_500,
            threat_match_m: 6.0,
            sound_ms: 1_000,
            sound_again_ms: 1_500,
            glance_heard_m: 10.0,
            glance_heard_share: 0.5,
            glance_told_fresh_ms: 3_000,
            glance_told_every_ms: 4_000,
            glance_ms: 1_000,
            hit_bearing_error_deg: 8.0,
            hit_shot_ms: 3_000,
            hit_aim_deg: 8.0,
            hit_match_deg: 15.0,
            hit_cover_m: 30.0,
            fire_through_ms: 750,
            fire_through_share: 0.8,
            fire_through_gap_ms: 1_000,
            hit_look_m: 30.0,
            hit_told_m: 40.0,
            still_wait_ms: (2_000, 4_000),
            outranged_aimed_deg: 180.0,
            outranged_hit_share: 1.0 / 3.0,
        }
    }
}

impl CombatTuning {
    /// [PR C] The players' floor of a weapon class ([`Gun::class`]).
    pub(crate) fn range_floor_m(&self, class: WeaponClass) -> f32 {
        match class {
            WeaponClass::Rifle => self.range_floor_rifle_m,
            WeaponClass::Smg => self.range_floor_smg_m,
            WeaponClass::Shotgun => self.range_floor_shotgun_m,
            WeaponClass::Pistol => self.range_floor_pistol_m,
            WeaponClass::MachineGun => self.range_floor_mg_m,
            WeaponClass::Marksman => self.range_floor_marksman_m,
            WeaponClass::Bolt => self.range_floor_bolt_m,
        }
    }

    /// [PR C] The trigger's range with `gun` in hand, under the ceiling `ceiling_m` and any hard
    /// per-weapon engagement cap ([`Gun::max_engage_m`]).
    pub(crate) fn fire_range_m(&self, gun: &Gun, ceiling_m: f32) -> f32 {
        let range = self.range_floor_m(self.fire.class_of(gun)).min(ceiling_m);
        gun.max_engage_m.map_or(range, |cap| range.min(cap))
    }

    /// [FT1] The distance an enemy's hit must come from to outrange a bot with `gun` in hand ([`OutrangedFact::HitMe`]):
    /// the reach players of its weapon class land hits at ([`players_hit_reach_m`]), or `range_m` (its trigger's range now)
    /// where that is longer or the class has no measured reach.
    pub(crate) fn hit_reach_m(&self, gun: &Gun, range_m: f32) -> f32 {
        players_hit_reach_m(self.fire.class_of(gun)).map_or(range_m, |reach_m| reach_m.max(range_m))
    }

    pub(crate) fn band(&self, kind: WeaponKind) -> (f32, f32) {
        match kind {
            WeaponKind::Pistol => self.band_pistol,
            WeaponKind::Smg => self.band_smg,
            WeaponKind::Shotgun => self.band_shotgun,
            WeaponKind::Rifle | WeaponKind::IronSniper => self.band_rifle,
            WeaponKind::Sniper => self.band_sniper,
        }
    }
}
