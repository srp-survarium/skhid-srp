//! Patch 600: how a mission's bodies are shown. A body is lent to men of other sides and names than its profile's,
//! and every game shows the man who lives in it: from his entry until the body's next one, so a dead one lies there
//! as he was.

use mission_rule::{CharacterRow, PLACES, Place, State, Tables};

use crate::this_match::{ThisMatch, Told};
use crate::vostok::shown::{self, NAME_ROOM, Shown};
use crate::vostok::{Context, GameCell, GameWorldUi, Lock, OptionsRead, Thread};

/// The call of the player icons movie that renames the icon over a head.
const RENAME: &core::ffi::CStr = c"root.set_player_icon_name";

type Worn = [Option<CharacterRow>; PLACES as usize];

/// How each place was shown by the options that were read last: its profile's side and name.
static PROFILES: Lock<[Option<Shown>; PLACES as usize]> = Lock::new([None; PLACES as usize]);

/// Who was worn when the icons movie was last told the names.
static TOLD: GameCell<Told<Worn>> = GameCell::new(ThisMatch::NONE);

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

/// Every frame: the icons movie, which names a place when it makes its icon, is told the names that have changed
/// since.
pub fn tell_names(ctx: &Context<'_>, rule: &State, tables: &Tables) {
    let thread = ctx.thread();
    let mut worn: Worn = [None; PLACES as usize];
    for (place, worn) in (0..PLACES).filter_map(Place::new).zip(&mut worn) {
        *worn = rule.wears(place);
    }
    let Some(movie) = GameWorldUi::at_update_icons(ctx).and_then(|ui| ui.icons_movie()) else { return };
    let told = TOLD.get(thread).to(thread, movie.id());
    if told == Some(worn) {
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
        let name = worn_as(profile, worn[at], tables).name;
        if let Ok(name) = core::ffi::CStr::from_bytes_until_nul(&name) {
            taken &= movie.invoke_uint_text(RENAME, u32::from(place.get()), name);
        }
    }
    if taken {
        TOLD.set(thread, Told::now(thread, (movie.id(), worn)));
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
