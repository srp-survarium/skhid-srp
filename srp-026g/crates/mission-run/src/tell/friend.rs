//! What a friend who goes with the players says to them as he goes: "Wait.", "Now.", "On my way." The mission's table of short lines has
//! his words, often in several ways. He is heard by every player, near by or by radio, unless what he says holds for some of them alone.

use std::collections::BTreeSet;

use mission::Text;
use mission::shared::{BarkRule, Said, SaidBy};
use mission::words::{Bark, Relation};

use super::enemy::Repeated;
use super::{Caption, Does, Moment, SpokenBy, Teller, Told};

/// The row of the table for what this man says, and his group. None: he is no friend, or friends say nothing then.
fn row<'a>(does: &Does, moment: Moment<'a>) -> Option<(&'a BarkRule, Repeated)> {
    let mission = moment.run.mission();
    let man = mission.cast.men().into_iter().nth(does.man)?;
    let side = &mission.cast.groups[man.group].side;
    let players = &mission.cast.players;
    if side != players && moment.run.relation(players, side) != Relation::Allied {
        return None;
    }
    let is_his = |rule: &&BarkRule| rule.event == does.what && rule.by == SaidBy::Friend;
    let rule = mission.shared.barks.iter().find(is_his)?;
    Some((rule, Repeated::of(rule, does.man, man.group)))
}

impl Teller {
    /// The lines for the panels of all who hear him now.
    pub(super) fn friend_says(&mut self, does: &Does, moment: Moment) -> Vec<Told> {
        let now = moment.run.state().time;
        let Some((rule, repeated)) = row(does, moment) else {
            return Vec::new();
        };
        let is_near = |to| does.within.is_none_or(|within| moment.around.away(to, does.at).is_some_and(|metres| metres <= within));
        let hears = |to: &usize| is_near(*to) && self.pauses.is_over(*to, &repeated, now);
        let heard_by: BTreeSet<usize> = self.panels.keys().copied().filter(hears).collect();
        if heard_by.is_empty() {
            return Vec::new();
        }
        let Some(line) = self.next_way(rule.event, &rule.said) else {
            return Vec::new();
        };
        heard_by.iter().for_each(|&to| self.pauses.begin(to, &repeated, now));
        self.caption = Some(Caption {
            by: SpokenBy::Man(does.man, does.at),
            line,
            since: now,
            heard_by: Some(heard_by),
            low: false,
            foe: None,
        });
        self.plays_the_caption(moment);
        self.to_each(|to, language| self.caption_line(to, language, moment))
    }

    /// The same is never said twice in a row in the same way, if there is another. None: it has no text.
    fn next_way(&mut self, what: Bark, said: &Said) -> Option<Text> {
        let Said::Texts(texts) = said else {
            return None;
        };
        let way = self.ways.entry(what).or_default();
        let text = texts.get(*way % texts.len().max(1))?.clone();
        *way += 1;
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use mission::map::Position;
    use mission::words::Caption as Shown;
    use mission::{Name, Seconds};

    use super::super::super::meadow::{Bell, Meadow, Play};
    use super::super::Around;
    use super::*;

    const AT: Position = Position { x: 5.0, y: 0.0, z: 0.0 };

    /// The players at the places 3, 4 and 5 are so far from the friend.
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
    }

    impl Show {
        /// The baker is a friend, who says "wait" in two ways and "now" in one, "wait" again after ten seconds at the soonest.
        fn new() -> Show {
            let bell = Bell {
                stages: &[("waits", "\n    on enter=bank {\n        win\n    }")],
                ..Bell::default()
            };
            let mut mission = bell.compiled();
            let own = mission.cast.players.clone();
            mission.cast.groups.values_mut().for_each(|group| group.side = own.clone());
            let row = |event, texts: &[&str], cooldown| BarkRule {
                event,
                by: SaidBy::Friend,
                said: Said::Texts(texts.iter().map(|text| Text::read(text).expect("a line")).collect()),
                caption: Shown::Nothing,
                cooldown: Seconds(cooldown),
                one_of_group: false,
            };
            mission.shared.barks = vec![
                row(Bark::GuideWait, &["Wait.", "Hold."], 10.0),
                row(Bark::GuideNow, &["Now."], 0.0),
            ];
            let mut show = Show { play: Play::begin(mission), teller: Teller::default() };
            for player in [3, 4, 5] {
                show.tells(|teller, moment| teller.hears(player, "L en", moment));
            }
            show
        }

        fn tells(&mut self, of: impl FnOnce(&mut Teller, Moment) -> Vec<Told>) -> Vec<(usize, String)> {
            let moment = Moment {
                run: &self.play.run,
                world: &Meadow::default(),
                around: &Away([4.0, 12.0, 60.0]),
                offered: &BTreeMap::new(),
                friends: &BTreeMap::new(),
                things: &BTreeMap::new(),
                at_work: &[],
                workers: &[],
                calling: &[],
            };
            of(&mut self.teller, moment).into_iter().map(|told| (told.to, told.line)).collect()
        }

        /// Who hears what the baker says at this second, each with his line's last words.
        fn hear(&mut self, second: u32, what: Bark, within: Option<f64>) -> Vec<(usize, String)> {
            self.play.wait_until(second);
            let does = Does { man: 0, what, at: AT, caused_by: None, within };
            let told = self.tells(|teller, moment| teller.people(&[does], moment));
            told.into_iter().map(|(to, line)| (to, line.rsplit('|').next().unwrap_or_default().to_owned())).collect()
        }
    }

    fn all(words: &str) -> Vec<(usize, String)> {
        [3, 4, 5].map(|to| (to, words.to_owned())).into()
    }

    #[test]
    fn a_friend_is_heard_by_all_and_says_the_same_in_another_way_after_its_pause() {
        let mut show = Show::new();
        assert_eq!(show.hear(1, Bark::GuideWait, None), all("Wait."));
        assert_eq!(show.hear(9, Bark::GuideWait, None), []);
        assert_eq!(show.hear(11, Bark::GuideWait, None), all("Hold."));
        assert_eq!(show.hear(21, Bark::GuideWait, None), all("Wait."));
    }

    /// Whoever reads its words again reads none that were not said to him.
    #[test]
    fn what_holds_for_those_near_by_is_told_to_them_alone() {
        let mut show = Show::new();
        assert_eq!(show.hear(1, Bark::GuideNow, Some(8.0)), [(3, "Now.".to_owned())]);
        let again = |show: &mut Show, player| show.tells(|teller, moment| teller.hears(player, "L en", moment));
        assert!(again(&mut show, 3).iter().any(|(_, line)| line.ends_with("|Now.")));
        assert!(again(&mut show, 4).iter().all(|(_, line)| !line.ends_with("|Now.")));
    }

    #[test]
    fn he_is_heard_by_radio_from_far_away() {
        let mut show = Show::new();
        show.play.wait_until(1);
        let does = Does { man: 0, what: Bark::GuideWait, at: AT, caused_by: None, within: None };
        let told = show.tells(|teller, moment| teller.people(&[does], moment));
        let how: Vec<&str> = told.iter().filter_map(|(_, line)| line.split('|').next()?.rsplit(' ').next()).collect();
        assert_eq!(how, ["n", "n", "r"], "{told:?}");
    }

    #[test]
    fn what_friends_have_no_words_for_is_not_heard() {
        assert_eq!(Show::new().hear(1, Bark::Reloading, None), []);
    }
}
