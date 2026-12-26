//! The line of the panel that says which places of the match the mission's named friends and named neutrals have
//! ([`named_line`]): their tags in the world are the panel's. A friend's name stands over him only when the player needs
//! it: left behind, so that it shows where he is, or near, while the player looks at him; a fallen one's the game shows.

use std::collections::BTreeSet;

use mission::words::Relation;
use mission::{Name, Spot};

use super::super::watch::Offer;
use super::Moment;
use super::line::Line;

/// So near, in metres, a friend's name shows while the player looks at him.
pub(super) const NAME_NEAR: f64 = 10.0;

/// A friend who was left behind is so no more once he is this much nearer than where he became so, in metres, so that
/// his name does not come and go while he walks at that distance.
const BEHIND_EASES: f64 = 3.0;

/// The characters with a name of their own who have a body, and are related so to the players.
fn men_of<'a>(relation: Relation, moment: Moment<'a>) -> impl Iterator<Item = &'a Name> {
    let cast = &moment.run.mission().cast;
    cast.men()
        .into_iter()
        .filter(move |man| moment.run.relation(&cast.players, &cast.groups[man.group].side) == relation)
        .filter_map(|man| Some(&man.character?.name))
}

/// The named friend at whom the key of the player at `to` does something now.
pub(super) fn friend_at_the_key<'a>(to: usize, moment: Moment<'a>) -> Option<&'a Name> {
    let name = match moment.offered.get(&to)? {
        Offer::Word(name, _) => *name,
        Offer::Use(one) => match one.spot {
            Spot::Character(name) => name,
            Spot::Point(_) | Spot::Crate(_) | Spot::Thing(_) | Spot::Door(_) => return None,
        },
    };
    men_of(Relation::Allied, moment).find(|&friend| friend == name)
}

/// The line for the player at `to`. `behind`: the places of the friends who were left behind for him by the line before,
/// and then by this one.
pub(super) fn named_line(to: usize, behind: &mut BTreeSet<usize>, moment: Moment) -> String {
    let lost = moment.run.mission().head.left_behind_metres();
    let placed = |relation: Relation| {
        let men = men_of(relation, moment).filter_map(|name| Some((moment.around.place_of(name)?, name)));
        let mut men: Vec<(usize, &Name)> = men.collect();
        men.sort_unstable();
        men
    };
    let friends = placed(Relation::Allied);
    // Where the key is at him, his name stands with what the key does, beside the crosshair, and not over him too.
    let at_the_key = friend_at_the_key(to, moment);
    let mut near = Vec::new();
    let mut left = BTreeSet::new();
    for &(place, name) in &friends {
        let Some(metres) = moment.around.distance(to, name) else {
            continue;
        };
        let from = if behind.contains(&place) { lost - BEHIND_EASES } else { lost };
        if metres > from {
            left.insert(place);
        } else if metres <= NAME_NEAR && at_the_key != Some(name) {
            near.push(place);
        }
    }
    *behind = left;
    Line::Named {
        friends: friends.iter().map(|&(place, _)| place).collect(),
        neutrals: placed(Relation::Neutral).iter().map(|&(place, _)| place).collect(),
        behind: behind.iter().copied().collect(),
        near,
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use mission::Name;
    use mission::cast::Standing;
    use mission::map::Position;

    use super::super::super::meadow::{Bell, Play, name, with_a_foe};
    use super::super::Around;
    use super::*;

    /// The baker, when he has a body, is at this place.
    struct There(Option<usize>, Option<f64>);

    impl Around for There {
        fn place_of(&self, _: &Name) -> Option<usize> {
            self.0
        }

        fn distance(&self, _: usize, _: &Name) -> Option<f64> {
            self.1
        }

        fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
            false
        }

        fn is_foe_within(&self, _: Position, _: f64) -> bool {
            false
        }

        fn away(&self, _: usize, _: Position) -> Option<f64> {
            None
        }
    }

    fn line(play: &Play, baker: Option<usize>) -> String {
        line_at(play, baker, None, &mut BTreeSet::new())
    }

    fn line_at(play: &Play, baker: Option<usize>, away: Option<f64>, behind: &mut BTreeSet<usize>) -> String {
        let moment = Moment {
            run: &play.run,
            world: &play.world,
            around: &There(baker, away),
            offered: &BTreeMap::new(),
            friends: &BTreeMap::new(),
            things: &BTreeMap::new(),
            at_work: &[],
            workers: &[],
            calling: &[],
        };
        named_line(3, behind, moment)
    }

    fn bell() -> Bell<'static> {
        Bell {
            stages: &[("waits", "\n    on enter=bank {\n        win\n    }")],
            ..Bell::default()
        }
    }

    #[test]
    fn a_named_friend_is_told_by_the_place_of_his_body() {
        let play = Play::of(&bell());
        assert_eq!(line(&play, Some(7)), "F 7 - - -|");
        assert_eq!(line(&play, None), "F - - - -|", "he has none");
    }

    #[test]
    fn a_friends_name_may_stand_when_he_is_near_or_was_left_behind() {
        let play = Play::of(&bell());
        let mut behind = BTreeSet::new();
        let mut at = |metres| line_at(&play, Some(7), Some(metres), &mut behind);
        assert_eq!(at(NAME_NEAR), "F 7 - - 7|");
        assert_eq!(at(NAME_NEAR + 1.0), "F 7 - - -|");
        assert_eq!(at(26.0), "F 7 - 7 -|", "left behind");
        assert_eq!(at(23.0), "F 7 - 7 -|", "a little nearer is not back yet");
        assert_eq!(at(21.0), "F 7 - - -|");
        assert_eq!(at(23.0), "F 7 - - -|", "and not behind again before the whole way");
    }

    #[test]
    fn a_named_man_of_the_enemys_is_no_friend() {
        let play = Play::begin(with_a_foe(bell().compiled()));
        assert_eq!(line(&play, Some(7)), "F - - - -|");
    }

    #[test]
    fn a_named_man_of_a_neutral_side_is_told_apart_from_a_friend() {
        let mut mission = with_a_foe(bell().compiled());
        // The fixture's author says nothing of the two sides, and such sides are enemies.
        mission.cast.relations.push(Standing {
            sides: [name("locals"), name("raiders")],
            relation: Relation::Neutral,
        });
        let play = Play::begin(mission);
        assert_eq!(line(&play, Some(7)), "F - 7 - -|");
    }
}
