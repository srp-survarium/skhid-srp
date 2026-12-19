//! The skills of the server's own bots ("Player vs Bots"), by tier: one
//! table, [`BOT_SKILL_TIERS`], keyed by the gear level of a bot's kits
//! (the matchmaking's measure). `docs/notes/player_bots_skills.md` has the
//! reasoning and the numbers.
//!
//! A bot's skills reach the match the way a player's do: summed into the
//! 68 player modifiers of each of its kits ([`SkillsTree::modifiers`],
//! `static_info.md` §3.1), which every client simulates from.
//!
//! **What carrying does** (the client, PROVEN in the exe unless marked;
//! `default.player`'s `stamina_params`):
//! - The capacity is `max_carried_weight` (30 kg) plus modifier 5
//!   `max_carried_weight`, which adds (table 0x927E08): skill 209 gives what
//!   the tree says, 2 kg a level in revisions 56 to 74 (10 kg at its five),
//!   1 kg since revision 75 (5 kg); some modifications add or take kilograms
//!   (1120.. +1..+4, the defect 4080 -3), counted through the item's nodes.
//! - From `min_carried_weight` (20 kg) to the capacity the weight costs
//!   `t = clamp((w - 20) / (capacity - 20), 0, 1)` (0x329B20): movement
//!   speed `-0.2 × t` (`max_carried_weight_movement_speed_modifier`, scaled
//!   by `1 + overweight_penalty`: skill 202 takes 5 % of it a level in
//!   revisions 56 to 74, 3 % since 75; skill 214 removes it) and stamina spent `× (1 + 1.5 ×
//!   t)` (`max_carried_weight_spending_speed_modifier`).
//! - At or over the capacity the player is overburdened: no sprint
//!   (`player_stamina::is_overburdened` 0x329C60, read where a sprint is
//!   decided, 0x2DBF89), unless modifier 31 `can_sprint` (skill 213) is set.
//!
//! [`movement_level`] is the speed factor that follows (with skill 208's
//! movement speed), which the match server's bots take as a body's speed
//! level before a world has shown it.

use super::dictionary::Dictionary;
use super::item_params;
use super::loadouts::{Loadout, default_modifier};
use super::match_msgs::static_info::{KIT_USABLE, MatchItem, MatchKit, MatchProfile};
use super::modifications::{Modifications, Modifier};
use super::skills::{MODIFIERS, SkillError, SkillsTree, modifier_index};

/// The player modifier `max_carried_weight` (index 5 of the 68).
pub const MAX_CARRIED_WEIGHT: usize = 5;

/// A build as it is wanted: the skills in order of want, the skills that may open their rows, and the points to spend. It
/// names no rank count, row or threshold: those are the live tree's, and [`resolve`] spends the points against it when the
/// server starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillIntent {
    /// The skills, the most wanted first. Each takes as many points as its ranks and the points left allow; where the points
    /// run out, the least wanted go without.
    pub want: &'static [u16],
    /// The skills that open a wanted skill's locked row: in the rows above it, in this order, a point at a time, no more than
    /// its threshold needs, before it takes its own. They take no point for themselves.
    pub open: &'static [u16],
    /// The points to spend.
    pub points: u8,
}

/// The skills of the bots whose kits' gear level is at most
/// [`BotSkillTier::up_to_gear_level`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BotSkillTier {
    /// The highest gear level ([`gear_level`]) of the kits this tier is for.
    pub up_to_gear_level: u8,
    /// What the tier wants ([`resolve`] makes it a set the live tree allows).
    pub intent: SkillIntent,
    /// What the tier takes last, after the pouch and the medical block, whose points open its rows ([`last_block`]).
    pub last: SkillIntent,
}

/// The bots' skills by tier, lowest first; kits above every tier's
/// [`BotSkillTier::up_to_gear_level`] get the last.
///
/// Each tier is the build of the best players of the 0.26g server at that
/// gear level (the ten best by the hidden rating with 20 matches or more,
/// 2026-10-23; `player_bots_skills.md` §3): their skills by the points
/// they put in, at about their level. The carry path (a row-1 skill of the
/// survival tab, then 209: +10 kg) is in every tier: the owner's ask, and
/// what all ten of the 11-15 players have (the owner kept it, 2026-11-12:
/// in the lowest tier 201 opens 209's row, which 204 alone no longer does
/// since the tree's change of 2026-11-09). Left out, with
/// the reason in the note: 103 (weighed, not wanted), 213 (two of ten). 102 (restored in rev 77 via Patch 228: +4 %/rank
/// while aiming, +12 % at 3 ranks) and 108 (the bots time a
/// reload by the clip) are left out of
/// these rows and given only by the owner's kit ([`AMMO_POUCH`]), where
/// they are the way to skill 109.
///
/// The intents keep the points of the tests' tree (0.26g's own archive: five ranks a skill), whose sets the tests of the
/// bots read. On the live tree, where 201 and 204 have three ranks (2026-11-09), the tiers of gear 7-10 and 11-15 leave 4
/// of them unspent.
///
/// [`BotSkillTier::last`] doubles the points of every tier (2026-12-15): 35, 36 and 46 more, for 70, 72 and 92 on the live
/// tree with the owner's kit (`player_bots_skills.md` §7), and the skills the bots' code learned since add on top in the two
/// lower tiers (76, 78 and 92 with the pocket skills, Dexterous Hands and Grenadier). Gear 1-6, which holds level 6 since
/// the equipment's three levels (0-6, 7-10, 11-15), takes 205 too, so its bots have the 78 points of gear 7-10 (78, 78 and
/// 92, 2026-12-17). Every tier's last block has the same core:
/// - 202 the overweight penalty, five ranks (gear 11-15 holds it and 208 movement speed already). Gear 1-6 and 7-10 go
///   without 208: with it the gate bench's unplanned falls off the route rose 12 % a kilometre walked (z 3.9,
///   2026-12-16), so its five points went to 502 Resistance;
/// - 112 Bear Arms: a weapon's own slowing is not added (the bots' speed model follows it, [`kit_speeds`]);
/// - 103's third rank: bolt and pump actions cycle faster (the bots time a bolt by the clip, `guns::Factors`);
/// - 207 fall damage -30 % (the bots' drops read it, modifier 30);
/// - 404 Blast Drill: the bot's own and its teammates' grenades hurt it half (the technical tab);
/// - 332 Strong Bones: arms and legs +50 % (the bots' pools follow it, `bots/pools.rs`), its row opened by 324 Second Wind
///   (three points that do nothing for a bot: no bot kit has an antitoxin);
/// - 322 Additional Medicine: a third medkit and a third bandage in their pockets ([`BotPocketRoom`]); it excludes 334 Full
///   Recovery;
/// - 106 and 107: hip and moving spread -12 % (only shots not aimed in);
/// - 113 Deep Pockets: one more pocket, for the trap roles' grenade or the radio beside the smoke (no bot kit has a second
///   weapon, which it takes away; [`BotPocketRoom`]);
/// - 401 Dexterous Hands x3: the ammo crate's take in 2.3 s instead of 3 s, a battery's take animation 30 % faster (the
///   bots hold the crate's key as long as the client counts, `match-server` `bots/plays/resupply.rs`);
/// - 203 Grenadier x2: frags and smokes thrown at 1.2 times the speed (17 to 20.4 m/s), about 40 % farther (the bots plan
///   and track every throw at their kit's power, `match-server` `bots/arc.rs` `Grenade::thrown_with`).
///
/// Then every tier takes 211 (a hit takes 30 % less stamina) and 502 Resistance x5 (the bots' zone routes read it); gear
/// 1-6 201's third rank; every tier 205, stamina after a kill; gear 11-15 523 Forest Protection (bullets -20 %
/// inside an anomaly, its row opened by 501 and 512). Gear 11-15's fillers (105, then 110) gave their points to the skills the bots' code learned, and none is
/// left since 203; the lower tiers have no filler, so those skills added their points on top (2026-12-16, the plan's §7).
/// Left out: 321 Adrenalin (a speed the bots' movement model drops), 214 Heavyweight (no sprint), 402 Dense Smoke (a cloud
/// longer than the bots' model of it).
///
/// [`BotPocketRoom`]: super::loadouts::BotPocketRoom
#[rustfmt::skip]
pub const BOT_SKILL_TIERS: [BotSkillTier; 3] = [
    // Gear 1 to 6 (the starting roles): aim time, stamina regeneration,
    // the carry.
    BotSkillTier {
        up_to_gear_level: 6,
        intent: SkillIntent { want: &[101, 204, 209], open: &[201], points: 15 },
        last: SkillIntent { want: &[202, 112, 103, 207, 404, 332, 322, 106, 107, 113, 401, 203, 201, 205, 211, 502], open: &[324], points: 43 },
    },
    // Gear 7 to 10: and stamina spent.
    BotSkillTier {
        up_to_gear_level: 10,
        intent: SkillIntent { want: &[101, 201, 204, 209], open: &[], points: 20 },
        last: SkillIntent { want: &[202, 112, 103, 207, 404, 332, 322, 106, 107, 113, 401, 203, 205, 211, 502], open: &[324], points: 42 },
    },
    // Gear 11 to 15: and movement speed and the overweight penalty.
    BotSkillTier {
        up_to_gear_level: 15,
        intent: SkillIntent { want: &[101, 201, 204, 209, 202, 208], open: &[], points: 30 },
        last: SkillIntent {
            want: &[208, 202, 112, 103, 207, 404, 332, 322, 106, 107, 211, 113, 401, 203, 205, 502, 523, 110, 105],
            open: &[324, 501, 512],
            points: 46,
        },
    },
];

/// What the owner's kit ([`new_kit`](super::loadouts::new_kit)) adds to
/// every tier's skills, 11 points, for **skill 109**, the extra ammo bag
/// (`ammo_bags` +1): a pouch of ammo more, one more magazine of rounds.
/// 109 is in row 4 of the aim branch and needs its threshold in the rows
/// above, which the tiers' 101 starts; the rest are the least that carry no
/// aim, damage or protection skill (the other rows are 105 breath hold, 106
/// and 107 dispersion):
/// - 102 moving while aiming (`movement_speed_when_aiming`);
/// - 104 weapon swap speed: the bots carry one weapon;
/// - 108 reload speed: the client reloads faster; the bots time a
///   reload by the clip (`Gun::reload_ms`), so they wait a little longer
///   than needed unless the bots' upgrades are on (`SRP_BOT_UPGRADES`), where
///   the gun learns the factor (`guns::Factors`);
/// - 103 bolt cocking speed opens 109's row where the others no longer reach
///   its threshold (the tree of 2026-11-09 gives 102 fewer ranks), with the
///   points that takes only; the bots time a bolt by the clip, so they wait a
///   little longer.
pub const AMMO_POUCH: SkillIntent = SkillIntent { want: &[102, 104, 108, 109], open: &[103], points: 11 };

/// [A341, F65, A372] The medical block every tier adds (`SRP_BOT_MEDICAL_SKILLS`, on unless off), 9 points in the medical
/// tab (`scripts/content-edit/medical-skills-1.json`, the tab the players' data ships), whose thresholds count apart from
/// the aim and survival tabs, so the tiers' other rows and the tier a player meets do not change. Each rank must be within
/// the client's cap (`client-patches/rust/patches/src/medical_skills.rs` `Field::new`): a rank over its cap makes
/// `Skills::parse` refuse the WHOLE set and the client gives the body no medical skill at all (`vostok/medical.rs`
/// `unwrap_or_default`, PROVEN by the code: the 5-rank block of A341 had none in the client since the tree's rev-50 caps).
/// [`resolve`] gives each skill at most the live tree's ranks; the patch's caps are the tree's (the text test of the
/// patch's caps keeps them so). On the tree of 2026-11-19 (revision 57 on: row 1 holds only 302 and 342, row 2 needs 3
/// points; 311 at three ranks since the regeneration pace update) it resolves to 302:2, 342:1, 312:3, 311:3, its 9 points;
/// on revision 56's tree to 302:2, 301:1, 312:3, 311:3 (311 has five ranks there):
/// - 302 Fast Bandaging: a healing medicine's activation delay shorter (`Skills::use_time` at `medical.use_time` 0x33D486,
///   XMM0 the activation delay, `sites_026g.tsv`);
/// - 312 Medical Training (its row needs 3 points above): `drug_amount_modifier` (modifier 57), the drug's amounts up;
/// - 311 Metabolism (row 2 too): natural regeneration starts sooner (`Skills::regeneration_delay_ms`);
/// - 342 Brothers in Arms (row 1 since 2026-11-19, one rank) opens the second row, with the one point that takes: the damage
///   of teammates' hits halved (packed bit 21); the bots' models do not read it;
/// - 301 Painkiller opens it on revision 56's tree only, where it is in row 1 and 342 in row 3 (row 2 on the tree of
///   2026-11-19, where it never opens row 2): a painkiller longer
///   (`Skills::pain_duration_ms`); the bots' heal model does not read it.
///
/// The bots' heal model reads the first three from the kit's modifiers (`match-server` `bots/plays/heal.rs`
/// `DrugFactors`). Left out: 321 Adrenalin (a speed the bots' motion model does not know) and 341 Medic (no bot carries a
/// Larkspur). 322 Additional Medicine is the tiers' last block's ([`BotSkillTier::last`]).
pub const MEDICAL: SkillIntent = SkillIntent { want: &[302, 312, 311], open: &[342, 301], points: 9 };

/// Whether the bots take [`MEDICAL`]: `SRP_BOT_MEDICAL_SKILLS` on unless `0`/`off`/`false`, and the players' skills tree of
/// the game data in use has its skills (0.26g's own archive, the tests' data, has no medical tab: it came with a content
/// patch, as the live data has it). Read once a process.
pub fn medical_skills() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let asked = super::loadouts::on_unless_off(
            "SRP_BOT_MEDICAL_SKILLS",
            std::env::var("SRP_BOT_MEDICAL_SKILLS").ok().as_deref(),
        );
        let tree = SkillsTree::shared();
        let in_data = MEDICAL.want.iter().chain(MEDICAL.open).all(|&id| tree.skill(id).is_some());
        log::info!(
            "the bots' medical skills: SRP_BOT_MEDICAL_SKILLS {}, the game data's tree {} them",
            if asked { "on" } else { "off" },
            if in_data { "has" } else { "lacks" }
        );
        asked && in_data
    })
}

/// Whether the tiers take their last block ([`BotSkillTier::last`]) on `tree`: with the owner's kit's pouch and the medical
/// block, whose points open its rows (without them its aim and medical rows stay locked), and when the tree has every skill
/// of every tier's block (0.26g's own archive, the tests' data, has no medical, technical or artefact tab).
pub fn last_block(tree: &SkillsTree, pouch: bool, medical: bool) -> bool {
    pouch
        && medical
        && BOT_SKILL_TIERS.iter().all(|tier| tier.last.want.iter().chain(tier.last.open).all(|&id| tree.skill(id).is_some()))
}

/// Why a wanted skill got fewer points than it has ranks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    /// The tree has no such skill.
    Unknown,
    /// The intent's points ran out.
    Points,
    /// Its row stayed locked: it needs `needs` points in the rows above, and the intent's skills there opened `unlocked`.
    Locked { needs: u32, unlocked: u32 },
    /// A skill that excludes it has points.
    Exclusive(u16),
}

/// A wanted skill that got less than its ranks, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortfall {
    pub skill: u16,
    pub got: u8,
    pub ranks: u8,
    pub why: Short,
}

/// An intent spent against a tree: the set, its level (the points spent) and what fell short.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedBuild {
    /// `(skill id, points)`, in the order the points went.
    pub skills: Vec<(u16, u8)>,
    /// The account level: the points spent.
    pub level: u8,
    /// The points the intents had and did not spend.
    pub unspent: u8,
    /// The wanted skills that got less than their ranks.
    pub short: Vec<Shortfall>,
    /// What the set gives ([`SkillsTree::modifiers`]).
    pub modifiers: [f32; MODIFIERS],
}

/// A resolved set the tree refuses (never, unless [`resolve`] is wrong): the bots do not start on it.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildRefused {
    pub up_to_gear_level: u8,
    pub pouch: bool,
    pub skills: Vec<(u16, u8)>,
    pub error: SkillError,
}

impl std::fmt::Display for BuildRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the bots' build for gear up to {} ({}) is {:?}, which the skills tree refuses: {}",
            self.up_to_gear_level,
            if self.pouch { "the owner's kit" } else { "no pouch" },
            self.skills,
            self.error
        )
    }
}

impl std::error::Error for BuildRefused {}

fn points_of(set: &[(u16, u8)], id: u16) -> u8 {
    set.iter().filter(|&&(other, _)| other == id).map(|&(_, points)| points).sum()
}

fn add_point(set: &mut Vec<(u16, u8)>, id: u16, points: u8) {
    match set.iter_mut().find(|(other, _)| *other == id) {
        Some((_, held)) => *held += points,
        None => set.push((id, points)),
    }
}

/// A held skill that excludes `skill` (either way round).
fn excluded_by(tree: &SkillsTree, set: &[(u16, u8)], skill: &super::skills::Skill) -> Option<u16> {
    set.iter().filter(|&&(_, points)| points > 0).map(|&(id, _)| id).find(|&id| {
        id != skill.id && (skill.antiskills.contains(&id) || tree.skill(id).is_some_and(|other| other.antiskills.contains(&skill.id)))
    })
}

/// The points the rows above `skill` unlock in `set` (the window's walk), when that is less than its threshold.
fn locked(tree: &SkillsTree, set: &[(u16, u8)], skill: &super::skills::Skill) -> Option<u32> {
    let unlocked = tree.unlocked_branch_points(skill.branch(), set);
    (skill.branch_points > unlocked).then_some(unlocked)
}

/// `set` with `skill`'s row opened by the skills `open` that sit in the rows above it in its branch, a point at a time to the
/// first that can take one (in their order), spending at most `most`; `None` when they can not open it.
fn open_row(
    tree: &SkillsTree,
    set: &[(u16, u8)],
    skill: &super::skills::Skill,
    open: &[u16],
    most: u8,
) -> Option<(Vec<(u16, u8)>, u8)> {
    let mut trial = set.to_vec();
    let mut spent = 0;
    while locked(tree, &trial, skill).is_some() {
        if spent == most {
            return None;
        }
        let opener = open.iter().filter_map(|&id| tree.skill(id)).find(|other| {
            other.id != skill.id
                && other.branch() == skill.branch()
                && other.row < skill.row
                && points_of(&trial, other.id) < other.levels_amount
                && excluded_by(tree, &trial, other).is_none()
                && locked(tree, &trial, other).is_none()
        })?;
        add_point(&mut trial, opener.id, 1);
        spent += 1;
    }
    Some((trial, spent))
}

/// The intents `blocks`, each with its own points, spent in turn against `tree` (see [`SkillIntent`]); the set is checked by
/// [`SkillsTree::validate`] at its level.
pub fn resolve(tree: &SkillsTree, blocks: &[SkillIntent]) -> Result<ResolvedBuild, SkillError> {
    let mut set: Vec<(u16, u8)> = Vec::new();
    let mut why: Vec<(u16, Short)> = Vec::new();
    let mut unspent = 0u8;
    for block in blocks {
        let mut left = block.points;
        for &id in block.want {
            let Some(skill) = tree.skill(id) else {
                why.push((id, Short::Unknown));
                continue;
            };
            let held = points_of(&set, id);
            if held >= skill.levels_amount || left == 0 {
                continue;
            }
            if let Some(other) = excluded_by(tree, &set, skill) {
                why.push((id, Short::Exclusive(other)));
                continue;
            }
            if let Some(unlocked) = locked(tree, &set, skill) {
                // Keep a point for the skill itself.
                match open_row(tree, &set, skill, block.open, left - 1) {
                    Some((opened, spent)) => {
                        set = opened;
                        left -= spent;
                    }
                    None => {
                        why.push((id, Short::Locked { needs: skill.branch_points, unlocked }));
                        continue;
                    }
                }
            }
            let give = (skill.levels_amount - points_of(&set, id)).min(left);
            add_point(&mut set, id, give);
            left -= give;
        }
        unspent += left;
    }
    let level: u32 = set.iter().map(|&(_, points)| u32::from(points)).sum();
    let level = u8::try_from(level).map_err(|_| SkillError::OverLevel { spent: level, level: u8::MAX })?;
    tree.validate(level, &set)?;
    let mut short = Vec::new();
    for block in blocks {
        for &id in block.want {
            if short.iter().any(|s: &Shortfall| s.skill == id) {
                continue;
            }
            let ranks = tree.skill(id).map_or(0, |skill| skill.levels_amount);
            let got = points_of(&set, id);
            if tree.skill(id).is_some() && got >= ranks {
                continue;
            }
            let reason = why.iter().rev().find(|&&(other, _)| other == id).map_or(Short::Points, |&(_, reason)| reason);
            short.push(Shortfall { skill: id, got, ranks, why: reason });
        }
    }
    let modifiers = tree.modifiers(&set);
    Ok(ResolvedBuild { skills: set, level, unspent, short, modifiers })
}

/// Every tier's build without and with the owner's kit's pouch (and the medical block while it is on), resolved once against
/// the players' tree ([`SkillsTree::shared`]) and logged; the bots start only on these.
#[derive(Clone, Debug, PartialEq)]
pub struct BotBuilds {
    /// By [`BOT_SKILL_TIERS`]'s order: without the pouch, with it.
    builds: Vec<[ResolvedBuild; 2]>,
}

impl BotBuilds {
    /// The intents of each tier on `tree`, with the pouch or without, the medical block when `medical`, and the tier's last
    /// block when they open it ([`last_block`]).
    pub fn intents(tree: &SkillsTree, tier: &BotSkillTier, pouch: bool, medical: bool) -> Vec<SkillIntent> {
        let mut blocks = vec![tier.intent];
        if pouch {
            blocks.push(AMMO_POUCH);
        }
        if medical {
            blocks.push(MEDICAL);
        }
        if last_block(tree, pouch, medical) {
            blocks.push(tier.last);
        }
        blocks
    }

    /// Every build against `tree`.
    pub fn resolve(tree: &SkillsTree, medical: bool) -> Result<Self, BuildRefused> {
        let builds = BOT_SKILL_TIERS
            .iter()
            .map(|tier| {
                let one = |pouch: bool| {
                    let intents = Self::intents(tree, tier, pouch, medical);
                    resolve(tree, &intents).map_err(|error| BuildRefused {
                        up_to_gear_level: tier.up_to_gear_level,
                        pouch,
                        skills: intents.iter().flat_map(|intent| intent.want.iter().map(|&id| (id, 0))).collect(),
                        error,
                    })
                };
                Ok([one(false)?, one(true)?])
            })
            .collect::<Result<_, BuildRefused>>()?;
        Ok(Self { builds })
    }

    /// The players' tree's, resolved and logged once a process.
    pub fn shared() -> Result<&'static Self, &'static BuildRefused> {
        static SHARED: std::sync::OnceLock<Result<BotBuilds, BuildRefused>> = std::sync::OnceLock::new();
        SHARED
            .get_or_init(|| {
                let builds = Self::resolve(SkillsTree::shared(), medical_skills());
                match &builds {
                    Ok(builds) => builds.log(),
                    Err(refused) => log::error!("{refused}: the bots do not start"),
                }
                builds
            })
            .as_ref()
    }

    /// The build of `tier` with the pouch or without.
    pub fn of(&self, tier: &BotSkillTier, pouch: bool) -> &ResolvedBuild {
        let index = BOT_SKILL_TIERS.iter().position(|other| other == tier).expect("a tier of BOT_SKILL_TIERS");
        &self.builds[index][usize::from(pouch)]
    }

    /// One line a build: the tier, what was wanted, the set, its level, what fell short and why.
    pub fn log(&self) {
        for (tier, builds) in BOT_SKILL_TIERS.iter().zip(&self.builds) {
            for (pouch, build) in [false, true].into_iter().zip(builds) {
                log::info!(
                    "the bots' skills, gear up to {}{}: wanted {}; resolved {:?}, level {} ({} points unspent); short {}",
                    tier.up_to_gear_level,
                    if pouch { " with the owner's kit" } else { "" },
                    Self::intents(SkillsTree::shared(), tier, pouch, medical_skills())
                        .iter()
                        .map(|intent| format!("{:?} (rows opened by {:?}) for {}", intent.want, intent.open, intent.points))
                        .collect::<Vec<_>>()
                        .join(" + "),
                    build.skills,
                    build.level,
                    build.unspent,
                    if build.short.is_empty() {
                        "none".to_owned()
                    } else {
                        build.short.iter().map(|s| format!("{} {}/{} ({:?})", s.skill, s.got, s.ranks, s.why)).collect::<Vec<_>>().join(", ")
                    },
                );
            }
        }
    }
}

/// The bots' builds ([`BotBuilds::shared`]); only called once the bots started, which they do only on builds the tree allows.
fn builds() -> &'static BotBuilds {
    BotBuilds::shared().expect("the bots' builds are refused by the skills tree; the bots are not started on them (BotBuilds)")
}

impl BotSkillTier {
    /// Its resolved build with the owner's kit `pouch` or without ([`BotBuilds`]).
    pub fn build(&self, pouch: bool) -> &'static ResolvedBuild {
        builds().of(self, pouch)
    }

    /// Its skills with the owner's kit `pouch` or without.
    pub fn skills_with(&self, pouch: bool) -> Vec<(u16, u8)> {
        self.build(pouch).skills.clone()
    }

    /// Its account level with the owner's kit `pouch` or without: the points its build spent.
    pub fn level_with(&self, pouch: bool) -> u8 {
        self.build(pouch).level
    }

    /// The player modifiers its skills give with the owner's kit `pouch`
    /// or without.
    pub fn modifiers_with(&self, pouch: bool) -> [f32; MODIFIERS] {
        self.build(pouch).modifiers
    }

    /// The tier of kits whose gear level is `gear_level`.
    pub fn for_gear_level(gear_level: u8) -> &'static BotSkillTier {
        BOT_SKILL_TIERS
            .iter()
            .find(|tier| gear_level <= tier.up_to_gear_level)
            .unwrap_or(&BOT_SKILL_TIERS[BOT_SKILL_TIERS.len() - 1])
    }

    /// The tier of a bot wearing `kits` ([`gear_level`]).
    pub fn for_kits(kits: &[&Loadout]) -> &'static BotSkillTier {
        Self::for_gear_level(gear_level(kits))
    }

    /// The player modifiers its skills give ([`Self::modifiers_with`],
    /// the owner's kit unless it is off).
    pub fn modifiers(&self) -> [f32; MODIFIERS] {
        self.modifiers_with(super::loadouts::new_kit())
    }
}

/// The one rule of a kit's gear level, the client's (PROVEN, 0x2F79A0; `session::v026g::matchmaking`, step 1): the
/// highest `match_making_level` of the items `held` (each its kit slot and dict id) times its slot's `slots_weight`,
/// plus a half, floored (0x2F7A9E). Which items count (a stack only while it has units) is the caller's: an account's
/// kit (`matchmaking::kit_level`), a bot's loadout ([`kit_gear_level`]), a match profile's kit
/// ([`match_kit_gear_level`]).
pub fn held_gear_level(held: impl IntoIterator<Item = (usize, u16)>) -> u8 {
    let weights = &Dictionary::shared().match_maker.slots_weight;
    let highest = held
        .into_iter()
        .filter_map(|(slot, dict_id)| {
            let level = item_params::item_params(dict_id)?.match_making_level;
            Some(f32::from(level) * weights.get(slot).copied().unwrap_or(1.0))
        })
        .fold(0.0_f32, f32::max);
    (highest + 0.5).floor().clamp(0.0, 255.0) as u8
}

/// A kit's gear level as the matchmaking counts a player's
/// (`session::v026g::matchmaking::kit_level`): [`held_gear_level`] of what it
/// holds, an item of no units left out.
pub fn kit_gear_level(kit: &Loadout) -> u8 {
    held_gear_level(
        kit.items
            .iter()
            .filter(|item| item.count > 0)
            .map(|item| (usize::from(item.slot), item.dict_id)),
    )
}

/// A match kit's gear level ([`held_gear_level`]; its slots index `items`), counted as the client counts an account's
/// kit (`matchmaking::kit_level`): a stack only while it has units in the slot and left of it (0x2F7A26..0x2F7A3A).
pub fn match_kit_gear_level(kit: &MatchKit, items: &[MatchItem]) -> u8 {
    let dictionary = Dictionary::shared();
    held_gear_level(kit.slots.iter().enumerate().filter_map(|(slot, held)| {
        let (index, count) = (*held)?;
        let item = items.get(usize::from(index))?;
        let empty = dictionary.is_stack(item.dict_id) && (count == 0 || item.condition_or_stack == 0);
        (!empty).then_some((slot, item.dict_id))
    }))
}

/// A match profile's gear level as the lobby counts an account's (`matchmaking::gear_level`): the highest
/// [`match_kit_gear_level`] of the kits it can play ([`KIT_USABLE`]); 0 with none.
pub fn profile_gear_level(profile: &MatchProfile) -> u8 {
    profile
        .kits
        .iter()
        .filter(|kit| kit.state == KIT_USABLE)
        .map(|kit| match_kit_gear_level(kit, &profile.items))
        .max()
        .unwrap_or(0)
}

/// The highest gear level of `kits` ([`kit_gear_level`]).
pub fn gear_level(kits: &[&Loadout]) -> u8 {
    kits.iter()
        .map(|kit| kit_gear_level(kit))
        .max()
        .unwrap_or(0)
}

/// What the type 1 (added) modifiers of `modifiers` add to `parameter`.
fn added(modifiers: &[Modifier], parameter: &str) -> f32 {
    modifiers
        .iter()
        .filter(|modifier| {
            modifier.kind == 1
                && modifier
                    .path
                    .strip_prefix("parameters/")
                    .is_some_and(|path| path == parameter)
        })
        .map(|modifier| modifier.value)
        .sum()
}

/// What an item adds to `parameter` (`max_carried_weight_modifier`,
/// `movement_speed_modifier`): its default modifications, which the client
/// adds from the item's config, and `modifications`, the `(id, defect)` it
/// carries on the wire.
pub fn item_added(dict_id: u16, modifications: &[(u32, bool)], parameter: &str) -> f32 {
    let table = Modifications::shared();
    let carried: f32 = modifications
        .iter()
        .map(|&(id, defect)| {
            if defect {
                table
                    .defect(id)
                    .map_or(0.0, |row| added(&row.modifiers, parameter))
            } else {
                table
                    .modification(id)
                    .map_or(0.0, |row| added(&row.modifiers, parameter))
            }
        })
        .sum();
    default_modifier(dict_id, parameter) + carried
}

/// What `item_weight` multiplies an item's weight by: `1 +` the sum of the
/// type 2 (multiplying) `parameters/weight` changes of its `modifications`
/// (the weight upgrades, -5 % to -15 %; the client's rule, as
/// [`Modifier::kind`]). The path was `weight` once, which no modification
/// has, so no weight upgrade ever lightened a bot.
pub fn item_weight(dict_id: u16, count: u32, modifications: &[(u32, bool)]) -> f32 {
    let table = Modifications::shared();
    let change: f32 = modifications
        .iter()
        .filter(|&&(_, defect)| !defect)
        .filter_map(|&(id, _)| table.modification(id))
        .flat_map(|row| &row.modifiers)
        .filter(|modifier| modifier.kind == 2 && modifier.path == "parameters/weight")
        .map(|modifier| modifier.value)
        .sum();
    item_params::carried_weight(dict_id, count) * (1.0 + change).max(0.0)
}

/// A slot item's modifications as the wire gives them, `(id, defect)`.
pub fn wire_mods(mods: &[u32]) -> Vec<(u32, bool)> {
    mods.iter().map(|&id| (id, false)).collect()
}

/// The carry limit includes the kit's `modifiers` (skills and whole-set bonus)
/// and each worn item's default and rolled carry bonuses.
pub fn carry_capacity(kit: &Loadout, modifiers: &[f32; MODIFIERS]) -> f32 {
    let items: f32 = kit
        .items
        .iter()
        .map(|item| {
            item_added(
                item.dict_id,
                &wire_mods(item.mods),
                "max_carried_weight_modifier",
            )
        })
        .sum();
    item_params::player().max_carried_weight + modifiers[MAX_CARRIED_WEIGHT] + items
}

/// The weight's share of its cost, 0 to 1: `t` of the module.
pub fn weight_cost(weight: f32, capacity: f32) -> f32 {
    let min = item_params::player().min_carried_weight;
    if capacity <= min {
        return if weight > min { 1.0 } else { 0.0 };
    }
    ((weight - min) / (capacity - min)).clamp(0.0, 1.0)
}

/// The body's speed factor (`kin::Kinematics::level_of` of the match
/// server's bots): `1 + movement_speed` of the skills and the items'
/// modifications (`items_movement`), plus the weight's node (see the
/// module). A weapon's own `movement_speed_modifier` (±0.05) is the
/// caller's to add to `items_movement`
/// ([`profile_movement_level_in`] does, with `weapon` set).
pub fn movement_level(
    weight: f32,
    capacity: f32,
    modifiers: &[f32; MODIFIERS],
    items_movement: f32,
) -> f32 {
    let index = |name| modifier_index(name).expect("a modifier of the 68");
    let carried = if modifiers[index("max_carried_weight_ultimate")] > 0.0 {
        0.0
    } else {
        item_params::player().max_carried_weight_movement_speed_modifier
            * (1.0 + modifiers[index("overweight_penalty")]).max(0.0)
            * weight_cost(weight, capacity)
    };
    (1.0 + modifiers[index("movement_speed")] + items_movement + carried).max(0.0)
}

/// [`movement_level`] of a match profile's `kit` (0 on): its items' weight
/// and modifications, its modifiers; the held weapon's own speed modifier
/// when the bots' upgrades are on ([`super::loadouts::upgrades_on`]). `None`
/// without that kit.
pub fn profile_movement_level(profile: &MatchProfile, kit: usize) -> Option<f32> {
    profile_movement_level_in(profile, kit, super::loadouts::upgrades_on())
}

/// [A385] The highest speed factor a bot body carries: [`profile_movement_candidates`] (each weapon in hands, and none) of
/// every kit of every role's profile ([`super::loadouts::bot_profile`]) at every tier, rusher kit and mask the game data has.
/// The walk cap of the fastest bot is `max_speed` 3.5 x this (`base_player::max_speed` 0x2DC010 runs the stance's speed through
/// the kit's movement modifiers, exactness 2026-11-14): the grid's rim jumps fly it ([`mapdata`]'s `Body::fastest_walk_cap`).
pub fn fastest_bot_movement_level() -> f32 {
    static FASTEST: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *FASTEST.get_or_init(fastest_of_every_bot)
}

fn fastest_of_every_bot() -> f32 {
    use super::loadouts::{BotEquipment, BotMask, BotRole, BotTier, bot_profile};
    let mut fastest = f32::MIN;
    for tier in BotTier::ALL {
        for &rusher in tier.rusher_kits() {
            for mask in BotMask::ALL {
                let equipment = BotEquipment { tier, rusher, mask };
                for role in BotRole::ALL {
                    let profile = bot_profile(0, 0, role, equipment);
                    for kit in 0..profile.kits.len() {
                        for level in profile_movement_candidates(&profile, kit).into_iter().flatten() {
                            fastest = fastest.max(level);
                        }
                    }
                }
            }
        }
    }
    fastest
}

/// The slot of weapon 1 in a profile's kit.
const WEAPON_SLOT: usize = 7;

/// [`profile_movement_level`], with the weapon in slot 7 adding its own
/// `parameters/movement_speed_modifier` (LIKELY: the client adds it to the
/// player modifier 4 while the weapon is held) if `weapon`.
pub fn profile_movement_level_in(profile: &MatchProfile, kit: usize, weapon: bool) -> Option<f32> {
    let kit = profile.kits.get(kit)?;
    let (mut weight, mut capacity_added, mut movement) = (0.0, 0.0, 0.0);
    for (slot, &(index, count)) in kit
        .slots
        .iter()
        .enumerate()
        .filter_map(|(slot, entry)| entry.as_ref().map(|entry| (slot, entry)))
    {
        let Some(item) = profile.items.get(usize::from(index)) else {
            continue;
        };
        if weapon && slot == WEAPON_SLOT {
            movement += held_weapon_term(&kit.modifiers, super::weapons::weapon(item.dict_id).map_or(0.0, |w| w.movement_speed_modifier));
        }
        weight += item_weight(item.dict_id, u32::from(count), &item.modifications);
        capacity_added += item_added(
            item.dict_id,
            &item.modifications,
            "max_carried_weight_modifier",
        );
        movement += item_added(item.dict_id, &item.modifications, "movement_speed_modifier");
    }
    let capacity = item_params::player().max_carried_weight
        + kit.modifiers[MAX_CARRIED_WEIGHT]
        + capacity_added;
    Some(movement_level(weight, capacity, &kit.modifiers, movement))
}

/// [A331] The speed factor F of a match profile's `kit` (0 on) for each weapon its slots could have in hands, and with none: the
/// client's `max(0, 1 + S4)` (`apply_modifier` 0x2D5AE0, enum 4; [`movement_level`]) with the kit's items, skills and
/// modifications, the carried weight, and the held weapon's own
/// `parameters/movement_speed_modifier` (a node added in `weapon_core::initialize` 0x2E2C9C, removed in `deactivate` 0x2E2E9F; the
/// weight is the kit's items alone, as the client's own `w` on live worlds).
/// fx-review's A332 check: with the kit in use and the weapon in hands it gives the humans' measured level to about 0.01 (16 live
/// matches). The first is the weapon in slot 7 (the primary), if any; then the kit's other weapons; the last, none. `None`
/// without that kit.
pub fn profile_movement_candidates(profile: &MatchProfile, kit: usize) -> Option<Vec<f32>> {
    profile_kit_speeds(profile, kit).map(|speeds| speeds.candidates())
}

/// [A388 (e) gap 18] The victory item's (the battery's) config: the only one of `gameplay/victory_items/` (the exe names it at
/// 0x2F2611, string 0xA12970).
pub const VICTORY_ITEM: &str = "gameplay/victory_items/default.options";

/// [A388 (e) gap 18] The battery's own movement term, the game data's `parameters/movement_speed_modifier` of [`VICTORY_ITEM`]
/// (-0.05 in the live data): `victory_item_core`'s constructor 0x3000A0 reads it (0x300163..0x300184: a float, an int converted)
/// into a movement-speed node (index 4, 0x30019D) that `initialize` 0x300B20 links into its user's kit list while it is held
/// (0x300C24..0x300C77), so it enters S4 like every other term (F = max(0, 1 + S4), 0x2DBB50). None where the data lacks it.
pub fn carried_battery_term() -> Option<f32> {
    static TERM: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *TERM.get_or_init(|| {
        let bytes = super::game_data::shared().file(VICTORY_ITEM)?;
        let config = binary_config_parser::tree::ConfigValue::parse(bytes).ok()?;
        config.get("parameters")?.get("movement_speed_modifier")?.as_f32()
    })
}

/// [A334] A kit's speed factor F with each of its weapons in hands, by the weapon's kit slot, and with none
/// ([`profile_kit_speeds`]).
#[derive(Clone, Debug, PartialEq)]
pub struct KitSpeeds {
    /// Each weapon's kit slot and F with it in hands, by ascending slot.
    pub held: Vec<(u8, f32)>,
    /// F with empty hands.
    pub none: f32,
}

impl KitSpeeds {
    /// F with the weapon of kit slot `slot` in hands; with none, or a slot that holds no weapon, empty hands.
    pub fn in_hands(&self, slot: Option<u8>) -> f32 {
        slot.and_then(|slot| self.held.iter().find(|&&(s, _)| s == slot)).map_or(self.none, |&(_, level)| level)
    }

    /// Every value, the primary (slot 7) in hands first, then the other weapons, then empty hands
    /// ([`profile_movement_candidates`]).
    pub fn candidates(&self) -> Vec<f32> {
        let mut held = self.held.clone();
        held.sort_by_key(|&(slot, _)| usize::from(slot) != WEAPON_SLOT);
        held.into_iter().map(|(_, level)| level).chain(std::iter::once(self.none)).collect()
    }
}

/// [A334] [`KitSpeeds`] of a match profile's `kit`: as [`profile_movement_candidates`], by slot. `None` without that kit.
pub fn profile_kit_speeds(profile: &MatchProfile, kit: usize) -> Option<KitSpeeds> {
    let entry = profile.kits.get(kit)?;
    Some(kit_speeds(&profile.items, &entry.slots, &entry.modifiers))
}

/// A kit's slots as a profile has them, `(index into items, count)` by slot, each with its item; an index no item has is
/// skipped.
fn kit_items<'a>(
    items: &'a [MatchItem],
    slots: &'a [Option<(u16, u16)>],
) -> impl Iterator<Item = (usize, &'a MatchItem, u16)> + 'a {
    slots.iter().enumerate().filter_map(|(slot, held)| {
        let (index, count) = (*held)?;
        Some((slot, items.get(usize::from(index))?, count))
    })
}

/// What a kit weighs and what it carries before its wearer is overburdened (the lobby's weight box, `current / maximum`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KitCarry {
    /// kg, its items' ([`item_weight`]): the kit's items alone, the client's own `w` read from live worlds equals it
    /// (fx-review A334c: median 0.000, 94-95 % within 1.5 kg), with no loaded-round term.
    pub weight: f32,
    /// kg: `max_carried_weight` with the skills' and the items' carry ([`carry_capacity`]'s rule).
    pub capacity: f32,
}

/// [`KitCarry`] of a kit: its `slots` into `items` (a match profile's), worn with `modifiers` (its 68).
pub fn kit_carry(items: &[MatchItem], slots: &[Option<(u16, u16)>], modifiers: &[f32; MODIFIERS]) -> KitCarry {
    let (mut weight, mut capacity_added) = (0.0, 0.0);
    for (_, item, count) in kit_items(items, slots) {
        weight += item_weight(item.dict_id, u32::from(count), &item.modifications);
        capacity_added += item_added(item.dict_id, &item.modifications, "max_carried_weight_modifier");
    }
    KitCarry { weight, capacity: item_params::player().max_carried_weight + modifiers[MAX_CARRIED_WEIGHT] + capacity_added }
}

/// `S_i` of a kit, the client's sum of modifier `index` (`apply_modifier` 0x2D5AE0): the kit's float plus what every item's
/// modifications add to its parameter (`<name>_modifier`, [`item_added`]). A weapon's movement term is not one: it counts
/// only in hands ([`kit_speeds`]).
pub fn kit_modifier(items: &[MatchItem], slots: &[Option<(u16, u16)>], modifiers: &[f32; MODIFIERS], index: usize) -> f32 {
    let parameter = format!("{}_modifier", super::skills::MODIFIER_NAMES[index]);
    modifiers[index]
        + kit_items(items, slots)
            .map(|(_, item, _)| item_added(item.dict_id, &item.modifications, &parameter))
            .sum::<f32>()
}

/// What a held weapon's speed `term` adds for a kit worn with `modifiers`: nothing when it slows (at or under 0) and the
/// kit holds skill 112 Bear Arms (modifier 62, `move_speed_weapon_penalty`, > 0; fx-review A334: the same skip in 0x2E2C9C,
/// 0x2E37E4 and 0x2E2E9F), else the term.
fn held_weapon_term(modifiers: &[f32; MODIFIERS], term: f32) -> f32 {
    let skips_penalty = modifiers[modifier_index("move_speed_weapon_penalty").expect("a modifier of the 68")] > 0.0;
    if skips_penalty && term <= 0.0 { 0.0 } else { term }
}

/// [A334] [`KitSpeeds`] of a kit: its `slots` into `items` (a match profile's), worn with `modifiers` (its 68).
pub fn kit_speeds(items: &[MatchItem], slots: &[Option<(u16, u16)>], modifiers: &[f32; MODIFIERS]) -> KitSpeeds {
    let carry = kit_carry(items, slots, modifiers);
    let mut movement = 0.0;
    let mut weapons: Vec<(u8, f32)> = Vec::new();
    for (slot, item, _) in kit_items(items, slots) {
        let modified = item_added(item.dict_id, &item.modifications, "movement_speed_modifier");
        if let Some(weapon) = super::weapons::weapon(item.dict_id) {
            // A weapon's speed term, its modifications' included, counts only while it is the hands item (fx-review A334: the node
            // of weapon+0x61C, the item's parameters with its modifications, added on draw 0x2E2C9C, removed on holster 0x2E2E9F).
            weapons.push((slot as u8, weapon.movement_speed_modifier + modified));
        } else {
            movement += modified;
        }
    }
    let level = |held: f32| movement_level(carry.weight, carry.capacity, modifiers, movement + held_weapon_term(modifiers, held));
    KitSpeeds { held: weapons.iter().map(|&(slot, held)| (slot, level(held))).collect(), none: level(0.0) }
}

/// The body's regeneration with a kit: its `slots` into `items`, worn with `modifiers` ([`super::damage::BodyPart::regeneration`]
/// of the game data's body pool with the kit's sums of modifiers 2, 10 and 9 and Metabolism's rank). `None` where the game
/// data has no body.
pub fn kit_regeneration(
    items: &[MatchItem],
    slots: &[Option<(u16, u16)>],
    modifiers: &[f32; MODIFIERS],
) -> Option<super::damage::Regeneration> {
    let sum = |name| kit_modifier(items, slots, modifiers, modifier_index(name).expect("a modifier of the 68"));
    let body = super::damage::human().part("body")?;
    Some(body.regeneration(
        super::skills::metabolism_rank(modifiers),
        sum("health_regeneration_speed"),
        sum("engineer_success_chance"),
        sum("engineer_use_time"),
    ))
}

/// The modifiers of a bot wearing `kits`: its tier's skills.
pub fn bot_modifiers(kits: &[&Loadout]) -> [f32; MODIFIERS] {
    BotSkillTier::for_kits(kits).modifiers()
}

/// The modifier block of a bot's kit `kits[kit]`: its skills ([`bot_modifiers`]) and, when the
/// kit wears a whole armour set, the set's bonus ([`super::loadouts::kit_block`]), as a player's
/// kit carries it.
pub fn bot_kit_modifiers(kits: &[&Loadout], kit: usize) -> [f32; MODIFIERS] {
    let worn = kits.get(kit).into_iter().flat_map(|kit| kit.items.iter().map(|item| item.dict_id));
    super::loadouts::kit_block(&bot_modifiers(kits), worn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::loadouts::{BotEquipment, BotMask, BotRole, BotTier, KitSwitches, RusherKit, bot_kits, bot_kits_in, kit_block};
    use crate::v026g::skills::SkillError;

    /// The rusher kits of `tier` the game data in use can make.
    fn made_kits(tier: BotTier) -> impl Iterator<Item = RusherKit> {
        tier.rusher_kits()
            .iter()
            .copied()
            .filter(move |&kit| kit.worn_in(tier) == kit)
    }

    fn index(name: &str) -> usize {
        modifier_index(name).unwrap()
    }

    /// The weight upgrades lighten what they are on (the path was `weight`,
    /// which no modification has): gear 1062 and a weapon's 2062.
    #[test]
    fn a_weight_upgrade_lightens_the_piece() {
        let dictionary = Dictionary::shared();
        let table = Modifications::shared();
        for (name, id) in [("edge_torso_2", 1062), ("ak_74u", 2062)] {
            let dict_id = dictionary.item_named(name).unwrap().dict_id;
            let value = table.modification(id).unwrap().modifiers[0].value;
            assert!(value < 0.0, "{id}");
            let plain = item_weight(dict_id, 1, &[]);
            let upgraded = item_weight(dict_id, 1, &[(id, false)]);
            assert!(plain > 0.0, "{name}");
            assert!((upgraded - plain * (1.0 + value)).abs() < 1e-5, "{name}: {plain} {upgraded}");
        }
    }

    /// A bot's kit in a whole armour set carries the set's bonus beside its skills, as a player's
    /// does; its kit of mixed pieces carries the skills alone. The profile a match gets has each
    /// kit's own block.
    #[test]
    fn a_bots_kit_in_a_whole_set_carries_the_sets_bonus() {
        use crate::v026g::match_msgs::static_info::MatchProfile;
        use crate::v026g::armour_sets::ArmourSets;
        let dictionary = Dictionary::shared();
        let zubr = [(0, "ren_helmet_6"), (2, "ren_torso_6"), (4, "ren_legs_6"), (5, "ren_gloves_6"), (6, "ren_boots_6")];
        let mut mixed = zubr;
        mixed[4] = (6, "edge_boots_6");
        let whole = Loadout::from_names(dictionary, zubr).unwrap();
        let mixed = Loadout::from_names(dictionary, mixed).unwrap();
        let kits = [&whole, &mixed];
        let skills = bot_modifiers(&kits);
        let mut with_set = skills;
        let sets = ArmourSets::shared();
        sets.whole(whole.items.iter().map(|item| item.dict_id)).and_then(|set| set.bonus()).expect("the whole set's bonus").add_to(&mut with_set);
        assert_ne!(with_set, skills);
        assert_eq!(bot_kit_modifiers(&kits, 0), with_set);
        assert_eq!(bot_kit_modifiers(&kits, 1), skills);
        let profile = MatchProfile::from_loadouts("Bot-1", 0, &kits, skills, dictionary, 1);
        assert_eq!(profile.kits[0].modifiers, with_set);
        assert_eq!(profile.kits[1].modifiers, skills);
    }

    /// The held weapon's own speed modifier moves a bot's speed level, only
    /// when asked for.
    #[test]
    fn the_held_weapons_own_speed_modifier_moves_the_level() {
        // The old kit: these rules are those of the kit before the owner's choices, which are the defaults now.
        let _kit = KitSwitches::OFF.scope();
        use crate::v026g::loadouts::RusherKits;
        use crate::v026g::match_msgs::static_info::MatchProfile;
        let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
        let kits = bot_kits(equipment, BotRole::Flanker);
        let weapon = crate::v026g::weapons::weapon(kits[0].slot(7).unwrap().dict_id).unwrap();
        assert_ne!(weapon.movement_speed_modifier, 0.0, "{}", weapon.name);
        let profile = MatchProfile::from_loadouts(
            "Bot-1",
            0,
            &[kits[0]],
            [0.0; MODIFIERS],
            Dictionary::shared(),
            1,
        );
        let off = profile_movement_level_in(&profile, 0, false).unwrap();
        let on = profile_movement_level_in(&profile, 0, true).unwrap();
        assert!((on - off - weapon.movement_speed_modifier).abs() < 1e-5, "{off} {on}");
        // Off by the switch: the plain level.
        assert_eq!(profile_movement_level(&profile, 0), Some(off));
        // With 112 Bear Arms a weapon that slows adds nothing, as in the kit's speeds ([`kit_speeds`]); one that speeds adds.
        let mut bear_arms = [0.0; MODIFIERS];
        bear_arms[index("move_speed_weapon_penalty")] = 1.0;
        let profile = MatchProfile::from_loadouts("Bot-1", 0, &[kits[0]], bear_arms, Dictionary::shared(), 1);
        let off = profile_movement_level_in(&profile, 0, false).unwrap();
        let on = profile_movement_level_in(&profile, 0, true).unwrap();
        let added = weapon.movement_speed_modifier.max(0.0);
        assert!((on - off - added).abs() < 1e-5, "{off} {on}");
        let primary = profile_kit_speeds(&profile, 0).unwrap().in_hands(Some(7));
        assert!((on - primary).abs() < 1e-5, "the first guess is the kit's speed with the primary in hands: {on} {primary}");
    }

    /// [A331] The kit's candidates: the primary in hands first, the plain level last, the weight the kit's items alone (A334c).
    #[test]
    fn the_candidates_have_the_primary_first_and_the_plain_level_last() {
        let _kit = KitSwitches::OFF.scope();
        use crate::v026g::loadouts::RusherKits;
        use crate::v026g::match_msgs::static_info::MatchProfile;
        let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
        let kits = bot_kits(equipment, BotRole::Flanker);
        let weapon = crate::v026g::weapons::weapon(kits[0].slot(7).unwrap().dict_id).unwrap();
        let profile = MatchProfile::from_loadouts("Bot-1", 0, &[kits[0]], [0.0; MODIFIERS], Dictionary::shared(), 1);
        let speeds = profile_kit_speeds(&profile, 0).unwrap();
        let candidates = speeds.candidates();
        assert_eq!(candidates, profile_movement_candidates(&profile, 0).unwrap());
        assert!(candidates.len() >= 2, "{candidates:?}");
        let plain = *candidates.last().unwrap();
        assert!((candidates[0] - plain - weapon.movement_speed_modifier).abs() < 1e-5, "the primary's own modifier: {candidates:?}");
        assert!((speeds.in_hands(Some(7)) - candidates[0]).abs() < 1e-6 && speeds.in_hands(None) == plain);
        // The plain level is the kit's level with no weapon in hands (the kit's weapons carry no modifications here).
        let without = profile_movement_level_in(&profile, 0, false).unwrap();
        assert!((plain - without).abs() < 1e-5, "{plain} {without}");
        assert_eq!(profile_movement_candidates(&profile, 1), None);
    }

    /// Every tier and role, with each rusher kit the data can make, the
    /// owner's kit and the upgrades off and on.
    fn every_bot() -> Vec<(BotEquipment, BotRole, bool, bool)> {
        let mut all = Vec::new();
        for new in [false, true] {
            for upgrades in [false, true] {
                for tier in BotTier::ALL {
                    for rusher in made_kits(tier) {
                        let equipment = BotEquipment { tier, rusher, mask: BotMask::Table };
                        for role in BotRole::ALL {
                            all.push((equipment, role, new, upgrades));
                        }
                    }
                }
            }
        }
        all
    }

    /// The last blocks' fillers: the skills that take the points left, the first a skill the bots' code learns takes.
    const LAST_FILLERS: [u16; 2] = [105, 110];

    /// What every resolved build must be on any tree: a set the skills window allows at its level (and no less), one a
    /// player's saved set would keep ([`SkillsTree::settle`]), the higher tiers keeping what the lower have, the carry path
    /// (209) at all its ranks, the pouch's 109 and (while it is on) the medical block's three skills at all theirs, (where the
    /// tree opens it) the last block's skills at all theirs, no wanted row left locked, and the skills left out absent.
    fn the_builds_hold(tree: &SkillsTree, medical: bool) -> BotBuilds {
        let builds = BotBuilds::resolve(tree, medical).expect("the tree allows every build");
        let ranks = |id: u16| tree.skill(id).map_or(0, |skill| skill.levels_amount);
        let mut last: Option<&BotSkillTier> = None;
        for tier in &BOT_SKILL_TIERS {
            for pouch in [false, true] {
                let build = builds.of(tier, pouch);
                let spent: u32 = build.skills.iter().map(|&(_, points)| u32::from(points)).sum();
                assert_eq!(spent, u32::from(build.level), "{tier:?} {pouch}");
                assert_eq!(tree.validate(build.level, &build.skills), Ok(()), "{tier:?} {pouch}");
                assert_eq!(
                    tree.validate(build.level - 1, &build.skills),
                    Err(SkillError::OverLevel { spent, level: build.level - 1 }),
                    "{tier:?} {pouch}"
                );
                assert_eq!(tree.settle(build.level, &build.skills), build.skills, "{tier:?} {pouch}");
                assert_eq!(build.modifiers, tree.modifiers(&build.skills));
                let wanted: u32 =
                    BotBuilds::intents(tree, tier, pouch, medical).iter().map(|intent| u32::from(intent.points)).sum();
                assert_eq!(spent + u32::from(build.unspent), wanted, "{tier:?} {pouch}");
                // Every wanted row opened: what fell short, fell short of points.
                assert!(build.short.iter().all(|short| short.why == Short::Points), "{tier:?} {pouch}: {:?}", build.short);
                // The carry path at its most.
                assert_eq!(points_of(&build.skills, 209), ranks(209), "{tier:?} {pouch}");
                assert_eq!(points_of(&build.skills, 109), if pouch { ranks(109) } else { 0 }, "{tier:?} {pouch}");
                for id in [302, 312, 311] {
                    assert_eq!(points_of(&build.skills, id), if medical { ranks(id) } else { 0 }, "{tier:?} {pouch} {id}");
                }
                // The last block, where the tree opens it: every skill it wants at all its ranks but the fillers
                // ([`LAST_FILLERS`]), which take the points left.
                if last_block(tree, pouch, medical) {
                    for &id in tier.last.want.iter().filter(|id| !LAST_FILLERS.contains(id)) {
                        assert_eq!(points_of(&build.skills, id), ranks(id), "{tier:?} {pouch} {id}");
                    }
                }
                // None of the skills left out (see the table): 213 and 214 (the carry), 321 (a speed the movement model
                // drops), 402 (a cloud longer than the bots' model), 334 (322 excludes it); 102, 103 and 108 only with the
                // pouch.
                for left_out in [213, 214, 321, 402, 334] {
                    assert_eq!(points_of(&build.skills, left_out), 0, "{left_out}");
                }
                if !pouch {
                    for left_out in [102, 103, 108] {
                        assert_eq!(points_of(&build.skills, left_out), 0, "{left_out}");
                    }
                }
            }
            // Higher tiers keep what the lower had.
            if let Some(lower) = last {
                assert!(tier.up_to_gear_level > lower.up_to_gear_level);
                for pouch in [false, true] {
                    let (low, high) = (builds.of(lower, pouch), builds.of(tier, pouch));
                    assert!(high.level >= low.level, "{tier:?} {pouch}");
                    for &(id, points) in &low.skills {
                        assert!(points_of(&high.skills, id) >= points, "{tier:?} {pouch}: {id}");
                    }
                }
            }
            last = Some(tier);
            // The pouch changes only what its own skills set: the extra bag, reloads, weapon swaps, speed while aiming, the
            // bolt; no aim, damage or protection. With it comes the last block where the tree opens it, which changes
            // what its own skills set.
            let (off, on) = (builds.of(tier, false).modifiers, builds.of(tier, true).modifiers);
            let last: Vec<u16> = if last_block(tree, true, medical) { [tier.last.want, tier.last.open].concat() } else { Vec::new() };
            let pouch_sets: Vec<usize> = AMMO_POUCH
                .want
                .iter()
                .chain(AMMO_POUCH.open)
                .chain(&last)
                .filter_map(|&id| tree.skill(id))
                .flat_map(|skill| skill.levels.iter().flatten().map(|&(modifier, _)| modifier))
                .collect();
            for i in (0..MODIFIERS).filter(|&i| (off[i] - on[i]).abs() > 1e-6) {
                assert!(pouch_sets.contains(&i), "{tier:?}: {}", super::super::skills::MODIFIER_NAMES[i]);
            }
            assert_eq!(on[index("ammo_bags")], 1.0);
            assert_eq!(off[index("ammo_bags")], 0.0);
        }
        // The tiers by the kits' gear level.
        let tier = |gear| BotSkillTier::for_gear_level(gear).up_to_gear_level;
        assert_eq!([tier(0), tier(5), tier(6), tier(7), tier(10), tier(11), tier(15), tier(16)], [6, 6, 6, 10, 10, 15, 15, 15]);
        builds
    }

    /// On the tests' tree (0.26g's own archive: five ranks a stock skill, no medical tab) the intents resolve to the sets the
    /// tiers listed by hand until the tree changed, so nothing changes there.
    #[test]
    fn every_tier_is_a_set_a_player_could_have() {
        let tree = SkillsTree::shared();
        let builds = the_builds_hold(tree, false);
        let sets = |pouch: bool| BOT_SKILL_TIERS.iter().map(|tier| builds.of(tier, pouch).skills.clone()).collect::<Vec<_>>();
        assert_eq!(
            sets(false),
            [
                vec![(101, 5), (204, 5), (209, 5)],
                vec![(101, 5), (201, 5), (204, 5), (209, 5)],
                vec![(101, 5), (201, 5), (204, 5), (209, 5), (202, 5), (208, 5)],
            ]
        );
        let pouch = [(102, 5), (104, 2), (108, 3), (109, 1)];
        for (with, without) in sets(true).iter().zip(sets(false)) {
            assert_eq!(*with, [without.as_slice(), &pouch].concat());
        }
        let levels = |pouch| BOT_SKILL_TIERS.iter().map(|tier| builds.of(tier, pouch).level).collect::<Vec<_>>();
        assert_eq!(levels(false), [15, 20, 30]);
        assert_eq!(levels(true), [26, 31, 41]);
        // What the top tier's skills give.
        let top = builds.of(&BOT_SKILL_TIERS[2], false).modifiers;
        assert_eq!(top[MAX_CARRIED_WEIGHT], 10.0);
        assert!((top[index("aim_time")] + 0.1).abs() < 1e-6);
        assert!((top[index("movement_speed")] - 0.05).abs() < 1e-6);
        assert!((top[index("overweight_penalty")] + 0.25).abs() < 1e-6);
        assert!((top[index("stamina_regeneration_speed")] - 0.1).abs() < 1e-6);
        assert!((top[index("stamina_spending_speed_skill")] + 0.1).abs() < 1e-6);
        assert_eq!(top[index("can_sprint")], 0.0);
        assert_eq!(top[index("max_carried_weight_ultimate")], 0.0);
        let with = builds.of(&BOT_SKILL_TIERS[2], true).modifiers;
        assert!((with[index("reload_speed")] - 0.12).abs() < 1e-6);
        assert!((with[index("change_weapon_speed")] - 0.15).abs() < 1e-6);
        assert!((with[index("movement_speed_when_aiming")] - 0.05).abs() < 1e-6);
    }

    /// The resolver alone, on a small tree of its own: a locked row is opened by the intent's openers in the rows above, no
    /// more than its threshold needs and none for themselves, keeping a point for the skill; a row they can not open is
    /// reported; where the points run out, the least wanted go without.
    #[test]
    fn an_intent_opens_a_locked_row_with_its_openers() {
        let skill = |id: u16, ranks: u8, needs: u32, row: u8| super::super::skills::Skill {
            id,
            levels_amount: ranks,
            branch_points: needs,
            antiskills: Vec::new(),
            column: 1,
            row,
            levels: vec![vec![(0, 1.0)]; usize::from(ranks)],
            unknown_modifiers: Vec::new(),
            name: String::new(),
            description: String::new(),
        };
        let tree = SkillsTree {
            skills: vec![skill(201, 3, 0, 1), skill(204, 3, 0, 1), skill(209, 5, 5, 2), skill(211, 3, 15, 4)],
        };
        let one = |want: &'static [u16], open: &'static [u16], points| {
            resolve(&tree, &[SkillIntent { want, open, points }]).unwrap()
        };
        // 204 alone gives 3 of the 5 209's row needs: the opener 201 gives the 2 more and no more, 209 its five.
        let build = one(&[204, 209], &[201], 15);
        assert_eq!(build.skills, [(204, 3), (201, 2), (209, 5)]);
        assert_eq!((build.level, build.unspent), (10, 5));
        assert!(build.short.is_empty());
        // Short of points: the least wanted (209) goes with less; the opener's two are spent first.
        let build = one(&[204, 209], &[201], 9);
        assert_eq!(build.skills, [(204, 3), (201, 2), (209, 4)]);
        assert_eq!(build.short, [Shortfall { skill: 209, got: 4, ranks: 5, why: Short::Points }]);
        // No opener: 209 is reported, its points stay unspent.
        let build = one(&[204, 209], &[], 15);
        assert_eq!(build.skills, [(204, 3)]);
        assert_eq!(build.short, [Shortfall { skill: 209, got: 0, ranks: 5, why: Short::Locked { needs: 5, unlocked: 0 } }]);
        // A row the rows above can not reach (6 of 15 at most) stays locked, and the openers keep their points; an unknown
        // skill is reported.
        let build = one(&[211, 201, 204, 999], &[201, 204], 20);
        assert_eq!(build.skills, [(201, 3), (204, 3)]);
        assert!(build.short.iter().any(|s| s.skill == 211 && matches!(s.why, Short::Locked { needs: 15, .. })));
        assert!(build.short.contains(&Shortfall { skill: 999, got: 0, ranks: 0, why: Short::Unknown }));
        // Not one point more than the intent has: no point left for 209, so no opener either.
        let build = one(&[204, 209], &[201], 3);
        assert_eq!(build.skills, [(204, 3)]);
        assert_eq!(build.short, [Shortfall { skill: 209, got: 0, ranks: 5, why: Short::Points }]);
    }

    /// A skill of a tab as an edit list builds it: `(id, ranks, branch_points, column, row, antiskills)`.
    type TabRow = (u16, u8, u32, u8, u8, &'static [u16]);

    /// The medical tab of `rows`.
    fn medical_tab(rows: &[TabRow]) -> SkillsTree {
        let mut skills: Vec<super::super::skills::Skill> = rows
            .iter()
            .map(|&(id, levels_amount, branch_points, column, row, antiskills)| super::super::skills::Skill {
                id,
                levels_amount,
                branch_points,
                antiskills: antiskills.to_vec(),
                column,
                row,
                levels: vec![Vec::new(); usize::from(levels_amount)],
                unknown_modifiers: Vec::new(),
                name: String::new(),
                description: String::new(),
            })
            .collect();
        skills.sort_by_key(|skill| skill.id);
        SkillsTree { skills }
    }

    /// [A341, A372] [`MEDICAL`] on the medical tab of `scripts/content-edit/medical-skills-1.json`: the tree of 2026-11-19
    /// (revision 57 on; the same rows as `skills.rs`'s `medical_tree`) opens row 2 with 342 Brothers in Arms and gives
    /// 302:2, 342:1, 312:3, 311:3, its 9 points, nothing locked or short; revision 56's tree (301 in row 1, 342 in row 3)
    /// opens it with 301 as before, 302:2, 301:1, 312:3, 311:3 (311 short of its five ranks there).
    #[test]
    fn the_medical_block_opens_row_2_on_both_trees() {
        #[rustfmt::skip]
        let now = medical_tab(&[
            (342, 1, 0, 2, 1, &[]), (302, 2, 0, 3, 1, &[]),
            (301, 3, 3, 1, 2, &[]), (311, 3, 3, 2, 2, &[]), (312, 3, 3, 3, 2, &[]), (314, 3, 3, 4, 2, &[]),
            (303, 2, 7, 1, 3, &[]), (321, 3, 7, 2, 3, &[]), (324, 3, 7, 4, 3, &[]),
            (323, 4, 12, 1, 4, &[]), (332, 5, 12, 2, 4, &[]), (333, 3, 12, 4, 4, &[]),
            (334, 1, 17, 2, 5, &[322]), (322, 1, 17, 3, 5, &[334]),
        ]);
        let build = resolve(&now, &[MEDICAL]).expect("the tree allows the block");
        assert_eq!(build.skills, [(302, 2), (342, 1), (312, 3), (311, 3)]);
        assert_eq!((build.level, build.unspent), (9, 0));
        assert!(build.short.is_empty(), "{:?}", build.short);
        // Without 342 among the openers row 2 stays locked there (301 is in row 2 itself): what main's tree did to the
        // block of before.
        let before = SkillIntent { open: &[301], ..MEDICAL };
        let locked = resolve(&now, &[before]).expect("the tree allows what is left");
        assert_eq!(locked.skills, [(302, 2)]);
        assert!(locked.short.iter().any(|s| s.skill == 312 && matches!(s.why, Short::Locked { needs: 3, unlocked: 0 })));
        #[rustfmt::skip]
        let rev56 = medical_tab(&[
            (301, 3, 0, 2, 1, &[]), (302, 2, 0, 3, 1, &[]),
            (311, 5, 3, 1, 2, &[]), (313, 2, 3, 3, 2, &[]), (312, 3, 3, 4, 2, &[]),
            (342, 2, 10, 1, 3, &[]), (303, 2, 10, 2, 3, &[]), (321, 3, 10, 4, 3, &[]),
            (332, 5, 15, 2, 4, &[]), (323, 4, 15, 3, 4, &[]), (333, 4, 15, 4, 4, &[]),
            (331, 1, 20, 2, 5, &[322]), (322, 1, 20, 3, 5, &[331]),
        ]);
        let build = resolve(&rev56, &[MEDICAL]).expect("the tree allows the block");
        assert_eq!(build.skills, [(302, 2), (301, 1), (312, 3), (311, 3)]);
        assert_eq!((build.level, build.unspent), (9, 0));
        // 311 has five ranks there, two more than the block's points reach.
        assert_eq!(build.short, [Shortfall { skill: 311, got: 3, ranks: 5, why: Short::Points }]);
    }

    /// The live tree's layout (revision 98's game data, `scripts/content-edit/*.json`): each skill's ranks, threshold, place
    /// and exclusions, in the aim, survival, medical, technical and artefact tabs; no modifiers but 109's ammo bag.
    fn live_layout() -> SkillsTree {
        #[rustfmt::skip]
        let mut tree = medical_tab(&[
            (101, 5, 0, 2, 1, &[]), (102, 3, 0, 3, 1, &[]), (103, 3, 5, 1, 2, &[]), (104, 2, 5, 4, 2, &[]),
            (105, 3, 10, 1, 3, &[]), (106, 3, 10, 2, 3, &[]), (107, 3, 10, 3, 3, &[]), (108, 3, 10, 4, 3, &[]),
            (109, 1, 15, 2, 4, &[]), (110, 3, 15, 3, 4, &[]), (112, 1, 15, 4, 4, &[]), (111, 1, 20, 2, 5, &[113]),
            (113, 1, 20, 3, 5, &[111]),
            (201, 3, 0, 2, 1, &[]), (204, 3, 0, 3, 1, &[]), (203, 2, 5, 1, 2, &[]), (209, 5, 5, 3, 2, &[]),
            (207, 2, 10, 1, 3, &[]), (208, 5, 10, 2, 3, &[]), (202, 5, 10, 4, 3, &[]), (205, 2, 15, 1, 4, &[]),
            (211, 3, 15, 2, 4, &[]), (213, 1, 20, 2, 5, &[214]), (214, 1, 20, 3, 5, &[213]),
            (342, 1, 0, 2, 1, &[]), (302, 2, 0, 3, 1, &[]), (324, 3, 0, 4, 1, &[]), (301, 3, 3, 1, 2, &[]),
            (311, 3, 3, 2, 2, &[]), (312, 3, 3, 3, 2, &[]), (314, 3, 3, 4, 2, &[]), (303, 2, 7, 1, 3, &[]),
            (321, 3, 7, 2, 3, &[]), (325, 3, 7, 4, 3, &[]), (323, 4, 12, 1, 4, &[]), (332, 5, 12, 2, 4, &[]),
            (333, 3, 12, 4, 4, &[]), (334, 1, 17, 2, 5, &[322]), (322, 1, 17, 3, 5, &[334]),
            (402, 3, 0, 1, 1, &[]), (404, 2, 0, 2, 1, &[]), (401, 3, 0, 3, 1, &[]), (403, 2, 0, 4, 1, &[]),
            (414, 2, 4, 1, 2, &[413]), (412, 1, 4, 2, 2, &[]), (411, 3, 4, 3, 2, &[]), (413, 2, 4, 4, 2, &[414]),
            (422, 1, 8, 2, 3, &[]), (423, 1, 8, 3, 3, &[]), (431, 3, 8, 4, 3, &[]), (432, 1, 12, 1, 4, &[]),
            (433, 2, 12, 3, 4, &[]), (442, 1, 12, 4, 4, &[]), (441, 3, 16, 1, 5, &[]), (443, 1, 16, 2, 5, &[]),
            (444, 1, 16, 3, 5, &[]), (445, 1, 16, 4, 5, &[]),
            (501, 3, 0, 2, 1, &[]), (502, 5, 0, 3, 1, &[]), (512, 5, 5, 3, 2, &[]), (513, 1, 5, 4, 2, &[]),
            (523, 4, 10, 1, 3, &[]), (521, 1, 10, 2, 3, &[]), (522, 1, 10, 3, 3, &[]), (534, 1, 10, 4, 3, &[]),
            (531, 1, 15, 1, 4, &[]), (532, 1, 15, 2, 4, &[]), (533, 1, 15, 3, 4, &[]), (535, 1, 15, 4, 4, &[]),
            (541, 1, 17, 2, 5, &[542]), (542, 1, 17, 3, 5, &[541]),
        ]);
        let bag = tree.skills.iter_mut().find(|skill| skill.id == 109).expect("109");
        bag.levels = vec![vec![(index("ammo_bags"), 1.0)]];
        tree
    }

    /// The builds with the owner's kit on the live tree, by tier: 78, 78 and 92 points.
    #[rustfmt::skip]
    const DOUBLED: [&[(u16, u8)]; 3] = [
        &[
            (101, 5), (204, 3), (201, 3), (209, 5), (102, 3), (104, 2), (108, 3), (103, 3), (109, 1), (302, 2),
            (342, 1), (312, 3), (311, 3), (202, 5), (112, 1), (207, 2), (404, 2), (324, 3), (332, 5),
            (322, 1), (106, 3), (107, 3), (113, 1), (401, 3), (203, 2), (205, 2), (211, 3), (502, 5),
        ],
        &[
            (101, 5), (201, 3), (204, 3), (209, 5), (102, 3), (104, 2), (108, 3), (103, 3), (109, 1), (302, 2),
            (342, 1), (312, 3), (311, 3), (202, 5), (112, 1), (207, 2), (404, 2), (324, 3), (332, 5),
            (322, 1), (106, 3), (107, 3), (113, 1), (401, 3), (203, 2), (205, 2), (211, 3), (502, 5),
        ],
        &[
            (101, 5), (201, 3), (204, 3), (209, 5), (202, 5), (208, 5), (102, 3), (104, 2), (108, 3), (103, 3),
            (109, 1), (302, 2), (342, 1), (312, 3), (311, 3), (112, 1), (207, 2), (404, 2), (324, 3), (332, 5),
            (322, 1), (106, 3), (107, 3), (211, 3), (113, 1), (401, 3), (203, 2), (205, 2), (502, 5), (501, 3),
            (512, 2), (523, 4),
        ],
    ];

    /// The last block on the live tree's layout ([`live_layout`]): with the owner's kit and the medical block it opens
    /// Strong Bones' row with 324, Additional Medicine's after it, the aim tab's rows 3 and 4 with the pouch's points and Forest
    /// Protection's with 501 and 512, and the builds come to 78, 78 and 92 points, every wanted skill at all its ranks
    /// ([`the_builds_hold`]). Without the pouch or the medical block it is off, and the builds are as before.
    #[test]
    fn the_last_block_doubles_the_points_on_the_live_trees_layout() {
        let tree = live_layout();
        assert!(last_block(&tree, true, true));
        assert!(!last_block(&tree, false, true) && !last_block(&tree, true, false));
        let builds = the_builds_hold(&tree, true);
        let with: Vec<&ResolvedBuild> = BOT_SKILL_TIERS.iter().map(|tier| builds.of(tier, true)).collect();
        for (build, doubled) in with.iter().zip(DOUBLED) {
            assert_eq!(build.skills, doubled);
            // Only the block's fillers fall short, of points.
            assert!(build.short.iter().all(|short| LAST_FILLERS.contains(&short.skill) && short.why == Short::Points), "{:?}", build.short);
        }
        assert_eq!(with.iter().map(|build| (build.level, build.unspent)).collect::<Vec<_>>(), [(78, 0), (78, 4), (92, 4)]);
        // The tiers' intents keep the tests' tree's points: on this tree gear 7-10 and 11-15 leave 4 of them.
        let without = |tier: &BotSkillTier| resolve(&tree, &[tier.intent, MEDICAL]).unwrap();
        for tier in &BOT_SKILL_TIERS {
            assert_eq!(builds.of(tier, false), &without(tier), "{tier:?}: the last block off without the pouch");
        }
        assert_eq!(BOT_SKILL_TIERS.map(|tier| without(&tier).level), [24, 25, 35]);
        // Without the medical block Strong Bones' row stays shut: the block is off.
        let plain = BotBuilds::resolve(&tree, false).unwrap();
        for tier in &BOT_SKILL_TIERS {
            assert_eq!(plain.of(tier, true), &resolve(&tree, &[tier.intent, AMMO_POUCH]).unwrap(), "{tier:?}");
        }
    }

    /// The client patch's packed fields of modifiers 43 and 45 (`medical_skills.rs` `const NAME: Field = Field::new(shift,
    /// bits, most)`, read as text: the patch crate is a static library), `(name, shift, bits, most)`.
    fn client_medical_fields() -> Vec<(String, u32, u32, u32)> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../client-patches/rust/patches/src/medical_skills.rs");
        let source = std::fs::read_to_string(path).expect("the client patch's medical_skills.rs");
        source
            .lines()
            .filter_map(|line| {
                let rest = line.strip_prefix("const ")?;
                let (name, args) = rest.split_once(": Field = Field::new(")?;
                let args: Vec<u32> = args.trim_end_matches(");").split(',').map(|v| v.trim().parse().unwrap()).collect();
                Some((name.to_owned(), args[0], args[1], args[2]))
            })
            .collect()
    }

    /// A packed modifier as the client reads one (`medical_skills.rs` `packed`): an exact integer of `bits` bits.
    fn packed(value: f32, bits: u32) -> Option<u32> {
        let most = ((1u32 << bits) - 1) as f32;
        ((0.0..=most).contains(&value) && value == (value as u32) as f32).then_some(value as u32)
    }

    /// The highest rank of Resistance in the artefact patch (`artefact_skills.rs`, `impl Resistance` `pub const MOST`).
    fn client_resistance_most() -> u32 {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../client-patches/rust/patches/src/artefact_skills.rs");
        let source = std::fs::read_to_string(path).expect("the client patch's artefact_skills.rs");
        let (_, after) = source.split_once("impl Resistance {").expect("impl Resistance");
        let line = after.lines().find(|line| line.trim().starts_with("pub const MOST: u8 = ")).expect("Resistance::MOST");
        line.trim().trim_start_matches("pub const MOST: u8 = ").trim_end_matches(';').parse().unwrap()
    }

    /// A build's packed modifiers as the game reads them, each within its field's cap: the medical ranks (43, 24 bits) and
    /// the antitoxin's (45, 16 bits) as `medical_skills.rs` `Skills::parse` (a rank over its cap makes the client drop the
    /// whole set), the technical tab's (47) as `technical_skills::Skills::parse` (exe patch 180's), and the artefact tab's
    /// (40) as `artefact_skills.rs` `Skills::parse` (an exact integer under 2^16, Resistance in bits 0..2 at most its cap).
    /// Returns the technical skills.
    fn the_game_reads_every_rank(build: &ResolvedBuild) -> technical_skills::Skills {
        let fields = client_medical_fields();
        let combo_names = ["NUMB_LEGS", "TAKE_COVER", "UNFLINCHING", "CONCENTRATION", "SECOND_WIND", "SHARP_EYE", "FLEET_FOOT"];
        assert_eq!(fields.len(), 9 + combo_names.len(), "{fields:?}");
        let m = &build.modifiers;
        let medical = packed(m[index("armored_trap")], 24).expect("modifier 43 an exact integer of 24 bits");
        let combo = packed(m[index("can_defuse_traps")], 16).expect("modifier 45 an exact integer of 16 bits");
        for (name, shift, bits, most) in &fields {
            let value = if combo_names.contains(&name.as_str()) { combo } else { medical };
            let rank = (value >> shift) & ((1 << bits) - 1);
            assert!(rank <= *most, "{name} at {rank} over the client's cap {most}: {:?}", build.skills);
        }
        let technical = technical_skills::Skills::parse(m[technical_skills::MODIFIER]).expect("modifier 47 the technical tab's");
        assert_eq!(technical.pack(), m[technical_skills::MODIFIER]);
        let artefact = m[index("artefact_power")];
        assert!((0.0..65536.0).contains(&artefact) && artefact == (artefact as u32) as f32, "modifier 40: {artefact}");
        let bits = artefact as u32;
        assert!(bits & 7 <= client_resistance_most() && (bits >> 9) & 7 <= 6, "modifier 40: {bits:#x}");
        technical
    }

    /// No bot kit is overburdened: every kit of every tier and role
    /// weighs less than the capacity its skills, set and pieces give, and
    /// its skills are those of its tier's gear level. Weight and capacity are
    /// printed (`--nocapture`).
    #[test]
    fn no_bot_kit_is_over_its_capacity() {
        assert_eq!(item_params::player().max_carried_weight, 30.0);
        for (equipment, role, new, upgrades) in every_bot() {
            let tier = equipment.tier;
            let owned = bot_kits_in(equipment, role, new, upgrades);
            let kits: Vec<&Loadout> = owned.iter().collect();
            let gear = gear_level(&kits);
            assert!(tier.levels().contains(&gear), "{tier} {role}: {gear}");
            let skills = BotSkillTier::for_kits(&kits);
            assert_eq!(
                skills.up_to_gear_level,
                (*tier.levels().end()).max(6),
                "{tier} {role}"
            );
            let skill_modifiers = skills.modifiers_with(new);
            for kit in kits {
                // A complete set can add capacity before the items' own carry upgrades.
                let modifiers = kit_block(&skill_modifiers, kit.items.iter().map(|item| item.dict_id));
                let base = item_params::player().max_carried_weight + modifiers[MAX_CARRIED_WEIGHT];
                let capacity = carry_capacity(kit, &modifiers);
                println!("{tier} {role} new={new}: kit {:.2} kg, capacity {capacity:.2} kg (skills and set {base:.2})", kit.weight());
                assert!(capacity >= base, "{tier} {role}: {capacity} {base}");
                assert!(capacity <= base + 5.0, "{tier} {role}: {capacity} {base}");
                assert!(kit.weight() < capacity, "{tier} {role}: {} of {capacity}", kit.weight());
            }
        }
    }

    #[test]
    fn the_speed_level_follows_the_weight_and_the_skills() {
        let none = [0.0; MODIFIERS];
        let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
        // Up to 20 kg nothing; at the capacity -20 %; between, in line.
        assert!(close(movement_level(20.0, 30.0, &none, 0.0), 1.0));
        assert!(close(movement_level(25.0, 30.0, &none, 0.0), 0.9));
        assert!(close(movement_level(30.0, 30.0, &none, 0.0), 0.8));
        assert!(close(movement_level(45.0, 30.0, &none, 0.0), 0.8));
        assert!(close(weight_cost(25.0, 40.0), 0.25));
        // The top tier: 40 kg, a quarter less of the cost, +5 %.
        let top = BOT_SKILL_TIERS[2].modifiers();
        assert!(close(movement_level(30.0, 40.0, &top, 0.0), 1.05 - 0.075));
        // Heavyweight: no speed lost to the weight.
        let mut heavy = none;
        heavy[index("max_carried_weight_ultimate")] = 1.0;
        assert!(close(movement_level(30.0, 30.0, &heavy, 0.0), 1.0));
        // A modification's movement speed adds.
        assert!(close(movement_level(0.0, 30.0, &none, -0.1), 0.9));
        // The defect 4080 takes 3 kg of capacity; the modification 1120
        // adds 1 kg.
        assert_eq!(
            item_added(0, &[(4080, true)], "max_carried_weight_modifier"),
            -3.0
        );
        assert_eq!(
            item_added(0, &[(1120, false)], "max_carried_weight_modifier"),
            1.0
        );
    }

    /// The rusher's SMG kit slows a bot no more than the SPAS-12 kit it
    /// replaces did: lighter in both tiers (the SMG, its ammo and the
    /// helmet weigh less than the shotgun and its shells, or the helmet is
    /// all it adds at 13-15), so no more of the weight's cost.
    #[test]
    fn the_rushers_smg_kit_is_no_slower_than_the_old_one() {
        use crate::v026g::match_msgs::static_info::MatchProfile;
        let level = |equipment: BotEquipment| {
            let kits = bot_kits(equipment, BotRole::Rusher);
            let profile = MatchProfile::from_loadouts(
                "bot",
                0,
                &kits,
                bot_modifiers(&kits),
                Dictionary::shared(),
                1,
            );
            profile_movement_level(&profile, 0).unwrap()
        };
        for tier in [BotTier::Mid, BotTier::High] {
            let smg = RusherKit::Smg.worn_in(tier);
            if smg == RusherKit::Control {
                continue;
            }
            let (new, old) = (
                level(BotEquipment { tier, rusher: smg, mask: BotMask::Table }),
                level(BotEquipment {
                    tier,
                    rusher: RusherKit::Control,
                    mask: BotMask::Table,
                }),
            );
            assert!(new >= old - 1e-6, "{tier}: {new} against {old}");
        }
    }

    /// Every bot kit of the owner's kit (every tier, role, rusher kit and mask, every pocket kit the bot tuning may choose)
    /// is one the game's layout keeps ([`KitLayout::kept`](crate::v026g::loadouts::KitLayout::kept) of its items and its
    /// tier's skills): each pocket item in a pocket its armour and skills open, no more units than that pocket holds of it,
    /// and the medicine to the pocket's units (Additional Medicine's one more included). Prints the live tuning's kits'
    /// pockets (`--nocapture`).
    fn every_bot_kit_is_kept_by_its_layout() {
        use crate::v026g::dictionary::PROFILE_SLOTS;
        use crate::v026g::loadouts::{
            BOT_BANDAGES, BOT_MEDKIT, BOT_MILITARY_MEDKIT_NAME, BotPocketKit, KitFrags, KitLayout, KitMedkit, KitSmoke,
            POCKET_SLOTS, PocketStore, bot_kits_in_kit,
        };
        let dictionary = Dictionary::shared();
        let live = BotPocketKit {
            store: PocketStore::default(),
            smoke: KitSmoke::RadioPlace,
            frags: KitFrags::SupportAndCamper,
            medkit: KitMedkit::Military,
        };
        for (equipment, role, _, _) in every_bot().into_iter().filter(|&(_, _, new, upgrades)| new && !upgrades) {
            for smoke in KitSmoke::ALL {
                for frags in KitFrags::ALL {
                    for medkit in KitMedkit::ALL {
                        let pockets = BotPocketKit { store: PocketStore::default(), smoke, frags, medkit };
                        let owned = bot_kits_in_kit(equipment, role, true, false, pockets);
                        let kits: Vec<&Loadout> = owned.iter().collect();
                        let skills = BotSkillTier::for_kits(&kits).modifiers_with(true);
                        for (k, kit) in kits.iter().enumerate() {
                            let at = format!("{} {role} kit {k} {pockets:?}", equipment.tier);
                            let layout =
                                KitLayout::of_kit(kit.items.iter().map(|item| (item.dict_id, wire_mods(item.mods))), &skills);
                            let mut slots = [None; PROFILE_SLOTS];
                            for item in kit.items.iter().filter(|item| POCKET_SLOTS.contains(&item.slot)) {
                                slots[usize::from(item.slot)] = Some((item.dict_id, item.count));
                            }
                            assert_eq!(layout.kept(&slots), slots, "{at}: a pocket the layout does not keep");
                            let mut shown = Vec::new();
                            for item in kit.items.iter().filter(|item| POCKET_SLOTS.contains(&item.slot)) {
                                let name = dictionary.item(item.dict_id).map_or("?", |row| row.name.as_str());
                                if [BOT_MEDKIT.name, BOT_BANDAGES.name, BOT_MILITARY_MEDKIT_NAME].contains(&name) {
                                    assert_eq!(item.count, layout.pocket_cells(item.dict_id).capacity, "{at}: {name}");
                                }
                                shown.push(format!("{}:{name} x{}", item.slot, item.count));
                            }
                            if pockets == live && equipment.mask == BotMask::Table {
                                println!("pockets {} {role} kit {k}: {} open: {}", equipment.tier, layout.pockets(), shown.join(", "));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_bot_kit_is_kept_by_its_layout_on_the_tests_data() {
        every_bot_kit_is_kept_by_its_layout();
    }

    /// The players' data (`SRP_GAME_DATA`), read once for the ignored tests of one run (a second `init` after a table was read
    /// is refused).
    fn live_data() {
        static READ: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        READ.get_or_init(|| crate::v026g::game_data::init().map(|_| ()).expect("SRP_GAME_DATA reads and passes srp's checks"));
    }

    /// On the live game data (`SRP_GAME_DATA`, the server's file) the same
    /// holds for every rusher kit of both higher tiers, the SMGs of the
    /// 0.29a3 weapons among them. Run alone:
    /// `SRP_GAME_DATA=<server-game-data.db> cargo test -p survarium --lib
    /// -- --ignored on_the_live_data_no_rusher_kit`
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data"]
    fn on_the_live_data_no_rusher_kit_is_over_its_capacity() {
        live_data();
        no_bot_kit_is_over_its_capacity();
        every_bot_kit_is_kept_by_its_layout();
        the_rushers_smg_kit_is_no_slower_than_the_old_one();
        a_bots_profile_gives_its_speed_level();
        for tier in [BotTier::Mid, BotTier::High] {
            assert_eq!(made_kits(tier).count(), RusherKit::ALL.len(), "{tier}");
        }
        // The fastest bot stays inside the band the grids' fixed fastest level stands for (`match-server`
        // `bots/tuning/grid.rs` `FASTEST_LEVEL_BAND`, 1.00-1.20: outside it the release warns and the grids need a rebuild).
        let fastest = fastest_of_every_bot();
        eprintln!("the fastest bot movement level: {fastest:.4}");
        assert!((1.0..=1.2).contains(&fastest), "{fastest}");
    }

    #[test]
    fn a_bots_profile_gives_its_speed_level() {
        // The old kit: these rules are those of the kit before the owner's choices, which are the defaults now.
        let _kit = KitSwitches::OFF.scope();
        use crate::v026g::match_msgs::static_info::MatchProfile;
        // Every kit out of the band, gathered so that one run names them all.
        let mut out = Vec::new();
        for (equipment, role, new, upgrades) in every_bot() {
            let tier = equipment.tier;
            let owned = bot_kits_in(equipment, role, new, upgrades);
            let kits: Vec<&Loadout> = owned.iter().collect();
            let skills = BotSkillTier::for_kits(&kits).modifiers_with(new);
            let profile =
                MatchProfile::from_loadouts("bot", 0, &kits, skills, Dictionary::shared(), 1);
            for (k, kit) in kits.iter().enumerate() {
                let modifiers = kit_block(&skills, kit.items.iter().map(|item| item.dict_id));
                assert_eq!(profile.kits[k].modifiers, modifiers, "{tier} {role} kit {k}");
                let capacity = carry_capacity(kit, &modifiers);
                // The items' own movement speed (their default
                // modifications and the upgrades they wear) and weight.
                let items: f32 = kit
                    .items
                    .iter()
                    .map(|item| {
                        item_added(
                            item.dict_id,
                            &wire_mods(item.mods),
                            "movement_speed_modifier",
                        )
                    })
                    .sum();
                let weight: f32 = kit
                    .items
                    .iter()
                    .map(|item| item_weight(item.dict_id, item.count, &wire_mods(item.mods)))
                    .sum();
                let expected = movement_level(weight, capacity, &modifiers, items);
                let level = profile_movement_level(&profile, k).unwrap();
                assert!(
                    (level - expected).abs() < 1e-5,
                    "{tier} {role}: {level} {expected}"
                );
                // The tiers' kits: under 31 kg of 40, so a few percent
                // slower at most (the owner's kit is 1.5 to 2.5 kg
                // heavier); the skills' and the armour's speed above.
                println!("{tier} {role} new={new} kit {k}: level {level:.4}, {weight:.2} kg of {capacity:.2}");
                if !(0.90..=1.15).contains(&level) {
                    out.push(format!("{tier} {role} new={new} kit {k}: {level} ({weight:.2} kg of {capacity:.2})"));
                }
            }
            assert_eq!(profile_movement_level(&profile, kits.len()), None);
        }
        assert!(out.is_empty(), "out of 0.90..=1.15: {out:#?}");
    }

    /// [A372] On the players' data (`SRP_GAME_DATA`, the live `server-game-data.db`; 0.26g's own archive has no medical tab):
    /// the builds the server resolves at its start hold ([`the_builds_hold`], the medical block on, the last block with the
    /// owner's kit), and the medical block changes only the client's packed ranks (modifier 43 `armored_trap`,
    /// `client-patches/rust/patches/src/medical_skills.rs` `Skills::parse`) and `drug_amount`. With the owner's kit the builds
    /// are those of the live tree's layout ([`DOUBLED`]): 78, 78 and 92 points, every packed rank read by the game within
    /// its cap ([`the_game_reads_every_rank`]). Prints each build (the owner's table). `tools/checks.tsv` `bot-skills-live`
    /// runs it on the server game data of the tree.
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the players' game data with the medical tab (tools/check bot-skills-live)"]
    fn on_the_live_data_every_build_is_a_set_the_tree_allows() {
        live_data();
        let tree = SkillsTree::shared();
        assert!(medical_skills(), "the data's tree has the medical block's skills and the switch is on");
        assert!(last_block(tree, true, true), "the data's tree has every last block's skills");
        let builds = the_builds_hold(tree, true);
        assert_eq!(BotBuilds::shared(), Ok(&builds));
        let packed = index("armored_trap");
        for (tier, doubled) in BOT_SKILL_TIERS.iter().zip(DOUBLED) {
            for pouch in [false, true] {
                let with = builds.of(tier, pouch);
                // The medical block alone, on the blocks before it.
                let before: Vec<SkillIntent> = [tier.intent].into_iter().chain(pouch.then_some(AMMO_POUCH)).collect();
                let (medical_on, medical_off) =
                    (resolve(tree, &[before.as_slice(), &[MEDICAL]].concat()).unwrap(), resolve(tree, &before).unwrap());
                let changed: Vec<usize> =
                    (0..MODIFIERS).filter(|&i| (medical_on.modifiers[i] - medical_off.modifiers[i]).abs() > 1e-6).collect();
                assert_eq!(changed, vec![packed, index("drug_amount")], "{tier:?} {pouch}");
                let medical: Vec<(u16, u8)> = medical_on
                    .skills
                    .iter()
                    .copied()
                    .filter(|&(id, _)| MEDICAL.want.contains(&id) || MEDICAL.open.contains(&id))
                    .collect();
                // Current medical tree: 302:2, 311:3, 312:3, 342:1 in the client's packed ranks (bits 3, 6, 9, 21), the drug
                // x 1.24.
                assert_eq!(medical, [(302, 2), (342, 1), (312, 3), (311, 3)], "{tier:?} {pouch}");
                assert_eq!(
                    medical_on.modifiers[packed] - medical_off.modifiers[packed],
                    (2 * 8 + 3 * 64 + 3 * 512 + (1 << 21)) as f32
                );
                assert!((with.modifiers[index("drug_amount")] - 0.24).abs() < 1e-6);
                let technical = the_game_reads_every_rank(with);
                if pouch {
                    assert_eq!(with.skills, doubled, "{tier:?}");
                    // Strong Bones at 5 (bits 17..19) and Additional Medicine (bit 15) beside the block's ranks; Second Wind
                    // at 3 in modifier 45 (bits 10..11); no Full Recovery; Blast Drill at 2 (half a friendly blast); Deep
                    // Pockets' pocket and no second weapon.
                    assert_eq!(with.modifiers[packed], (2 * 8 + 3 * 64 + 3 * 512 + (1 << 15) + (5 << 17) + (1 << 21)) as f32);
                    assert_eq!(with.modifiers[index("can_defuse_traps")], (3 << 10) as f32);
                    assert_eq!(with.modifiers[index("engineer_use_time")], 0.0);
                    assert_eq!(with.modifiers[index("pocket_slots")], 1.0);
                    assert_eq!(with.modifiers[index("disable_second_weapon")], 1.0);
                    assert_eq!(technical.friendly_blast(), 0.5);
                    // Dexterous Hands at 3: the crate's 3 s in 2308 ms, a battery's take 1.3 times as fast.
                    assert_eq!(technical.crate_elapsed(3_000), 2_308);
                    assert_eq!(technical.battery_take_speed(), 1.3);
                    // Grenadier at 2: throws at 1.2 times the speed.
                    assert!((with.modifiers[index("grenade_throw_power")] - 0.2).abs() < 1e-6);
                    assert!((with.modifiers[index("fall_damage")] + 0.3).abs() < 1e-6);
                    assert_eq!(with.modifiers[index("move_speed_weapon_penalty")], 1.0);
                    // 208 only in gear 11-15 (the lower tiers' fallback, 2026-12-16); Resistance at 5 in every tier.
                    let top = tier.up_to_gear_level == 15;
                    let speed = with.modifiers[index("movement_speed")];
                    assert!((speed - if top { 0.05 } else { 0.0 }).abs() < 1e-6, "208: {speed}");
                    assert_eq!(with.modifiers[index("artefact_power")], 5.0, "Resistance");
                    let forest = with.modifiers[index("incoming_weapon_damage_in_anomaly")];
                    assert!((forest - if top { -0.2 } else { 0.0 }).abs() < 1e-6, "Forest Protection: {forest}");
                } else {
                    assert_eq!((with.skills.as_slice(), with.level), (medical_on.skills.as_slice(), medical_on.level), "{tier:?}");
                }
                eprintln!(
                    "A372 build gear<={} pouch={pouch}: level {} unspent {} skills {:?} short {:?}",
                    tier.up_to_gear_level, with.level, with.unspent, with.skills, with.short
                );
            }
        }
        let levels: Vec<u8> = BOT_SKILL_TIERS.iter().map(|tier| builds.of(tier, true).level).collect();
        assert_eq!(levels, [78, 78, 92]);
    }
}
