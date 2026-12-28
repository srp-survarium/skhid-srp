//! What an enemy is at for as long as it stands in the line with the dart: a man breaks a thing that is to be guarded,
//! or calls for help by radio. The panel ranks it among the rest (`docs/notes/mission_panel.md`).

use std::collections::{BTreeMap, BTreeSet};

use mission::Language;
use mission::map::Position;

use super::enemy::Does;
use super::line::{Deed, Height, Line, StandingDeed};
use super::{Moment, filled_in, shown_name};

/// So much over or under a player's feet a place is a floor above or below him, in metres,
const FLOOR: f64 = 3.0;
/// and stays so until it is this near to his height again.
const STILL_A_FLOOR: f64 = 2.5;

/// What a panel shows of one deed.
pub(super) struct Shown {
    line: String,
    height: Height,
}

impl Shown {
    pub(super) fn nothing(deed: Deed) -> Shown {
        Shown { line: Line::Standing(deed, None).to_string(), height: Height::Level }
    }

    /// The line of the deed as it is now, if the panel does not show it yet. `seen`: where it goes on, who does it and
    /// the mission's words.
    fn tells(&mut self, to: usize, deed: Deed, seen: Option<(Position, String, String)>, moment: Moment) -> Option<String> {
        let standing = seen.map(|(at, name, words)| {
            self.height = height(at, moment.around.height(to), self.height);
            StandingDeed { at, height: self.height, name, words }
        });
        let line = Line::Standing(deed, standing).to_string();
        super::changed(&mut self.line, line)
    }
}

fn height(at: Position, feet: Option<f64>, was: Height) -> Height {
    let Some(over) = feet.map(|feet| at.y - feet) else {
        return Height::Level;
    };
    let from = |side| if was == side { STILL_A_FLOOR } else { FLOOR };
    if over > from(Height::Above) {
        Height::Above
    } else if -over > from(Height::Below) {
        Height::Below
    } else {
        Height::Level
    }
}

/// Of the things at which a man works, the one that loses a life soonest, as the small line under the clock has it.
pub(super) fn breaking(to: usize, language: Option<Language>, shown: &mut Shown, moment: Moment) -> Option<String> {
    let mission = moment.run.mission();
    let is_left = |target| moment.run.state().lives.get(target).is_some_and(|&lives| lives > 0);
    let seen = moment
        .at_work
        .iter()
        .filter(|(target, _)| moment.run.state().end.is_none() && is_left(target))
        .min_by_key(|&(target, left)| (left, target))
        .and_then(|(target, _)| {
            let (_, man) = moment.workers.iter().find(|(worked, _)| worked == target)?;
            let name = shown_name(mission.cast.men().get(*man)?.person, language, moment);
            let thing = &mission.targets[target];
            let words = thing.under_attack.as_ref();
            let words = words.map_or_else(String::new, |words| filled_in(words, language, moment));
            Some((mission.map.points[&thing.at].position, name, words))
        });
    shown.tells(to, Deed::Breaking, seen, moment)
}

/// The calls for help that players were told of: the man, where he was then, and who was told. Nobody learns more, or
/// earlier, than by the short line of a call.
#[derive(Default)]
pub(super) struct Calls(BTreeMap<usize, (Position, BTreeSet<usize>)>);

impl Calls {
    /// Forgets the calls that are over.
    pub(super) fn ends(&mut self, moment: Moment) {
        self.0.retain(|man, _| moment.calling.contains(man));
    }

    /// The call that begins with this deed, told to these.
    pub(super) fn begin(&mut self, does: &Does, readers: impl Iterator<Item = usize>) {
        let call = self.0.entry(does.man).or_insert_with(|| (does.at, BTreeSet::new()));
        call.0 = does.at;
        call.1.extend(readers);
    }

    /// The line for the player at `to`, if his panel does not show it yet.
    pub(super) fn line(&self, to: usize, language: Option<Language>, shown: &mut Shown, moment: Moment) -> Option<String> {
        let seen = self
            .0
            .iter()
            .find(|(man, (_, readers))| {
                moment.run.state().end.is_none() && moment.calling.contains(man) && readers.contains(&to)
            })
            .and_then(|(&man, &(at, _))| {
                let person = moment.run.mission().cast.men().get(man)?.person;
                Some((at, shown_name(person, language, moment), String::new()))
            });
        shown.tells(to, Deed::Calling, seen, moment)
    }
}
