use std::cell::Cell;
use super::super::side::{Side, two_teams};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// A think's look at an enemy it had in sight found smoke hiding him (`sense`).
    SightLost,
    /// A think's look at an enemy not in sight found him behind smoke, not the world (`sense`).
    NotSeen,
    /// The aim's look at its target found smoke hiding him (`aimpoint`).
    AimLost,
    /// A tick of fire sprayed at the last part seen of a target gone into smoke.
    Spray,
    /// A glance at a cloud's edge (`smoke.react_watch`), taken.
    EdgeWatch,
    /// An edge watch due but not taken: something else held the look (`Reflex::watch_smoke`).
    WatchBusy,
    /// A cloud learnt by a bot ([`super::CloudSource`]): seen, heard pop, told.
    LearntSeen,
    LearntHeard,
    LearntTold,
    /// [smoke.anti_sniper] A think outranged by a sniper it saw within 15 s, with a smoke in the kit and the hands
    /// free: a plan made, or none (no point of the line both in the throw's reach and covering it).
    Outranged,
    OutrangedNoPlan,
    /// [smoke.anti_sniper] A think outranged by a sniper it saw within 15 s, whatever its kit or hands.
    OutrangedAny,
    /// [smoke.spot_rules] A smoke plan refused: smoke is there already (a cloud live or forming, or the team's in the
    /// air), or a mate's live claim is within `claim_m` of it or on the same shooter.
    CloudThere,
    ClaimRefused,
    /// [smoke.spot_rules] A bot's route ahead (`lane_ahead_m`) enters ground a held lane covers but a cloud hides from
    /// its shooter now: it crosses under the cloud (counted once a crossing, 10 s apart a bot).
    UnderCloud,
    /// A think with a smoke plan to make (an outranging sniper not in sight of the bot, or a held lane the bot is not in) that
    /// the bot's held sprint (`sprinting` in `think::smoke_uses`) shut off: a short gap is sprinted, not smoked.
    SprintSkip,
    /// [A291 `smoke.shooter_spot`] A plan made on the shooter's own spot because no landing covered his line.
    ShooterSpotPlan,
}

impl Event {
    pub(crate) fn learnt(source: super::CloudSource) -> Self {
        match source {
            super::CloudSource::Seen => Self::LearntSeen,
            super::CloudSource::Heard => Self::LearntHeard,
            super::CloudSource::Told => Self::LearntTold,
        }
    }
}

pub(crate) const EVENTS: usize = 17;

/// What became of the bots' smoke throws: begun, thrown (the key let go), given up (the view never came round),
/// died (the life ended with it under way). Every throw begun ends in one of the last three.
pub(crate) const THROW_STEPS: usize = 4;
const ROLES: usize = survarium::v026g::loadouts::BotRole::ALL.len();
/// By team, role and use ([`super::SmokeUse::ALL`]), each step.
pub(crate) type Throws = [[[[u64; THROW_STEPS]; super::SmokeUse::ALL.len()]; ROLES]; 2];

thread_local! {
    static THROWS: Cell<Throws> = const { Cell::new([[[[0; THROW_STEPS]; super::SmokeUse::ALL.len()]; ROLES]; 2]) };
    /// The role of the bot whose reflex ticks now, for the throw steps the reflex counts.
    static ROLE: Cell<usize> = const { Cell::new(0) };
}

/// The bot ticking now is of role `role` (its index in `BotRole::ALL`).
pub(crate) fn set_role(role: usize) {
    ROLE.with(|r| r.set(role.min(ROLES - 1)));
}

fn step(side: Side, for_use: super::SmokeUse, step: usize) {
    let role = ROLE.with(Cell::get);
    THROWS.with(|t| {
        let mut throws = t.get();
        throws[two_teams::index(side)][role][for_use.index()][step] += 1;
        t.set(throws);
    });
}

/// A smoke throw begun.
pub(crate) fn begun(side: Side, for_use: super::SmokeUse) {
    step(side, for_use, 0);
}

/// A smoke throw let go (`true`) or given up (`false`).
pub(crate) fn thrown(side: Side, for_use: super::SmokeUse, done: bool) {
    step(side, for_use, if done { 1 } else { 2 });
}

/// A smoke throw under way when its thrower's life ended.
pub(crate) fn died(side: Side, for_use: super::SmokeUse) {
    step(side, for_use, 3);
}

/// [A208 `smoke.wait_for_cloud`] What became of the holds for a cloud, and (switch on or off) of each thrown smoke's
/// crossing, by team and whose cloud (`WaitsFor::index`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wait {
    /// A hold begun; it ends in one of the next six.
    Begun,
    /// The cloud hid the line.
    Hidden,
    /// A target took the bot.
    Fight,
    /// Hit since the hold began.
    Hit,
    /// An enemy its own senses put within `close_m`.
    Close,
    /// The cap ran out.
    Cap,
    /// The life ended in the hold.
    Died,
    /// The time held, ms (summed).
    HeldMs,
    /// A thrown smoke's bot came to its crossing (within 2.5 m) with the line hidden from the client's eyes, or
    /// open, or not within 15 s of the launch (its route went elsewhere, or it died).
    CrossedHidden,
    CrossedOpen,
    CrossedNever,
}

impl Wait {
    pub(crate) fn ended(end: super::HoldEnd) -> Self {
        match end {
            super::HoldEnd::Hidden => Self::Hidden,
            super::HoldEnd::Fight => Self::Fight,
            super::HoldEnd::Hit | super::HoldEnd::Toxic => Self::Hit,
            super::HoldEnd::Close => Self::Close,
            super::HoldEnd::Cap => Self::Cap,
        }
    }
}

const WAITS: usize = 11;
pub(crate) type Waits = [[[u64; WAITS]; super::WaitsFor::COUNT]; 2];

thread_local! {
    static WAIT_COUNTS: Cell<Waits> = const { Cell::new([[[0; WAITS]; super::WaitsFor::COUNT]; 2]) };
}

pub(crate) fn wait(side: Side, waits_for: super::WaitsFor, what: Wait, n: u64) {
    WAIT_COUNTS.with(|c| {
        let mut counts = c.get();
        counts[two_teams::index(side)][waits_for.index()][what as usize] += n;
        c.set(counts);
    });
}

pub(crate) fn waits() -> Waits {
    WAIT_COUNTS.with(Cell::get)
}

/// [A291 `smoke.aim_point`] Where the smoke plans begun landed and what became of their throwers, by team and use
/// (switch on or off): [plans, on the shooter, shooter-to-cloud dm summed, crossing-to-cloud dm summed, stretch points
/// hidden, stretch points, thrower alive at 15 s, died to the plan's shooter within 15 s, died to another, then over the
/// follow (alive) ticks followed, ticks the thrower was hidden by smoke from the shooter's eye, mate-ticks whose line to
/// the shooter's chest smoke hid (own fire blocked), mate-ticks (mates alive within `SEE_MATES_M` of him)].
pub(crate) const LANDING_SLOTS: usize = 13;
/// Mates this near the plan's shooter count for the own-fire measure, metres (the bots' `smoke.see_m`).
pub(crate) const SEE_MATES_M: f32 = 80.0;
/// A plan's thrower is followed this long, ms.
const LANDING_FOLLOW_MS: u32 = 15_000;
pub(crate) type Landings = [[[u64; LANDING_SLOTS]; super::SmokeUse::ALL.len()]; 2];
/// A plan whose thrower is followed: (place, side, use, shooter, begun, the shooter's height to the crossing).
type Followed = (usize, Side, super::SmokeUse, Option<usize>, u32, super::Height);

thread_local! {
    static LANDINGS: Cell<Landings> = const { Cell::new([[[0; LANDING_SLOTS]; super::SmokeUse::ALL.len()]; 2]) };
    static LANDING_OPEN: std::cell::RefCell<Vec<Followed>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn landing_add(side: Side, for_use: super::SmokeUse, slot: usize, n: u64) {
    LANDINGS.with(|c| {
        let mut counts = c.get();
        counts[two_teams::index(side)][for_use.index()][slot] += n;
        c.set(counts);
    });
}

/// A smoke plan begun by the bot at `place` against `shooter` (at `height` to the crossing) at `now`, landing so.
pub(crate) fn landed(place: usize, side: Side, for_use: super::SmokeUse, shooter: Option<usize>, now: u32, landing: super::Landing, height: super::Height) {
    height_plan(side, height, landing);
    let dm = |m: f32| (m * 10.0).round().max(0.0) as u64;
    landing_add(side, for_use, 0, 1);
    landing_add(side, for_use, 1, u64::from(landing.on_shooter));
    landing_add(side, for_use, 2, dm(landing.shooter_m));
    landing_add(side, for_use, 3, dm(landing.crossing_m));
    landing_add(side, for_use, 4, landing.hidden as u64);
    landing_add(side, for_use, 5, landing.stretch as u64);
    LANDING_OPEN.with(|o| {
        let mut open = o.borrow_mut();
        open.retain(|&(p, ..)| p != place);
        open.push((place, side, for_use, shooter, now, height));
    });
}

/// The followed thrower at `place`: its fate at `tick` when it died (killed by `killer`) or its time ran out alive.
pub(crate) fn landing_fate(place: usize, tick: u32, died: bool, killer: Option<usize>) {
    LANDING_OPEN.with(|o| {
        let mut open = o.borrow_mut();
        let Some(i) = open.iter().position(|&(p, ..)| p == place) else {
            return;
        };
        let (_, side, for_use, shooter, begun, height) = open[i];
        let ran_out = tick.saturating_sub(begun) >= LANDING_FOLLOW_MS;
        if !died && !ran_out {
            return;
        }
        open.swap_remove(i);
        let slot = match (died && !ran_out, killer) {
            (false, _) => 6,
            (true, Some(k)) if Some(k) == shooter => 7,
            (true, _) => 8,
        };
        landing_add(side, for_use, slot, 1);
        height_add(side, height, slot - 1, 1);
    });
}

/// A tick of the followed thrower at `place` alive: hidden by smoke from its shooter's eye or not, and of `mates` of its
/// team near him, `blocked` with smoke on their line to him.
pub(crate) fn landing_tick(place: usize, hidden: bool, blocked: usize, mates: usize) {
    let Some((side, for_use, _, height)) = landing_followed(place) else {
        return;
    };
    landing_add(side, for_use, 9, 1);
    landing_add(side, for_use, 10, u64::from(hidden));
    landing_add(side, for_use, 11, blocked as u64);
    landing_add(side, for_use, 12, mates as u64);
    height_add(side, height, 8, 1);
    height_add(side, height, 9, u64::from(hidden));
}

/// The followed plan of the thrower at `place`, if any: (side, use, shooter, height).
pub(crate) fn landing_followed(place: usize) -> Option<(Side, super::SmokeUse, Option<usize>, super::Height)> {
    LANDING_OPEN.with(|o| o.borrow().iter().find(|&&(p, ..)| p == place).map(|&(_, side, u, shooter, _, h)| (side, u, shooter, h)))
}

pub(crate) fn landings() -> Landings {
    LANDINGS.with(Cell::get)
}

/// [A291] By team and the shooter's height to the crossing ([`super::Height::ALL`]): [plans, on the shooter, stretch
/// points hidden, stretch points, held lanes with no landing that covers the line (no smoke), thrower alive at 15 s,
/// died to the plan's shooter within 15 s, died to another, ticks followed, ticks hidden from the shooter], CrossLane,
/// AntiSniper and the objective smoke together, switch on or off.
pub(crate) const HEIGHT_SLOTS: usize = 10;
pub(crate) type Heights = [[[u64; HEIGHT_SLOTS]; super::Height::ALL.len()]; 2];

thread_local! {
    static HEIGHTS: Cell<Heights> = const { Cell::new([[[0; HEIGHT_SLOTS]; super::Height::ALL.len()]; 2]) };
}

fn height_add(side: Side, height: super::Height, slot: usize, n: u64) {
    HEIGHTS.with(|c| {
        let mut counts = c.get();
        counts[two_teams::index(side)][height.index()][slot] += n;
        c.set(counts);
    });
}

/// A plan begun against a shooter at `height` to its crossing, landing so.
fn height_plan(side: Side, height: super::Height, landing: super::Landing) {
    height_add(side, height, 0, 1);
    height_add(side, height, 1, u64::from(landing.on_shooter));
    height_add(side, height, 2, landing.hidden as u64);
    height_add(side, height, 3, landing.stretch as u64);
}

/// A held lane to smoke whose line no landing covered.
pub(crate) fn height_no_plan(side: Side, height: super::Height) {
    height_add(side, height, 4, 1);
}

pub(crate) fn heights() -> Heights {
    HEIGHTS.with(Cell::get)
}

/// [A291] What the plan's shooter did, by team and where the cloud went (between, on him): [plans followed, he moved
/// more than [`SHOOTER_MOVED_M`] from where he stood 5 s after the plan within the next 5 s, his kills within 15 s of the
/// plan], switch on or off.
pub(crate) const SHOOTER_SLOTS: usize = 3;
const SHOOTER_MOVED_M: f32 = 3.0;
pub(crate) type Shooters = [[[u64; SHOOTER_SLOTS]; 2]; 2];
/// (shooter, side, on him, begun, where he stood at begun + 5 s, moved).
type Watched = (usize, Side, bool, u32, Option<super::Vec3>, bool);

thread_local! {
    static SHOOTERS: Cell<Shooters> = const { Cell::new([[[0; SHOOTER_SLOTS]; 2]; 2]) };
    static SHOOTER_OPEN: std::cell::RefCell<Vec<Watched>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A plan begun at `now` against `shooter`, its cloud on him or not.
pub(crate) fn shooter_watch(side: Side, shooter: usize, on_him: bool, now: u32) {
    SHOOTER_OPEN.with(|o| o.borrow_mut().push((shooter, side, on_him, now, None, false)));
}

/// The body at `place` alive at `tick` with its feet at `feet`: a watched shooter's stand and move.
pub(crate) fn shooter_tick(place: usize, tick: u32, feet: super::Vec3) {
    SHOOTER_OPEN.with(|o| {
        for w in o.borrow_mut().iter_mut().filter(|w| w.0 == place) {
            match w.4 {
                None if tick >= w.3.saturating_add(5_000) => w.4 = Some(feet),
                Some(at) if tick <= w.3.saturating_add(10_000) && at.distance_xz(feet) > SHOOTER_MOVED_M => w.5 = true,
                _ => {}
            }
        }
    });
}

/// At `tick`, the watches 15 s old end: counted with the shooter's kills (`kills`: time, killer, victim) since the plan.
pub(crate) fn shooter_close(tick: u32, kills: &[(u32, usize, usize)]) {
    SHOOTER_OPEN.with(|o| {
        o.borrow_mut().retain(|&(shooter, side, on_him, begun, _, moved)| {
            if tick < begun.saturating_add(15_000) {
                return true;
            }
            let his = kills.iter().filter(|&&(t, k, _)| k == shooter && t > begun && t <= begun + 15_000).count() as u64;
            SHOOTERS.with(|c| {
                let mut counts = c.get();
                let row = &mut counts[two_teams::index(side)][usize::from(on_him)];
                row[0] += 1;
                row[1] += u64::from(moved);
                row[2] += his;
                c.set(counts);
            });
            false
        });
    });
}

pub(crate) fn shooters() -> Shooters {
    SHOOTERS.with(Cell::get)
}

/// [A291] The lanes with no covering landing by team, the shooter's height and the reason ([`super::NoPlan::ALL`]).
pub(crate) type NoPlans = [[[u64; super::NoPlan::ALL.len()]; super::Height::ALL.len()]; 2];

thread_local! {
    static NO_PLANS: Cell<NoPlans> = const { Cell::new([[[0; super::NoPlan::ALL.len()]; super::Height::ALL.len()]; 2]) };
}

pub(crate) fn no_plan_reason(side: Side, height: super::Height, why: super::NoPlan) {
    NO_PLANS.with(|c| {
        let mut counts = c.get();
        counts[two_teams::index(side)][height.index()][why.index()] += 1;
        c.set(counts);
    });
}

pub(crate) fn no_plans() -> NoPlans {
    NO_PLANS.with(Cell::get)
}

pub(crate) fn throws() -> Throws {
    THROWS.with(Cell::get)
}

thread_local! {
    static COUNTS: Cell<[[u64; EVENTS]; 2]> = const { Cell::new([[0; EVENTS]; 2]) };
}

pub(crate) fn add(side: Side, event: Event) {
    COUNTS.with(|c| {
        let mut counts = c.get();
        counts[two_teams::index(side)][event as usize] += 1;
        c.set(counts);
    });
}

/// By team, by [`Event`] in order.
pub(crate) fn counts() -> [[u64; EVENTS]; 2] {
    COUNTS.with(Cell::get)
}

thread_local! {
    static SPRAYED: std::cell::RefCell<Vec<(usize, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The bot at `place` fired a spray at `now`: the fairness count leaves that shot out.
pub(crate) fn sprayed(place: usize, now: u32) {
    SPRAYED.with(|s| {
        let mut s = s.borrow_mut();
        s.retain(|&(p, _)| p != place);
        s.push((place, now));
    });
}

thread_local! {
    static THREW: std::cell::RefCell<std::collections::BTreeMap<usize, u32>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

thread_local! {
    /// By place: a sniper crossing under way (the sniper, when it began, whether a smoke was begun for it).
    static SNIPER_CROSSINGS: std::cell::RefCell<std::collections::BTreeMap<usize, (usize, u32, bool)>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// The bot at `place` is about to cross ground the sniper `who` sees (`smoke_uses`, either arm): kept until it is
/// resolved (the smoke topic: died to him, died otherwise or crossed within its time). One at a time a bot.
pub(crate) fn sniper_crossing(place: usize, who: usize, now: u32) {
    SNIPER_CROSSINGS.with(|s| {
        s.borrow_mut().entry(place).or_insert((who, now, false));
    });
}

/// A smoke was begun for the bot at `place`'s sniper crossing.
pub(crate) fn sniper_smoked(place: usize) {
    SNIPER_CROSSINGS.with(|s| {
        if let Some(c) = s.borrow_mut().get_mut(&place) {
            c.2 = true;
        }
    });
}

/// The sniper crossing under way of the bot at `place`, taken if `done` says it is resolved.
pub(crate) fn take_sniper_crossing(place: usize, done: impl FnOnce((usize, u32, bool)) -> bool) -> Option<(usize, u32, bool)> {
    SNIPER_CROSSINGS.with(|s| {
        let mut s = s.borrow_mut();
        let c = *s.get(&place)?;
        done(c).then(|| s.remove(&place)).flatten()
    })
}

/// An anti-sniper smoke as planned: the thrower, its team, the sniper, his eye as sensed, the crossing, when begun, and
/// when the thrower's route first no longer ran by the crossing (a new route: the plan changed after the throw), and what
/// ended the route it had (`RouteEnd`'s name), if anything did.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SniperPlan {
    pub(crate) place: usize,
    pub(crate) side: Side,
    pub(crate) who: usize,
    pub(crate) eye: super::Vec3,
    pub(crate) crossing: super::Vec3,
    pub(crate) time: u32,
    pub(crate) route_left: Option<(u32, &'static str)>,
}

/// How long after its begin a plan's route is watched, ms (the throw classes' reach time).
const SNIPER_ROUTE_WATCH_MS: u32 = 15_000;

/// The bot at `place` at `now`: each of its plans begun within [`SNIPER_ROUTE_WATCH_MS`] whose crossing `on_route` no
/// longer holds for is marked as left, with `why` (what last ended a route of the bot's).
pub(crate) fn sniper_routes(place: usize, now: u32, why: &'static str, on_route: impl Fn(super::Vec3) -> bool) {
    SNIPER_PLANS.with(|s| {
        for p in s.borrow_mut().iter_mut() {
            if p.place == place && p.route_left.is_none() && now.saturating_sub(p.time) <= SNIPER_ROUTE_WATCH_MS && !on_route(p.crossing) {
                p.route_left = Some((now, why));
            }
        }
    });
}

thread_local! {
    static SNIPER_CANDIDATE: std::cell::RefCell<std::collections::BTreeMap<usize, (usize, super::Vec3, super::Vec3)>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    static SNIPER_PLANS: std::cell::RefCell<Vec<SniperPlan>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The bot at `place` planned a smoke against `who` (his eye `eye`) for its crossing at `crossing`.
pub(crate) fn sniper_candidate(place: usize, who: usize, eye: super::Vec3, crossing: super::Vec3) {
    SNIPER_CANDIDATE.with(|s| s.borrow_mut().insert(place, (who, eye, crossing)));
}

/// The bot at `place` began its anti-sniper smoke at `now`: its candidate is a plan.
pub(crate) fn sniper_begun(place: usize, side: Side, now: u32) {
    if let Some((who, eye, crossing)) = SNIPER_CANDIDATE.with(|s| s.borrow().get(&place).copied()) {
        SNIPER_PLANS.with(|s| s.borrow_mut().push(SniperPlan { place, side, who, eye, crossing, time: now, route_left: None }));
    }
}

/// The anti-sniper plans begun so far this match.
pub(crate) fn sniper_plans() -> Vec<SniperPlan> {
    SNIPER_PLANS.with(|s| s.borrow().clone())
}

/// A match begins on this thread: the per-place records of the last one go (places are reused).
pub(crate) fn begin_match() {
    SNIPER_CANDIDATE.with(|s| s.borrow_mut().clear());
    SNIPER_PLANS.with(|s| s.borrow_mut().clear());
    SNIPER_CROSSINGS.with(|s| s.borrow_mut().clear());
    UNDER_CLOUD.with(|s| s.borrow_mut().clear());
    THREW.with(|s| s.borrow_mut().clear());
    SEEN_LOOKS.with(|s| s.borrow_mut().clear());
    SPRAYED.with(|s| s.borrow_mut().clear());
    LANDING_OPEN.with(|s| s.borrow_mut().clear());
    SHOOTER_OPEN.with(|s| s.borrow_mut().clear());
}

/// The bot at `place` let go of a smoke at `now`.
pub(crate) fn threw(place: usize, now: u32) {
    THREW.with(|s| s.borrow_mut().insert(place, now));
}

/// When the bot at `place` last let go of a smoke.
pub(crate) fn last_threw(place: usize) -> Option<u32> {
    THREW.with(|s| s.borrow().get(&place).copied())
}

thread_local! {
    static UNDER_CLOUD: std::cell::RefCell<std::collections::BTreeMap<usize, u32>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// The bot at `place` crosses under an existing cloud (`commander::under_cloud`): counted once 10 s apart.
pub(crate) fn under_cloud(place: usize, side: Side, now: u32) {
    let fresh = UNDER_CLOUD.with(|s| {
        let mut s = s.borrow_mut();
        let fresh = s.get(&place).is_none_or(|&t| now.saturating_sub(t) >= 10_000);
        if fresh {
            s.insert(place, now);
        }
        fresh
    });
    if fresh {
        add(side, Event::UnderCloud);
    }
}

/// When the bot at `place` last fired a spray.
pub(crate) fn last_spray(place: usize) -> Option<u32> {
    SPRAYED.with(|s| s.borrow().iter().find(|&&(p, _)| p == place).map(|&(_, t)| t))
}

/// A look that found an enemy (`aimpoint::look_parts` showed him) as the bot made it: the view's clock, the
/// bot's eye as its view had it, his feet and crouch as its view had them. The fairness count replays it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SeenLook {
    pub(crate) time: u32,
    pub(crate) eye: super::Vec3,
    pub(crate) feet: super::Vec3,
    pub(crate) crouched: bool,
    /// His yaw as the view had it (the parts turn with it, `aimpoint::BodyAt`).
    pub(crate) yaw: f32,
}

thread_local! {
    static SEEN_LOOKS: std::cell::RefCell<std::collections::BTreeMap<(usize, usize), SeenLook>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// The bot at `place` saw `who` with `look` (the think's look or the aim's).
pub(crate) fn looked_seen(place: usize, who: usize, look: SeenLook) {
    SEEN_LOOKS.with(|s| s.borrow_mut().insert((place, who), look));
}

/// The last look of the bot at `place` that found `who`.
pub(crate) fn seen_look(place: usize, who: usize) -> Option<SeenLook> {
    SEEN_LOOKS.with(|s| s.borrow().get(&(place, who)).copied())
}

/// The look of `me` that found `enemy` at `clock`.
pub(crate) fn record_seen(me: &crate::v026g::bots::view::PlaceView, enemy: &crate::v026g::bots::view::PlaceView, clock: u32) {
    looked_seen(
        me.place,
        enemy.place,
        SeenLook { time: clock, eye: me.eye(), feet: enemy.feet, crouched: enemy.crouched(), yaw: enemy.yaw },
    );
}
