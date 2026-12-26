//! The line of the panel that says which places of the match the mission's named friends and named neutrals have
//! ([`named_line`]): their tags in the world are the panel's.

use mission::words::Relation;

use super::Moment;
use super::line::Line;

/// The characters with a name of their own who have a body: those who are on the players' side, or on one allied with it,
/// and those who are on one that is neutral to it. A man without a name of his own is like any other of his kind.
pub(super) fn named_line(moment: Moment) -> String {
    let cast = &moment.run.mission().cast;
    let placed = |relation: Relation| {
        let mut places: Vec<usize> = cast
            .men()
            .into_iter()
            .filter(|man| moment.run.relation(&cast.players, &cast.groups[man.group].side) == relation)
            .filter_map(|man| moment.around.place_of(&man.character?.name))
            .collect();
        places.sort_unstable();
        places
    };
    Line::Named { friends: placed(Relation::Allied), neutrals: placed(Relation::Neutral) }.to_string()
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
    struct There(Option<usize>);

    impl Around for There {
        fn place_of(&self, _: &Name) -> Option<usize> {
            self.0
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

        fn away(&self, _: usize, _: Position) -> Option<f64> {
            None
        }
    }

    fn line(play: &Play, baker: Option<usize>) -> String {
        let moment = Moment {
            run: &play.run,
            world: &play.world,
            around: &There(baker),
            offered: &BTreeMap::new(),
            friends: &BTreeMap::new(),
            things: &BTreeMap::new(),
            at_work: &[],
        };
        named_line(moment)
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
        assert_eq!(line(&play, Some(7)), "F 7 -|");
        assert_eq!(line(&play, None), "F - -|", "he has none");
    }

    #[test]
    fn a_named_man_of_the_enemys_is_no_friend() {
        let play = Play::begin(with_a_foe(bell().compiled()));
        assert_eq!(line(&play, Some(7)), "F - -|");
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
        assert_eq!(line(&play, Some(7)), "F - 7|");
    }
}
