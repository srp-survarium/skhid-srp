//! Patch 610: what a player sees and does while his squad has fallen (docs/notes/client_patch.md). One who lies is
//! shown from outside and can give up by holding the key that kills his own player; the hud and the player icons are
//! told who lies, for how long yet, whom he could help and how far a help has come. All of it is read from the rule's
//! state in this game's world (patches 600 and 609); of it only the key goes into the match, as a bit of his input.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::{DOWN_MS, HELP_MS, Help, MEDKITS, PLACES, Place, REACH_M, Stance, State, in_reach};

use crate::mission_rule::with_rule;
use crate::mission_squad::looked_at;
use crate::this_match::Told;
use crate::vostok::clock::RealTime;
use crate::vostok::freeze::{OutsideCamera, REACH_OF_CLEAR_M};
use crate::vostok::world::Player;
use crate::vostok::{Action, ActionMask, Context, Flow, GameCell, GameWorldUi, InputHandler, Movie, NoExit, Thread};

/// How long the key is held before he gives up.
const GIVE_UP_MS: u32 = 1000;

static CAMERA: OutsideCamera = OutsideCamera::unused();
// Whether a mate is clear of the map is asked within this distance alone; farther a help would stop without a word.
const _: () = assert!(REACH_M <= REACH_OF_CLEAR_M);
/// Since when he who lies holds the key.
static GIVES_UP: GameCell<Option<RealTime>> = GameCell::new(None);

fn rule(thread: &Thread) -> Option<State> {
    with_rule(thread, |rule, _| *rule)
}

fn lies(rule: &State, place: Place) -> bool {
    matches!(rule.stance(place), Stance::Down { .. })
}

/// The options of a match are read.
pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    new_match(ctx.thread())
}

/// A recording's options are read.
pub fn on_replay_options(ctx: &mut Context<'_>) -> Flow<NoExit> {
    new_match(ctx.thread())
}

/// Nothing of the match before goes on.
fn new_match(thread: &Thread) -> Flow<NoExit> {
    CAMERA.new_match(thread);
    GIVES_UP.set(thread, None);
    Flow::Continue
}

/// Every frame after the simulation's move: one who lies or gets up is seen from outside, as before a match's start.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let held = rule(ctx.thread()).map(|rule| {
        move |place: srp_validate::Place| {
            let stance = Place::new(place.get()).map(|place| rule.stance(place));
            matches!(stance, Some(Stance::Down { .. } | Stance::Rising { .. }))
        }
    });
    CAMERA.on_frame(ctx, held);
    Flow::Continue
}

/// Every frame once its keys are there. The camera from outside builds no input of them (0x2411EE), but the game sends
/// what stands in the input's keys, whatever the camera (0x1F78DC), and empties them before the next frame (0x2410D1).
pub fn on_keys(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(rule) = rule(thread) else { return Flow::Continue };
    let Some(mut handler) = InputHandler::at_frame_keys_done(ctx) else { return Flow::Continue };
    let own = handler.game_world().and_then(|world| world.network_client()?.local_place()).and_then(Place::new);
    let may = !rule.fight_over() && own.is_some_and(|own| lies(&rule, own));
    let held = may && handler.action_present(Action::COMMIT_SUICIDE);
    let now = RealTime::now(thread);
    let since = held.then(|| GIVES_UP.get(thread).unwrap_or(now));
    GIVES_UP.set(thread, since);
    if since.is_some_and(|since| now.since(since) >= GIVE_UP_MS) {
        handler.add_actions(ActionMask::SUICIDE);
    }
    Flow::Continue
}

/// A part of a whole, in hundredths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Part(u8);

impl Part {
    fn of(done: u32, whole: u32) -> Part {
        Part((done.min(whole) * 100 / whole) as u8)
    }

    fn value(self) -> f64 {
        f64::from(self.0) / 100.0
    }
}

/// Whose medkit a help would take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Medkit {
    Nobodys = 0,
    TheFallens = 1,
    HisOwn = 2,
}

/// How long one who lies has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Left {
    /// Whole seconds, the one that runs counted.
    Seconds(u32),
    /// The fight is over, and nobody dies any more.
    NoEnd,
}

/// What the movies are told of the squad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    down: Option<Left>,
    help: Option<(Place, Medkit)>,
    helping: Option<(Place, Part)>,
    giving_up: Part,
    mates: [Option<Left>; PLACES as usize],
}

impl Shown {
    const NOTHING: Shown = Shown {
        down: None,
        help: None,
        helping: None,
        giving_up: Part(0),
        mates: [None; PLACES as usize],
    };

    /// As the player at `own` sees it at the match's time `now`. `could_help`: whom he looks at, and whose medkit.
    fn of(rule: &State, own: Place, now: u32, could_help: Option<(Place, Medkit)>, giving_up: Part) -> Shown {
        let left = |place| match rule.stance(place) {
            Stance::Down { .. } if rule.fight_over() => Some(Left::NoEnd),
            Stance::Down { since, .. } => {
                Some(Left::Seconds(DOWN_MS.saturating_sub(now.saturating_sub(since)).div_ceil(1000)))
            }
            Stance::Stands | Stance::Rising { .. } | Stance::Dying => None,
        };
        let help_of = |place| match rule.stance(place) {
            Stance::Down { help: Some(Help { by, since }), .. } => Some((place, by, Part::of(now.saturating_sub(since), HELP_MS))),
            _ => None,
        };
        let places = || (0..PLACES).filter_map(Place::new);
        let helping = places().filter_map(help_of).find_map(|(fallen, by, part)| {
            let other = if fallen == own { by } else { fallen };
            (own == by || own == fallen).then_some((other, part))
        });
        let mut mates = [None; PLACES as usize];
        for place in places().filter(|&place| place != own) {
            mates[usize::from(place.get())] = left(place);
        }
        Shown { down: left(own), help: could_help.filter(|_| helping.is_none()), helping, giving_up, mates }
    }
}

const DOWN: &CStr = c"root.mission_down";
const HELP: &CStr = c"root.mission_help";
const HELPING: &CStr = c"root.mission_helping";
const GIVING_UP: &CStr = c"root.mission_giving_up";
const MATE: &CStr = c"root.mission_mate";
const NAME_UNIT: &CStr = c"root.mission_seconds_unit";
const UNIT: &CStr = c"st_srp_hud_seconds";

fn place_or_none(place: Option<Place>) -> f64 {
    place.map_or(-1.0, |place| f64::from(place.get()))
}

/// What a movie is told of one's time: milliseconds, -1 if he does not lie, `no_end` if it runs no more.
fn time(left: Option<Left>, no_end: f64) -> f64 {
    match left {
        None => -1.0,
        Some(Left::Seconds(seconds)) => f64::from(seconds) * 1000.0,
        Some(Left::NoEnd) => no_end,
    }
}

/// The hud movie is told what has changed since `told`.
fn tell_hud(movie: &Movie<'_>, told: &Shown, shown: &Shown) {
    if shown.down != told.down {
        movie.invoke_numbers(DOWN, &[time(shown.down, -2.0)]);
    }
    if shown.help != told.help {
        let medkit = shown.help.map_or(0.0, |(_, medkit)| f64::from(medkit as u8));
        movie.invoke_numbers(HELP, &[place_or_none(shown.help.map(|(place, _)| place)), medkit]);
    }
    if shown.helping != told.helping {
        let part = shown.helping.map_or(0.0, |(_, part)| part.value());
        movie.invoke_numbers(HELPING, &[place_or_none(shown.helping.map(|(place, _)| place)), part]);
    }
    if shown.giving_up != told.giving_up {
        movie.invoke_numbers(GIVING_UP, &[shown.giving_up.value()]);
    }
    tell_mates(movie, told, shown);
}

/// Both movies are told of the fallen mates.
fn tell_mates(movie: &Movie<'_>, told: &Shown, shown: &Shown) {
    for (place, (before, now)) in told.mates.iter().zip(&shown.mates).enumerate() {
        if before != now {
            movie.invoke_numbers(MATE, &[place as f64, time(*now, 0.0)]);
        }
    }
}

/// What each movie was told last.
#[derive(Clone, Copy)]
struct Movies {
    hud: Told<Shown>,
    icons: Told<Shown>,
}

impl Movies {
    const NONE: Movies = Movies { hud: Told::NONE, icons: Told::NONE };
}

static TOLD: GameCell<Movies> = GameCell::new(Movies::NONE);

/// Every frame of the hud: the two movies are told a change.
pub fn on_hud(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let told = TOLD.get(thread);
    let rule = rule(thread);
    if rule.is_none() && told.hud.of(thread).is_none() && told.icons.of(thread).is_none() {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let shown = rule.and_then(|rule| seen(&rule, &ui, thread)).unwrap_or(Shown::NOTHING);
    let hud = ui.hud_movie().map_or(Told::NONE, |movie| {
        tell_hud(&movie, &told.hud.to(thread, movie.id()).unwrap_or(Shown::NOTHING), &shown);
        Told::now(thread, (movie.id(), shown))
    });
    let icons = ui.icons_movie().map_or(Told::NONE, |movie| {
        let before = told.icons.to(thread, movie.id());
        if before.is_none() {
            movie.invoke_text(NAME_UNIT, ui.translate(UNIT, &mut [0; 0x200]));
        }
        tell_mates(&movie, &before.unwrap_or(Shown::NOTHING), &shown);
        Told::now(thread, (movie.id(), shown))
    });
    // Out of a mission the last word is that there is nothing, and then none.
    TOLD.set(thread, if rule.is_some() { Movies { hud, icons } } else { Movies::NONE });
    Flow::Continue
}

/// What this game's player sees of the squad now.
fn seen(rule: &State, ui: &GameWorldUi<'_>, thread: &Thread) -> Option<Shown> {
    let client = ui.game_world(thread)?.network_client()?;
    let own = Place::new(client.local_place()?)?;
    let giving_up = GIVES_UP.get(thread).map_or(0, |since| RealTime::now(thread).since(since));
    let could_help = client.local_player().and_then(|player| could_help(rule, ui, &player, |place| client.player(u32::from(place.get()))));
    Some(Shown::of(rule, own, ui.now()?, could_help, Part::of(giving_up, GIVE_UP_MS)))
}

/// Whom the player could help if he held the use key, by what the rule asks of a helper.
fn could_help<'t>(
    rule: &State,
    ui: &GameWorldUi<'_>,
    player: &Player<'t>,
    of: impl Fn(Place) -> Option<Player<'t>>,
) -> Option<(Place, Medkit)> {
    let own = Place::new(player.place())?;
    let free = player.alive() && !player.hit_dead() && rule.stance(own) == Stance::Stands;
    let fallen = (0..PLACES).filter_map(Place::new).filter(|&place| lies(rule, place));
    let fallen = fallen.filter_map(|place| Some((place, of(place)?.feet())));
    let clear = |from, to| ui.freeze_reachable(from, to);
    let place = free.then(|| looked_at(player, fallen, clear))??;
    let lies = of(place)?;
    if !in_reach(player.feet(), lies.feet()) {
        return None;
    }
    let has = |player: &Player<'_>| player.inventory().is_some_and(|pockets| pockets.has_medicine(&MEDKITS));
    let medkit = if has(&lies) {
        Medkit::TheFallens
    } else if has(player) {
        Medkit::HisOwn
    } else {
        Medkit::Nobodys
    };
    Some((place, medkit))
}

#[cfg(test)]
mod tests {
    use mission_rule::tables::{Character, Point};
    use mission_rule::{Alive, Command, Member, Tables};

    use super::*;

    const OWN: Place = Place::new(1).unwrap();
    const MATE: Place = Place::new(3).unwrap();
    const HIT_AT: u32 = 10_000;

    fn tables() -> Tables {
        Tables::of(Default::default(), &[Point::default()], &[Character::default()], &[]).unwrap()
    }

    /// The rule once the player at `fallen` was hit dead, and the other helps him from the next step on.
    fn helped(fallen: Place, by: Place) -> State {
        let tables = tables();
        let mut rule = State::EMPTY;
        let man = Alive { hit_dead: false, feet: [0.0; 3], uses: None, medkit: true };
        let mut members = [Member::Absent; PLACES as usize];
        members[usize::from(fallen.get())] = Member::Alive(Alive { hit_dead: true, ..man });
        members[usize::from(by.get())] = Member::Alive(Alive { uses: Some(fallen), ..man });
        rule.step_squad(&tables, HIT_AT, &members);
        rule.step_squad(&tables, HIT_AT + 50, &members);
        rule
    }

    fn shown(rule: &State, ms_later: u32) -> Shown {
        Shown::of(rule, OWN, HIT_AT + ms_later, Some((MATE, Medkit::HisOwn)), Part(0))
    }

    #[test]
    fn one_who_lies_has_his_own_seconds_and_who_helps_him() {
        let rule = helped(OWN, MATE);
        assert_eq!((shown(&rule, 0).down, shown(&rule, 1).down, shown(&rule, 1_000).down), (Some(Left::Seconds(30)), Some(Left::Seconds(30)), Some(Left::Seconds(29))));
        assert_eq!(shown(&rule, 50 + 2_500).helping, Some((MATE, Part(50))));
        assert_eq!(shown(&rule, 0).mates, Shown::NOTHING.mates);
    }

    #[test]
    fn a_helper_sees_whom_he_helps_and_no_prompt_meanwhile() {
        let rule = helped(MATE, OWN);
        let seen = shown(&rule, 50 + 5_000);
        assert_eq!((seen.helping, seen.help, seen.down), (Some((MATE, Part(100))), None, None));
        assert_eq!(seen.mates[3], Some(Left::Seconds(25)));
        assert_eq!(seen.mates.iter().flatten().count(), 1);
    }

    #[test]
    fn once_the_fight_is_over_nobodys_time_runs() {
        let mut rule = helped(OWN, MATE);
        for value in Command::FightEnded.values() {
            rule.step(&tables(), HIT_AT, OWN, value);
        }
        assert_eq!((shown(&rule, 0).down, shown(&rule, 60_000).down), (Some(Left::NoEnd), Some(Left::NoEnd)));
    }

    #[test]
    fn with_nobody_down_there_is_the_prompt_alone() {
        assert_eq!(shown(&State::EMPTY, 0), Shown { help: Some((MATE, Medkit::HisOwn)), ..Shown::NOTHING });
    }
}
