//! The ways out of a danger: a zone's ([`zone_way_out`]), a grenade's blast ([`BlastAround`]), and what an escape strips of the reflex's
//! keys and looks ([`Strip`], [`resolve_escape_and_traps`]).

use super::super::{
    Bot, EscapeWhy, Pace, PlaceView, Stuck, Tactics, Vec3, crossing, grenade_threat, key, reflex, stuck, traps,
};
use super::super::tactics::StepOutPick;

/// What the reflex's wish loses while the legs escape ([`Pace::Escape`]): the sights (the client takes no sprint aimed), the crouch and
/// the side steps always; the key of a grenade, a reload or a weapon switch is its own and stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Strip {
    /// The trigger too, the shot the reflex counted this tick given back, and the view is the way, not the target.
    Everything,
    /// The trigger and the view stay: a fight in the cloud keeps shooting while the legs run.
    KeepFiring,
}

/// The strip of an escape by its reason: out of a blast the legs are all there is; off a zone's floor a fight goes on.
pub(super) fn escape_legs(why: EscapeWhy) -> Strip {
    match why {
        EscapeWhy::Grenade => Strip::Everything,
        EscapeWhy::Zone => Strip::KeepFiring,
    }
}

impl Strip {
    /// The reflex's wish for the tick with what slows the legs left out.
    pub(super) fn of(self, over: reflex::Override) -> reflex::Override {
        reflex::Override {
            keys: over.keys & !(key::AIM | key::CROUCH),
            strafe: 0,
            strafe_away: false,
            fire: over.fire && self == Self::KeepFiring,
            ..over
        }
    }
}

/// A bot stepping out of a grenade's blast has arrived this near its floor, metres.
pub(super) const AVOID_ARRIVE_M: f32 = 0.8;

/// What `grenade_threat::step` asks of the map: a line, and the floor out of a blast
/// ([`Tactics::step_out`], over the floors the body may walk, the landings it gave up and own/blocked traps shut).
pub(super) struct BlastAround<'a> {
    pub(super) tactics: &'a Tactics,
    /// The team's eyes through the match's smoke: a grenade lying in a cloud is not seen (`smoke.rs`).
    pub(super) veil: super::super::smoke::Veil<'a>,
    pub(super) stuck: &'a Stuck,
    pub(super) traps: &'a traps::BotState,
    pub(super) side: Option<i32>,
    pub(super) time: u32,
    pub(super) objective: bool,
}

impl grenade_threat::Surroundings for BlastAround<'_> {
    fn sees(&self, from: Vec3, to: Vec3) -> bool {
        !self.veil.hides(from, to) && super::super::rays::visible(&self.tactics.world.sight, from, to)
    }

    fn way_out(
        &self,
        me: &PlaceView,
        blast: &grenade_threat::Blast,
        reach_m: f32,
        far_m: f32,
        routed: bool,
    ) -> Option<(Vec3, StepOutPick)> {
        let from = self.tactics.world.grid.locate(me.feet, 1.5)?;
        let hard = traps::filter_state(self.traps, self.stuck.shut_landings(self.time).collect(), Some(from)).with_trap_ends(me.feet, None);
        if routed {
            self.tactics.step_out_routes(
                from,
                blast.rest,
                blast.radius,
                reach_m,
                far_m,
                self.time,
                self.side,
                self.objective,
                &hard,
            )
        } else {
            self.tactics
                .step_out(from, blast.rest, blast.radius, reach_m, self.time, self.side, self.objective, &hard)
                .map(|to| (to, StepOutPick::Nearest))
        }
    }
}

/// One tick of a living bot (`me` with its base pitch): the reflex's look
/// and trigger, the play's legs and stance, the presses.
/// Where a bot at `feet` with no goal of its own walks out of the zone it
/// is in, if a zone there is on or about to be (`Hazards::allowed`): the
/// end of its nearest way out (`Tactics::escape`), kept
/// [`stuck::ZONE_OUT_KEPT_MS`] so the route to it is not searched every
/// tick.
pub(super) fn zone_way_out(
    bot: &mut Bot,
    tactics: &Tactics,
    feet: Vec3,
    time: u32,
    objective: bool,
    body: &crossing::CrossBody,
) -> Option<Vec3> {
    let from = tactics.world.grid.locate(feet, 1.5)?;
    // A dry island is walked off as a zone's floor is ([`Tactics::on_island`]).
    if tactics.hazards.allowed(from, time) && !tactics.on_island(from) {
        bot.stuck.zone_out = None;
        return None;
    }
    if let Some((to, until)) = bot.stuck.zone_out
        && time < until
    {
        return Some(to);
    }
    let landings = bot.stuck.shut_landings(time).collect();
    // [shut links] From the feet: a trap link the route check takes from there stays open.
    let hard = traps::filter(bot, landings, Some(from)).with_trap_ends(feet, None);
    // [A390] By any way when its pool falls (`crossing::escape_borne`): the landings it gave up open again.
    let (out, line) = crossing::escape_borne(tactics, from, None, time, bot.side, objective, &hard, body, &bot.stuck.spent_landings());
    if let Some((line, note)) = line {
        bot.logs.nav_log.push_as(super::super::nav_log::Kind::Route, time, line, note);
    }
    let out = out?;
    let to = out.point_at(out.length());
    bot.stuck.zone_out = Some((to, time + stuck::ZONE_OUT_KEPT_MS));
    Some(to)
}

/// Output of [`resolve_escape_and_traps`]: resolved aim plus reflex/motor side effects to apply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EscapeResolved {
    pub(super) aim: Option<(f32, f32)>,
    pub(super) clear_track: bool,
    pub(super) hold_fire: bool,
    pub(super) clear_aim: bool,
}

/// Applies [`Pace::Escape`] stripping or non-escaping `trap` / `trap_react` looks, presses and crouch.
#[allow(clippy::too_many_arguments, reason = "one caller; the tick's wishes it settles, which go nowhere else together")]
pub(super) fn resolve_escape_and_traps(
    pace: Pace,
    over: &mut reflex::Override,
    press: &mut u32,
    crouch: &mut bool,
    aim: Option<(f32, f32)>,
    view_held: bool,
    trap_key: u32,
    trap_crouch: Option<bool>,
    trap_look: Option<(f32, f32)>,
    react_keys: u32,
    react_look: Option<(f32, f32)>,
) -> EscapeResolved {
    match pace {
        Pace::Escape(why) => {
            let strip = escape_legs(why);
            let hold_fire = over.fire && strip == Strip::Everything;
            let had_aim = over.keys & key::AIM != 0;
            *over = strip.of(*over);
            let clear_aim = had_aim && over.keys & key::AIM == 0;
            if strip == Strip::Everything {
                *press &= !(key::AIM | key::FIRE | key::USE);
                let (aim, clear_track) = if view_held { (aim, false) } else { (None, true) };
                EscapeResolved { aim, clear_track, hold_fire, clear_aim }
            } else {
                EscapeResolved { aim, clear_track: false, hold_fire, clear_aim }
            }
        }
        _ => {
            let aim = trap_look.or(aim);
            *press |= trap_key;
            let aim = react_look.or(aim);
            *press |= react_keys;
            if let Some(trap_crouch) = trap_crouch {
                *crouch = trap_crouch;
            }
            EscapeResolved { aim, clear_track: false, hold_fire: false, clear_aim: false }
        }
    }
}
