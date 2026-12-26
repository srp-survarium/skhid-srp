//! What the players read of an enemy as he does something: "raised the alarm!", "is looking for you". The mission's table of short lines
//! says which of it they read at all and how often.

use std::collections::BTreeMap;
use std::time::Duration;

use mission::cast::Person;
use mission::map::Position;
use mission::shared::{BarkRule, SaidBy};
use mission::words::{Bark, Caption, Relation};
use mission::{Language, Name, Seconds};

use super::line::Line;
use super::{Moment, shown_name};

/// The mates of the player who caused it read it too, if the enemy is so near to them, in metres.
pub const MATES_WITHIN: f64 = 40.0;

/// One of the mission's people does this.
#[derive(Clone, Debug, PartialEq)]
pub struct Does {
    /// His number in the mission's list ([`mission::cast::Cast::men`]).
    pub man: usize,
    pub what: Bark,
    pub at: Position,
    /// The match's place of the player whose doing it is, as far as that can be said.
    pub caused_by: Option<usize>,
    /// It is said to the players within so many metres of him alone. None: to all whom it concerns.
    pub within: Option<f64>,
}

impl Does {
    /// For what an enemy does.
    pub(super) fn concerns(&self, player: usize, moment: Moment) -> bool {
        let away = || moment.around.away(player, self.at);
        // A call for help that reaches here was seen by one of the squad, who tells the others.
        self.what == Bark::CallsHelp || self.caused_by == Some(player) || away().is_some_and(|metres| metres <= MATES_WITHIN)
    }
}

/// Who is not to be read of again for a while: a man, or his whole group where one of it stands for all.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Speaker {
    Man(usize),
    Group(Name),
}

fn speaker(man: usize, group: &Name, one_of_group: bool) -> Speaker {
    if one_of_group {
        Speaker::Group(group.clone())
    } else {
        Speaker::Man(man)
    }
}

/// What is not to be read again of the same man, or the same group, before its time.
pub(super) struct Repeated {
    what: Bark,
    speaker: Speaker,
    cooldown: Seconds,
}

impl Repeated {
    /// What this man of the group does, by its row of the table.
    pub(super) fn of(rule: &BarkRule, man: usize, group: &Name) -> Repeated {
        Repeated {
            what: rule.event,
            speaker: speaker(man, group, rule.one_of_group),
            cooldown: rule.cooldown,
        }
    }
}

/// What is read of an enemy.
pub(super) struct News<'a> {
    does: Caption,
    at: Position,
    person: &'a Person,
    pub(super) repeated: Repeated,
}

impl<'a> News<'a> {
    /// None: the players read nothing of it.
    pub(super) fn of(does: &Does, moment: Moment<'a>) -> Option<News<'a>> {
        let mission = moment.run.mission();
        let man = mission.cast.men().into_iter().nth(does.man)?;
        let side = &mission.cast.groups[man.group].side;
        if moment.run.relation(&mission.cast.players, side) != Relation::Hostile {
            return None;
        }
        let shown = &mission.shared.shown_names[&man.person.shown_name];
        let by = SaidBy::Faction(shown.faction.clone());
        let is_his = |rule: &&BarkRule| rule.event == does.what && rule.by == by;
        let rule = mission.shared.barks.iter().find(is_his)?;
        let news = News {
            does: rule.caption,
            at: does.at,
            person: man.person,
            repeated: Repeated::of(rule, does.man, man.group),
        };
        (rule.caption != Caption::Nothing).then_some(news)
    }

    pub(super) fn line(&self, language: Option<Language>, moment: Moment) -> String {
        let line = Line::Enemy {
            does: self.does,
            at: self.at,
            name: shown_name(self.person, language, moment),
        };
        line.to_string()
    }
}

/// When a reader may read the same of the same men again, by the story's time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pauses(BTreeMap<(usize, Bark, Speaker), Duration>);

impl Pauses {
    pub(super) fn is_over(&self, reader: usize, of: &Repeated, now: Duration) -> bool {
        let until = self.0.get(&(reader, of.what, of.speaker.clone()));
        until.is_none_or(|until| *until <= now)
    }

    /// He reads it now.
    pub(super) fn begin(&mut self, reader: usize, of: &Repeated, now: Duration) {
        let until = now.saturating_add(of.cooldown.duration());
        self.0.insert((reader, of.what, of.speaker.clone()), until);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::super::meadow::{Bell, Meadow, Play, with_a_foe};
    use super::super::{Around, Teller};
    use super::*;

    const AT: Position = Position { x: 5.0, y: 0.0, z: 0.0 };

    /// The players at the places 3, 4 and 5 are so far from [`AT`].
    struct Away([f64; 3]);

    impl Around for Away {
        fn place_of(&self, _: &Name) -> Option<usize> {
            None
        }

        fn distance(&self, _: usize, _: &Name) -> Option<f64> {
            None
        }

        fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
            false
        }

        fn is_foe_within(&self, _: Position, _: f64) -> bool {
            false
        }

        fn away(&self, player: usize, _: Position) -> Option<f64> {
            Some(self.0[player - 3])
        }
    }

    struct Show {
        play: Play,
        teller: Teller,
        around: Away,
    }

    impl Show {
        /// Nothing happens in this mission but what its enemies do. `is_foe`: the baker is one.
        fn of(is_foe: bool, away: [f64; 3]) -> Show {
            let bell = Bell {
                stages: &[("waits", "\n    on enter=bank {\n        win\n    }")],
                ..Bell::default()
            };
            let mut mission = with_a_foe(bell.compiled());
            if !is_foe {
                let own = mission.cast.players.clone();
                mission.cast.groups.values_mut().for_each(|group| group.side = own.clone());
            }
            let mut show = Show {
                play: Play::begin(mission),
                teller: Teller::default(),
                around: Away(away),
            };
            for player in [3, 4, 5] {
                show.tells(|teller, moment| teller.hears(player, "L en", moment));
            }
            show
        }

        fn tells(&mut self, of: impl FnOnce(&mut Teller, Moment) -> Vec<super::super::Told>) -> Vec<(usize, String)> {
            let moment = Moment {
                run: &self.play.run,
                world: &Meadow::default(),
                around: &self.around,
                offered: &BTreeMap::new(),
                friends: &BTreeMap::new(),
                things: &BTreeMap::new(),
                at_work: &[],
                workers: &[],
                calling: &[],
            };
            let told = of(&mut self.teller, moment).into_iter();
            told.map(|told| (told.to, told.line)).collect()
        }

        /// Who reads that the baker does this at this second, for which the player at place 3 is to blame.
        fn readers(&mut self, second: u32, what: Bark) -> Vec<usize> {
            self.readers_of(second, what, 3)
        }

        fn readers_of(&mut self, second: u32, what: Bark, caused_by: usize) -> Vec<usize> {
            self.play.wait_until(second);
            let does = Does { man: 0, what, at: AT, caused_by: Some(caused_by), within: None };
            let told = self.tells(|teller, moment| teller.people(&[does], moment));
            told.into_iter().map(|(to, _)| to).collect()
        }
    }

    #[test]
    fn a_call_for_help_that_the_panels_hear_of_is_read_by_all() {
        let mut show = Show::of(true, [120.0, 90.0, 50.0]);
        assert_eq!(show.readers(1, Bark::CallsHelp), [3, 4, 5]);
    }

    #[test]
    fn he_who_caused_it_reads_it_at_any_distance_and_his_mates_near_by() {
        let mut show = Show::of(true, [120.0, 40.0, 40.1]);
        assert_eq!(show.readers(1, Bark::Suspicious), [3, 4]);
    }

    #[test]
    fn the_same_is_read_again_after_its_pause() {
        let mut show = Show::of(true, [120.0, 40.0, 40.1]);
        let seen = [(1, 2), (20, 0), (21, 2)].map(|(second, readers)| (show.readers(second, Bark::SawYou).len(), readers));
        assert!(seen.iter().all(|(readers, expected)| readers == expected), "{seen:?}");
        assert_eq!(show.readers(22, Bark::Suspicious), [3, 4], "it has a pause of its own");
    }

    /// The player at place 5 stands too far off to read it of his mate, and causes it himself a little later.
    #[test]
    fn what_one_has_read_is_news_to_another() {
        let mut show = Show::of(true, [120.0, 40.0, 60.0]);
        assert_eq!(show.readers_of(1, Bark::SawYou, 3), [3, 4]);
        assert_eq!(show.readers_of(9, Bark::SawYou, 5), [5]);
    }

    #[test]
    fn nothing_is_read_of_what_the_table_has_no_line_for() {
        assert_eq!(Show::of(false, [1.0; 3]).readers(1, Bark::Suspicious), [0; 0]);
        for what in [Bark::ManDown, Bark::Grenade] {
            assert_eq!(Show::of(true, [1.0; 3]).readers(1, what), [0; 0], "{what:?}");
        }
    }

    /// Of the baker's two mates one speaks for all where the table has it so.
    #[test]
    fn a_pause_is_a_mans_own_or_his_groups() {
        let speaker = |man, one_of_group| speaker(man, &Name::new("villagers").expect("a name"), one_of_group);
        assert_eq!(speaker(1, true), speaker(2, true));
        assert_ne!(speaker(1, false), speaker(2, false));
    }
}
