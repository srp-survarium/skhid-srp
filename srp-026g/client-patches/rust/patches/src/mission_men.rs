//! Patch 600: how a mission's bodies are shown. A body is lent to men of other sides and names than its profile's,
//! and every game shows the man who lives in it: from his entry until the body's next one, so a dead one lies there
//! as he was. Who a place shows is decided here alone: it is written where the game reads it as it goes, and told to
//! the movies that have made something of it before. A line of the kill feed is written later than its death: while it
//! is written, its two bodies are the men of the death's time, which the death's event carries.
//!
//! The hud is told the players' names too: its captions name whoever asked or voted, and the game hands the movie the
//! names only with the Tab list, which it makes before anybody has entered the match and again only while Tab shows.

use mission_rule::{CharacterRow, DeathMen, PLACES, Place, Side, State, Tables};

use crate::this_match::{ThisMatch, Told};
use crate::vostok::shown::{self, NAME_ROOM, Shown};
use crate::vostok::{Context, GameCell, GameWorldUi, Lock, Movie, OptionsRead, Thread};

/// The call by which a movie is told who a place shows: its player icons, the hud's lists (the Tab list and its map)
/// and a replay's players bar have each made a marker or a row of it by its profile.
const TELL: &core::ffi::CStr = c"root.mission_man";

/// The call by which the hud movie is told a player's name.
const TELL_PLAYER: &core::ffi::CStr = c"root.mission_player";

type Worn = [Option<CharacterRow>; PLACES as usize];
/// The players' names, each with zeros after it: all zeros for a place without one.
type Names = [[u8; NAME_ROOM]; PLACES as usize];

/// How each place was shown by the options that were read last: its profile's side and name.
static PROFILES: Lock<[Option<Shown>; PLACES as usize]> = Lock::new([None; PLACES as usize]);

/// The movies that are told.
#[derive(Clone, Copy)]
enum Screen {
    Icons,
    Lists,
    ReplayBar,
}

/// Who was worn when each of the movies was last told.
static TOLD: [GameCell<Told<Worn>>; 3] = [const { GameCell::new(ThisMatch::NONE) }; 3];

/// The names the hud movie has.
static TOLD_NAMES: GameCell<Told<Names>> = GameCell::new(ThisMatch::NONE);

/// The options have been read: what their places are shown as before anybody wears them.
pub fn options_read(thread: &Thread, read: Option<&OptionsRead<'_>>) {
    PROFILES.with(thread, |profiles| {
        for (place, profile) in (0..PLACES).zip(profiles) {
            *profile = read.and_then(|read| read.shown(place));
        }
    });
}

/// How the bodies are shown now. It is taken from the rule under its lock, and written and told with the lock free:
/// both are the game's work.
pub struct Men {
    worn: Worn,
    /// What each body is shown as; none for a place that is no body's, or has no profile.
    shown: [Option<Shown>; PLACES as usize],
}

impl Men {
    pub fn of(thread: &Thread, rule: &State, tables: &Tables) -> Men {
        let profiles = PROFILES.with(thread, |profiles| *profiles);
        let mut men = Men { worn: [None; PLACES as usize], shown: [None; PLACES as usize] };
        for place in (0..PLACES).filter_map(Place::new) {
            let at = usize::from(place.get());
            men.worn[at] = rule.wears(place);
            if tables.bodies().contains(place) {
                men.shown[at] = profiles[at].map(|profile| worn_as(profile, men.worn[at], tables));
            }
        }
        men
    }

    /// Every body is shown as the man that it wears, one that has worn nobody as its profile.
    pub fn show(&self) {
        for (place, shown) in (0..PLACES).zip(&self.shown) {
            if let Some(shown) = shown {
                shown::show(place, shown);
            }
        }
    }

    /// Every frame: each movie is told the men that have changed since it was told last, a new one every body.
    pub fn tell(&self, ctx: &Context<'_>) {
        let thread = ctx.thread();
        let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return };
        let replay_bar = ui.game_world(thread).and_then(|world| world.replay_player());
        let screens =
            [(Screen::Icons, ui.icons_movie()), (Screen::Lists, ui.hud_movie()), (Screen::ReplayBar, replay_bar)];
        for (screen, movie) in screens {
            if let Some(movie) = movie {
                tell_movie(thread, &movie, &TOLD[screen as usize], self);
            }
        }
        if let Some(hud) = ui.hud_movie() {
            tell_names(thread, &hud, &self.players(thread));
        }
    }

    /// The names of the places that are no body's: the game's record of each, the profile's where it has none.
    fn players(&self, thread: &Thread) -> Names {
        let profiles = PROFILES.with(thread, |profiles| *profiles);
        let mut names: Names = [[0; NAME_ROOM]; PLACES as usize];
        for ((place, name), body) in (0..PLACES).zip(&mut names).zip(&self.shown) {
            if body.is_none() {
                let profile = profiles[usize::from(place)].map(|profile| profile.name);
                *name = shown::recorded_name(place).or(profile).unwrap_or(*name);
            }
        }
        names
    }
}

/// The records of a death's bodies that name the men of its time, for the kill feed's line about it, which reads them
/// for the names and the friend-or-foe colour: each place and what it is shown as meanwhile. [`Men::show`] puts back
/// who is worn once the line is written. `killer`: none for a death without one, whose line names the victim twice.
pub fn line(thread: &Thread, tables: &Tables, victim: Place, killer: Option<Place>, men: DeathMen)
            -> [Option<(Place, Shown)>; 2] {
    let profiles = PROFILES.with(thread, |profiles| *profiles);
    [Some((victim, men.victim)), killer.map(|killer| (killer, men.killer))].map(|line| {
        let (place, man) = line.filter(|&(place, _)| tables.bodies().contains(place))?;
        let profile = profiles[usize::from(place.get())]?;
        Some((place, worn_as(profile, man, tables)))
    })
}

/// The records of a line are written ([`line`]).
pub fn show_line(records: &[Option<(Place, Shown)>]) {
    for (place, shown) in records.iter().flatten() {
        shown::show_in_record(place.get(), shown);
    }
}

/// How a body with this profile is shown while it wears `character`.
fn worn_as(profile: Shown, character: Option<CharacterRow>, tables: &Tables) -> Shown {
    let Some(character) = character.and_then(|row| tables.character(row)) else { return profile };
    let name = tables.name(character.name).map_or(profile.name, |name| {
        let mut room = [0; NAME_ROOM];
        room[..name.as_bytes().len()].copy_from_slice(name.as_bytes());
        room
    });
    Shown { team: character.side.team(), name }
}

/// A side as the movies take it, seen from the players' (TeamSide in the movies; the game's own lists send the same).
fn seen_as(team: u8) -> u32 {
    if team == Side::PLAYERS.team() { 1 } else { 2 }
}

/// `movie` is told the places whose man is another than it was told last. Not all taken: told again next frame.
fn tell_movie(thread: &Thread, movie: &Movie<'_>, last: &GameCell<Told<Worn>>, men: &Men) {
    let told = last.get(thread).to(thread, movie.id());
    if told.as_ref() == Some(&men.worn) {
        return;
    }
    let mut taken = true;
    for (place, shown) in (0..PLACES).zip(&men.shown) {
        let at = usize::from(place);
        if told.is_some_and(|told| told[at] == men.worn[at]) {
            continue;
        }
        let Some(shown) = shown else { continue };
        if let Ok(name) = core::ffi::CStr::from_bytes_until_nul(&shown.name) {
            taken &= movie.invoke_uints_text(TELL, [u32::from(place), seen_as(shown.team)], name);
        }
    }
    if taken {
        last.set(thread, Told::now(thread, (movie.id(), men.worn)));
    }
}

/// The hud movie is told each name that it has not. Not all taken: told again next frame.
fn tell_names(thread: &Thread, hud: &Movie<'_>, names: &Names) {
    let told = TOLD_NAMES.get(thread).to(thread, hud.id());
    if told.as_ref() == Some(names) {
        return;
    }
    let mut taken = true;
    for (place, name) in news(told.as_ref(), names) {
        taken &= hud.invoke_uints_text(TELL_PLAYER, [u32::from(place)], name);
    }
    if taken {
        TOLD_NAMES.set(thread, Told::now(thread, (hud.id(), *names)));
    }
}

/// The names that are other than `told`. A place without a name says nothing: the movie keeps the name of a player
/// who has left.
fn news<'n>(told: Option<&'n Names>, names: &'n Names) -> impl Iterator<Item = (u8, &'n core::ffi::CStr)> {
    (0..PLACES).zip(names).filter_map(move |(place, name)| {
        let is_new = told.is_none_or(|told| told[usize::from(place)] != *name);
        let name = core::ffi::CStr::from_bytes_until_nul(name).ok()?;
        (is_new && !name.is_empty()).then_some((place, name))
    })
}

#[cfg(test)]
mod tests {
    use mission_rule::tables::{Character, Kit, Point};
    use mission_rule::{NameRow, ShownName, Side};

    use super::*;

    fn name(text: &str) -> [u8; NAME_ROOM] {
        let mut room = [0; NAME_ROOM];
        room[..text.len()].copy_from_slice(text.as_bytes());
        room
    }

    #[test]
    fn the_movie_is_told_a_name_once_one_two_or_three_players_and_nothing_of_one_who_left() {
        let mut names: Names = [[0; NAME_ROOM]; PLACES as usize];
        let told = |told: Option<&Names>, names: &Names| {
            news(told, names).map(|(place, name)| (place, name.to_bytes().to_vec())).collect::<Vec<_>>()
        };
        assert_eq!(told(None, &names), [], "nobody is known yet");
        names[0] = name("first");
        assert_eq!(told(None, &names), [(0, b"first".to_vec())]);
        let before = names;
        (names[1], names[2]) = (name("second"), name("third"));
        assert_eq!(told(Some(&before), &names), [(1, b"second".to_vec()), (2, b"third".to_vec())]);
        let before = names;
        names[1] = [0; NAME_ROOM];
        assert_eq!(told(Some(&before), &names), [], "the movie keeps the name of who left");
        // a new movie (a replay wound back, the next match) is told everyone
        assert_eq!(told(None, &names).len(), 2);
    }

    #[test]
    fn a_body_is_shown_as_the_man_it_wears_and_as_its_profile_before_it_wears_one() {
        let man = Character { kit: Kit::new(0).unwrap(), side: Side::new(3).unwrap(), name: NameRow::new(0).unwrap() };
        let point = Point::at([0.0; 3], 0.0).unwrap();
        let tables = Tables::of(Default::default(), &[point], &[man], &[]).unwrap();
        let tables = tables.with_names(&[ShownName::new("Bandit").unwrap()]).unwrap();
        let profile = Shown { team: 1, name: name("A soldier with a long name") };

        let shown = worn_as(profile, CharacterRow::new(0), &tables);
        assert_eq!((shown.team, shown.name), (Side::new(3).unwrap().team(), name("Bandit")), "nothing left of the old");
        for nobody in [None, CharacterRow::new(1)] {
            let shown = worn_as(profile, nobody, &tables);
            assert_eq!((shown.team, shown.name), (1, profile.name));
        }
    }
}
