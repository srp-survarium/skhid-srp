//! How the story has a man of a mission hold himself: his pose, where his gun is and what he has in his hand.

use std::collections::BTreeMap;

use ::mission::Name;
use ::mission::cast::Start;
use ::mission::shared::Bearing;
use ::mission::story::Order;
use ::mission::words::Gun;

/// A man's own, from the cast's word and the story's steps. The default: as any man of the game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Posture {
    /// The pose that he holds while nothing is wrong: a row of the motions' poses.
    pub pose: Option<Name>,
    /// Where he has his gun, until a step says otherwise, whatever he does meanwhile.
    pub gun: Option<Gun>,
    /// The thing in his hand. It lasts as long as the pose.
    pub holding: Option<Name>,
}

impl Posture {
    pub fn at_start(start: Option<&Start>) -> Posture {
        let pose = start.and_then(|start| start.pose.clone());
        Posture { pose, gun: start.and_then(|start| start.gun), holding: None }
    }

    /// The story's step `pose`. One that says nothing of the gun takes the pose's own, else leaves it where it is.
    pub fn takes(&mut self, told: &Bearing, pose_gun: Option<Gun>) {
        self.pose = Some(told.pose.clone());
        self.gun = told.gun.or(pose_gun).or(self.gun);
        self.holding = told.holding.clone();
    }

    /// The story gives him an order, or takes its order back: a pose that he was told before it ends.
    pub fn is_ordered(&mut self, order: Option<&Order>) {
        self.pose = match order {
            Some(Order::Stay { at: _, pose }) => pose.clone(),
            _ => None,
        };
        self.holding = None;
    }

    /// He makes an act that leads from one pose into another; none: standing.
    pub fn acts(&mut self, from: Option<&Name>, to: Option<&Name>) {
        if self.pose.as_ref() == from && from != to {
            self.pose = to.cloned();
            self.holding = None;
        }
    }

    /// Whether no gun is to be seen on him.
    pub fn has_gun_away(&self) -> bool {
        self.gun == Some(Gun::Hidden)
    }

    /// Whether he has his gun at the ready although nothing is wrong: then he is not shown calm. What the story or the
    /// cast says of his gun goes before what the pastime that he is at does (`pastime`).
    pub fn keeps_gun_ready(&self, pastime: Option<Gun>) -> bool {
        self.gun.or(pastime) == Some(Gun::Ready)
    }
}

/// What the games were last told of whose gun is put away, by the match's places.
#[derive(Debug, Default)]
pub(super) struct Stows(BTreeMap<usize, Option<bool>>);

impl Stows {
    /// What the games are to be told of the place, where the gun is `away` or not, if they were not told so. As a match begins
    /// nobody's is away.
    pub fn news(&mut self, place: usize, away: bool) -> Option<bool> {
        let told = self.0.entry(place).or_insert(Some(false));
        (*told != Some(away)).then(|| {
            *told = Some(away);
            away
        })
    }

    /// What the games were told of the place may not have reached them: they are told anew.
    pub fn forgets(&mut self, place: usize) {
        self.0.insert(place, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).unwrap()
    }

    fn bearing(pose: &str, gun: Option<Gun>, holding: Option<&str>) -> Bearing {
        Bearing { pose: name(pose), gun, holding: holding.map(name) }
    }

    #[test]
    fn a_hidden_gun_stays_hidden_until_a_step_says_otherwise() {
        let start = Start { at: name("cell"), has_body: true, pose: Some(name("kneel")), gun: Some(Gun::Hidden) };
        let mut posture = Posture::at_start(Some(&start));
        assert!(posture.has_gun_away() && posture.pose == Some(name("kneel")));
        posture.takes(&bearing("stand", None, None), None);
        posture.is_ordered(None);
        assert!(posture.has_gun_away());
        posture.takes(&bearing("stand", Some(Gun::Ready), None), Some(Gun::Hidden));
        assert!(!posture.has_gun_away() && posture.keeps_gun_ready(Some(Gun::Down)));
        posture.takes(&bearing("stand_rest", None, None), Some(Gun::Hidden));
        assert!(posture.has_gun_away());
    }

    #[test]
    fn a_pastime_says_where_the_gun_is_of_a_man_of_whom_the_story_says_nothing() {
        let mut posture = Posture::default();
        assert!(posture.keeps_gun_ready(Some(Gun::Ready)) && !posture.keeps_gun_ready(Some(Gun::Down)));
        assert!(!posture.keeps_gun_ready(None));
        posture.takes(&bearing("stand", Some(Gun::Down), None), None);
        assert!(!posture.keeps_gun_ready(Some(Gun::Ready)));
    }

    #[test]
    fn a_thing_in_the_hand_ends_with_the_pose() {
        let mut posture = Posture::default();
        posture.takes(&bearing("kneel", None, Some("rope")), None);
        posture.acts(Some(&name("sit")), None);
        assert_eq!(posture.holding, Some(name("rope")), "an act from another pose leaves him as he is");
        posture.acts(Some(&name("kneel")), Some(&name("kneel")));
        assert_eq!(posture.holding, Some(name("rope")));
        posture.acts(Some(&name("kneel")), None);
        assert_eq!(posture, Posture::default());
        posture.takes(&bearing("stand", None, Some("cigarette")), None);
        let stay = Order::Stay { at: name("tree"), pose: Some(name("sit")) };
        posture.is_ordered(Some(&stay));
        assert_eq!(posture, Posture { pose: Some(name("sit")), gun: None, holding: None });
    }

    #[test]
    fn the_games_are_told_of_a_gun_once_and_anew_after_a_loss() {
        let mut stows = Stows::default();
        assert_eq!(stows.news(4, false), None);
        assert_eq!((stows.news(4, true), stows.news(4, true)), (Some(true), None));
        stows.forgets(4);
        assert_eq!((stows.news(4, false), stows.news(4, false)), (Some(false), None));
    }
}
