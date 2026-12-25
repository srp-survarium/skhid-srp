//! Patch 600: how a mission's bodies are shown. A body is lent to men of other sides and names than its profile's,
//! and every game shows the man who lives in it: from his entry until the body's next one, so a dead one lies there
//! as he was. Who a place shows is decided here alone: it is written where the game reads it as it goes, and told to
//! the movies that have made something of it before. A line of the kill feed is written later than its death: while it
//! is written, its two bodies are the men of the death's time, which the death's event carries.

use mission_rule::{CharacterRow, DeathMen, PLACES, Place, Side, State, Tables};

use crate::this_match::{ThisMatch, Told};
use crate::vostok::shown::{self, NAME_ROOM, Shown};
use crate::vostok::{Context, GameCell, GameWorldUi, Lock, Movie, OptionsRead, Thread};

/// The call by which a movie is told who a place shows: its player icons, the hud's lists (the Tab list and its map)
/// and a replay's players bar have each made a marker or a row of it by its profile.
const TELL: &core::ffi::CStr = c"root.mission_man";

type Worn = [Option<CharacterRow>; PLACES as usize];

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

/// The options have been read: what their places are shown as before anybody wears them.
pub fn options_read(thread: &Thread, read: Option<&OptionsRead<'_>>) {
    PROFILES.with(thread, |profiles| {
        for (place, profile) in (0..PLACES).zip(profiles) {
            *profile = read.and_then(|read| read.shown(place));
        }
    });
}

/// Every body is shown as the man that it wears by `rule`, one that has worn nobody as its profile.
pub fn show(thread: &Thread, rule: &State, tables: &Tables) {
    let profiles = PROFILES.with(thread, |profiles| *profiles);
    for place in (0..PLACES).filter_map(Place::new).filter(|&place| tables.bodies().contains(place)) {
        if let Some(profile) = profiles[usize::from(place.get())] {
            shown::show(place.get(), &worn_as(profile, rule.wears(place), tables));
        }
    }
}

/// The records of a death's bodies name the men of its time, for the kill feed's line about it, which reads them for
/// the names and the friend-or-foe colour. [`show`] puts back who is worn once the line is written. `killer`: none for
/// a death without one, whose line names the victim twice.
pub fn show_line(thread: &Thread, tables: &Tables, victim: Place, killer: Option<Place>, men: DeathMen) {
    let profiles = PROFILES.with(thread, |profiles| *profiles);
    let line = [Some((victim, men.victim)), killer.map(|killer| (killer, men.killer))];
    for (place, man) in line.into_iter().flatten().filter(|&(place, _)| tables.bodies().contains(place)) {
        if let Some(profile) = profiles[usize::from(place.get())] {
            shown::show_in_record(place.get(), &worn_as(profile, man, tables));
        }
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

/// Every frame: each movie is told the men that have changed since it was told last, a new one every body.
pub fn tell(ctx: &Context<'_>, rule: &State, tables: &Tables) {
    let thread = ctx.thread();
    let mut worn: Worn = [None; PLACES as usize];
    for (place, worn) in (0..PLACES).filter_map(Place::new).zip(&mut worn) {
        *worn = rule.wears(place);
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return };
    let replay_bar = ui.game_world(thread).and_then(|world| world.replay_player());
    let screens = [(Screen::Icons, ui.icons_movie()), (Screen::Lists, ui.hud_movie()), (Screen::ReplayBar, replay_bar)];
    for (screen, movie) in screens {
        if let Some(movie) = movie {
            tell_movie(thread, &movie, &TOLD[screen as usize], &worn, tables);
        }
    }
}

/// `movie` is told the places whose man is another than it was told last. Not all taken: told again next frame.
fn tell_movie(thread: &Thread, movie: &Movie<'_>, last: &GameCell<Told<Worn>>, worn: &Worn, tables: &Tables) {
    let told = last.get(thread).to(thread, movie.id());
    if told.as_ref() == Some(worn) {
        return;
    }
    let profiles = PROFILES.with(thread, |profiles| *profiles);
    let mut taken = true;
    for place in (0..PLACES).filter_map(Place::new).filter(|&place| tables.bodies().contains(place)) {
        let at = usize::from(place.get());
        if told.is_some_and(|told| told[at] == worn[at]) {
            continue;
        }
        let Some(profile) = profiles[at] else { continue };
        let shown = worn_as(profile, worn[at], tables);
        if let Ok(name) = core::ffi::CStr::from_bytes_until_nul(&shown.name) {
            taken &= movie.invoke_uints_text(TELL, [u32::from(place.get()), seen_as(shown.team)], name);
        }
    }
    if taken {
        last.set(thread, Told::now(thread, (movie.id(), *worn)));
    }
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
