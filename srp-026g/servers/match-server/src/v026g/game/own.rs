//! What a game keeps for what its match is beyond its mode ([`Beyond`]): a shooting range's targets and desk, or a
//! mission's people and story. Each is lent out to the code that works with it and with the game at once, and put
//! back: the `Option`s here are only that.

use range_desk::Build;

use super::desk::Desk;
use super::mission::People;
use super::{Game, Settings};
use super::story::Story;
use crate::v026g::beyond::Beyond;
use crate::v026g::range_targets::RangeTargets;
use crate::v026g::registry::Formed;

pub(super) enum Own {
    /// A match of its mode: nothing.
    Plain,
    Range(Box<InRange>),
    Mission(Box<InMission>),
}

/// A shooting range's: what its target places do, and its weapon desk ([`super::desk`]).
pub(super) struct InRange {
    targets: RangeTargets,
    /// A range's map has one. Only a range match is played on such a map (`MapMode::is_offered`).
    desk: Option<Desk>,
}

/// A mission's: its people, and its story.
pub(super) struct InMission {
    people: Option<People>,
    story: Option<Story>,
}

impl Own {
    pub(super) fn of(formed: &Formed, settings: &Settings) -> Own {
        match &formed.beyond {
            Beyond::Plain => Own::Plain,
            Beyond::Range(stations) => {
                let driven = formed.places.iter().map(|place| place.driven);
                Own::Range(Box::new(InRange {
                    targets: RangeTargets::new(formed.match_id, stations, driven),
                    desk: Desk::of(formed.played.match_map().map()),
                }))
            }
            Beyond::Mission { drawn, men_at_start, numbers, .. } => {
                let people = People::of(drawn.clone(), men_at_start.clone(), numbers.clone(), formed, settings);
                Own::Mission(Box::new(InMission { people: Some(people), story: Some(Story::of(drawn.clone())) }))
            }
        }
    }

    pub(super) fn targets(&self) -> Option<&RangeTargets> {
        match self {
            Own::Range(range) => Some(&range.targets),
            Own::Plain | Own::Mission(_) => None,
        }
    }

    pub(super) fn targets_mut(&mut self) -> Option<&mut RangeTargets> {
        match self {
            Own::Range(range) => Some(&mut range.targets),
            Own::Plain | Own::Mission(_) => None,
        }
    }

    /// The builds listed at the weapon desk, in their order: none where there is no desk.
    pub(super) fn desk_builds(&self) -> Vec<Build> {
        match self {
            Own::Range(range) => range.desk.as_ref().map(Desk::builds).unwrap_or_default(),
            Own::Plain | Own::Mission(_) => Vec::new(),
        }
    }

    pub(super) fn take_desk(&mut self) -> Option<Desk> {
        match self {
            Own::Range(range) => range.desk.take(),
            Own::Plain | Own::Mission(_) => None,
        }
    }

    pub(super) fn put_desk(&mut self, desk: Desk) {
        if let Own::Range(range) = self {
            range.desk = Some(desk);
        }
    }

    pub(super) fn people(&self) -> Option<&People> {
        match self {
            Own::Mission(mission) => mission.people.as_ref(),
            Own::Plain | Own::Range(_) => None,
        }
    }

    pub(super) fn people_mut(&mut self) -> Option<&mut People> {
        match self {
            Own::Mission(mission) => mission.people.as_mut(),
            Own::Plain | Own::Range(_) => None,
        }
    }

    /// The people to work with, and the story to ask meanwhile.
    pub(super) fn people_and_story(&mut self) -> (Option<&mut People>, Option<&Story>) {
        match self {
            Own::Mission(mission) => (mission.people.as_mut(), mission.story.as_ref()),
            Own::Plain | Own::Range(_) => (None, None),
        }
    }

    fn take_people(&mut self) -> Option<People> {
        match self {
            Own::Mission(mission) => mission.people.take(),
            Own::Plain | Own::Range(_) => None,
        }
    }

    fn put_people(&mut self, people: People) {
        if let Own::Mission(mission) = self {
            mission.people = Some(people);
        }
    }

    pub(super) fn story(&self) -> Option<&Story> {
        match self {
            Own::Mission(mission) => mission.story.as_ref(),
            Own::Plain | Own::Range(_) => None,
        }
    }

    pub(super) fn story_mut(&mut self) -> Option<&mut Story> {
        match self {
            Own::Mission(mission) => mission.story.as_mut(),
            Own::Plain | Own::Range(_) => None,
        }
    }

    fn take_story(&mut self) -> Option<Story> {
        match self {
            Own::Mission(mission) => mission.story.take(),
            Own::Plain | Own::Range(_) => None,
        }
    }

    fn put_story(&mut self, story: Story) {
        if let Own::Mission(mission) = self {
            mission.story = Some(story);
        }
    }
}

impl Game {
    /// Lends the mission's people to `does`, which works with the game at once, and takes them back whatever it does.
    /// None: the match has no mission, and nothing is done.
    pub(super) fn with_people<R>(&mut self, does: impl FnOnce(&mut Game, &mut People) -> R) -> Option<R> {
        let mut people = self.own.take_people()?;
        let done = does(self, &mut people);
        self.own.put_people(people);
        Some(done)
    }

    /// [`Game::with_people`] for the mission's story.
    pub(super) fn with_story<R>(&mut self, does: impl FnOnce(&mut Game, &mut Story) -> R) -> Option<R> {
        let mut story = self.own.take_story()?;
        let done = does(self, &mut story);
        self.own.put_story(story);
        Some(done)
    }
}
