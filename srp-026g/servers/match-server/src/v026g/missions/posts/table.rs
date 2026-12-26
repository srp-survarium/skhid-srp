//! Who has which post of a site, over all the groups that live there. Nothing else says who holds a post.
//!
//! A change of one man's place can change another's: who stood beside him holds the post, and whoever stays beside goes
//! with another man from then on. So every change of places gives the men whose place is another one after it, or is
//! beside another man, and each of them needs another duty.

use std::collections::{BTreeMap, BTreeSet};

use mission::Name;

/// The posts of all the sites of a mission, by the site's name.
pub type Posts = BTreeMap<Name, PostTable>;

/// A man's place at his site: he holds a post, or stands with the man who does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stand {
    At(Name),
    Beside(Name),
}

impl Stand {
    pub fn post(&self) -> &Name {
        match self {
            Stand::At(post) | Stand::Beside(post) => post,
        }
    }
}

/// The posts of one site that are open. A man is named by his number in the mission's list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PostTable(BTreeMap<Name, Held>);

#[derive(Clone, Debug, PartialEq)]
struct Held {
    given: Given,
    /// The first holds the post, and the others stand beside him: when he goes, the next holds it.
    men: Vec<usize>,
    /// Who is on his way to take it over from its holder.
    claimant: Option<usize>,
}

/// To whom a post is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Given {
    Anybody,
    /// Only to a group that stands on guard.
    Guards,
    /// Closed: no calm man moves to it or claims it any more, and with the last who is there it is gone.
    Nobody,
}

impl PostTable {
    /// These posts, each with its holder.
    pub fn filled(posts: impl IntoIterator<Item = (Name, Option<usize>)>) -> PostTable {
        let held = |holder: Option<usize>| Held { given: Given::Anybody, men: holder.into_iter().collect(), claimant: None };
        PostTable(posts.into_iter().map(|(post, holder)| (post, held(holder))).collect())
    }

    pub fn holder(&self, post: &Name) -> Option<usize> {
        self.0.get(post)?.men.first().copied()
    }

    /// The posts that nobody holds and that a man may still move to.
    pub fn free(&self) -> impl Iterator<Item = &Name> {
        let free = self.0.iter().filter(|(_, held)| held.men.is_empty() && held.given != Given::Nobody);
        free.map(|(post, _)| post)
    }

    /// His place. A man who is on his way to another post still has his own. None: he has none.
    pub fn post_of(&self, man: usize) -> Option<Stand> {
        self.places().remove(&man).map(|(stand, _)| stand)
    }

    /// The place of each man who has one, and who holds its post.
    fn places(&self) -> BTreeMap<usize, (Stand, usize)> {
        let mut places = BTreeMap::new();
        for (post, held) in &self.0 {
            if let Some((&holder, beside)) = held.men.split_first() {
                places.insert(holder, (Stand::At(post.clone()), holder));
                places.extend(beside.iter().map(|&man| (man, (Stand::Beside(post.clone()), holder))));
            }
        }
        places
    }

    /// Makes the change, and gives the men whose place is another one after it, or is beside another man.
    fn changing(&mut self, change: impl FnOnce(&mut Self)) -> Vec<usize> {
        let before = self.places();
        change(self);
        self.sweep();
        let after = self.places();
        let men: BTreeSet<usize> = before.keys().chain(after.keys()).copied().collect();
        men.into_iter().filter(|man| before.get(man) != after.get(man)).collect()
    }

    /// New places for these men, all at once, so that two can change places. Nobody else moves: a post whose holder is
    /// not among them stays his, and whoever is sent to it stands beside him. Whoever is sent to a post that is not open
    /// stays where he is.
    #[must_use = "each of these men needs another duty"]
    pub fn take(&mut self, places: &[(usize, Stand)]) -> Vec<usize> {
        let (places, lost): (Vec<_>, Vec<_>) = places.iter().partition(|(_, stand)| self.0.contains_key(stand.post()));
        for (man, stand) in lost {
            log::error!("The mission's man {man} is sent to the post '{}', which is not open", stand.post());
        }
        let is_moved = |man: usize| places.iter().any(|&&(moved, _)| moved == man);
        let kept = self.0.iter().filter(|(_, held)| held.men.first().is_some_and(|&holder| !is_moved(holder)));
        let mut has_holder: BTreeSet<Name> = kept.map(|(post, _)| post.clone()).collect();
        self.changing(|table| {
            for &&(man, _) in &places {
                table.lift(man);
            }
            for (man, stand) in places {
                // No post has gone since they were looked up: lifting a man removes none.
                let Some(held) = table.0.get_mut(stand.post()) else { continue };
                match stand {
                    Stand::At(post) if has_holder.insert(post.clone()) => held.men.insert(0, *man),
                    Stand::At(_) | Stand::Beside(_) => held.men.push(*man),
                }
            }
        })
    }

    /// No calm man moves to the post or claims it any more. Whoever is there stays until he is moved or goes, and
    /// [`Self::take`] can still send men to it as long as somebody is.
    pub fn close(&mut self, post: &Name) {
        if let Some(held) = self.0.get_mut(post) {
            (held.given, held.claimant) = (Given::Nobody, None);
        }
        self.sweep();
    }

    /// A post that is manned only on guard is there from now on, for those who are on guard.
    pub fn open(&mut self, post: &Name) {
        let held = Held { given: Given::Guards, men: Vec::new(), claimant: None };
        self.0.entry(post.clone()).or_insert(held);
    }

    /// The man is gone from his place: the first beside him holds his post from now on.
    #[must_use = "each of these men needs another duty"]
    pub fn leave(&mut self, man: usize) -> Vec<usize> {
        self.changing(|table| table.lift(man))
    }

    /// The man leaves his place for this post. Nobody's place changes if it is not free for him.
    #[must_use = "each of these men needs another duty"]
    pub fn move_up(&mut self, man: usize, post: &Name) -> Vec<usize> {
        if !self.0.get(post).is_some_and(|held| held.given == Given::Anybody && held.men.is_empty()) {
            return Vec::new();
        }
        self.changing(|table| {
            table.lift(man);
            table.stand_first(post, man);
        })
    }

    /// The man sets out to take this post over from its holder. False: nobody holds it, another is on his way already,
    /// or it is given to nobody.
    pub fn claim(&mut self, post: &Name, man: usize) -> bool {
        let is_free_to_claim = |held: &Held| {
            held.given == Given::Anybody && held.claimant.is_none() && held.men.first().is_some_and(|&holder| holder != man)
        };
        if !self.0.get(post).is_some_and(is_free_to_claim) {
            return false;
        }
        for (name, held) in &mut self.0 {
            if name == post {
                held.claimant = Some(man);
            } else if held.claimant == Some(man) {
                held.claimant = None;
            }
        }
        true
    }

    /// Who is on his way to this post. None: nobody, also because its holder has changed since he set out.
    pub fn claimant(&self, post: &Name) -> Option<usize> {
        self.0.get(post)?.claimant
    }

    /// He who set out does not come.
    pub fn drop_claim(&mut self, post: &Name) {
        if let Some(held) = self.0.get_mut(post) {
            held.claimant = None;
        }
    }

    /// The claimant has arrived and holds the post. Its old holder takes the post that he left, or stands beside him if
    /// there is none for him. Nobody's place changes if nobody was on his way.
    #[must_use = "each of these men needs another duty"]
    pub fn hand_over(&mut self, post: &Name) -> Vec<usize> {
        let Some((comes, goes)) = self.claimant(post).zip(self.holder(post)) else {
            return Vec::new();
        };
        let left = self.post_of(comes);
        self.changing(|table| {
            table.lift(comes);
            table.lift(goes);
            table.stand_first(post, comes);
            match left {
                Some(Stand::At(own)) if table.0.get(&own).is_some_and(|held| held.given == Given::Anybody) => {
                    table.stand_first(&own, goes);
                }
                _ => table.0.get_mut(post).into_iter().for_each(|held| held.men.push(goes)),
            }
        })
    }

    fn stand_first(&mut self, post: &Name, man: usize) {
        if let Some(held) = self.0.get_mut(post) {
            held.men.insert(0, man);
        }
    }

    /// Takes the man from wherever he is. Whoever was on his way to take over from him is not any more, nor is he.
    fn lift(&mut self, man: usize) {
        for held in self.0.values_mut() {
            if held.claimant == Some(man) || held.men.first() == Some(&man) {
                held.claimant = None;
            }
            held.men.retain(|&other| other != man);
        }
    }

    fn sweep(&mut self) {
        self.0.retain(|_, held| held.given != Given::Nobody || !held.men.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    fn at(post: &str) -> Stand {
        Stand::At(name(post))
    }

    fn beside(post: &str) -> Stand {
        Stand::Beside(name(post))
    }

    /// The door is held by 1 and the weir by 2; the loft is free.
    fn mill() -> PostTable {
        PostTable::filled([("door", Some(1)), ("loft", None), ("weir", Some(2))].map(|(post, man)| (name(post), man)))
    }

    /// Each open post with its men, the holder first.
    fn told(table: &PostTable) -> Vec<String> {
        let told = |(post, held): (&Name, &Held)| format!("{post} {:?}", held.men);
        table.0.iter().map(told).collect()
    }

    #[test]
    fn a_man_has_the_post_that_he_holds_or_stands_beside_its_holder() {
        let mut mill = mill();
        assert_eq!(mill.take(&[(3, beside("door"))]), [3]);
        assert_eq!([1, 3, 4].map(|man| mill.post_of(man)), [Some(at("door")), Some(beside("door")), None]);
        assert_eq!([mill.holder(&name("door")), mill.holder(&name("loft"))], [Some(1), None]);
    }

    #[test]
    fn who_was_beside_a_man_holds_his_post_when_he_goes() {
        let mut mill = mill();
        assert_eq!(mill.take(&[(3, beside("door")), (4, beside("door"))]), [3, 4]);
        assert_eq!(mill.leave(1), [1, 3, 4], "4 goes with 3 from now on");
        assert_eq!(told(&mill), ["door [3, 4]", "loft []", "weir [2]"]);
    }

    #[test]
    fn men_change_places_at_once_and_a_post_stays_with_a_holder_who_is_not_moved() {
        let mut mill = mill();
        assert_eq!(mill.take(&[(1, at("weir")), (2, at("door"))]), [1, 2]);
        assert_eq!(told(&mill), ["door [2]", "loft []", "weir [1]"]);
        assert_eq!(mill.take(&[(3, at("door")), (4, beside("loft")), (5, at("loft"))]), [3, 4, 5]);
        assert_eq!(told(&mill), ["door [2, 3]", "loft [5, 4]", "weir [1]"]);
    }

    /// 3 stays beside the door and does not come to hold it, though its holder goes and it is named for another.
    #[test]
    fn a_post_whose_holder_is_moved_goes_to_whom_it_is_named_for() {
        let mut mill = mill();
        assert_eq!(mill.take(&[(3, beside("door"))]), [3]);
        assert_eq!(mill.take(&[(1, at("loft")), (4, at("door"))]), [1, 3, 4]);
        assert_eq!(told(&mill), ["door [4, 3]", "loft [1]", "weir [2]"]);
    }

    #[test]
    fn who_is_left_behind_at_a_post_holds_it_and_is_named_with_those_who_were_moved() {
        let mut mill = mill();
        assert_eq!(mill.take(&[(3, beside("door"))]), [3]);
        assert_eq!(mill.take(&[(1, at("loft"))]), [1, 3]);
        assert_eq!(mill.post_of(3), Some(at("door")));
    }

    #[test]
    fn who_is_sent_to_a_post_that_is_not_open_stays_where_he_is() {
        let mut mill = mill();
        assert_eq!(mill.take(&[(1, at("roof")), (2, at("loft"))]), [2]);
        assert_eq!(told(&mill), ["door [1]", "loft [2]", "weir []"]);
    }

    #[test]
    fn a_closed_post_keeps_its_men_and_is_gone_with_the_last_of_them() {
        let mut mill = mill();
        mill.close(&name("loft"));
        mill.close(&name("door"));
        assert_eq!(told(&mill), ["door [1]", "weir [2]"]);
        assert!(!mill.claim(&name("door"), 2));
        assert_eq!(mill.leave(1), [1]);
        assert_eq!(told(&mill), ["weir [2]"]);
    }

    #[test]
    fn a_post_that_is_opened_on_guard_is_no_calm_mans_to_move_to_or_to_claim() {
        let mut mill = mill();
        mill.open(&name("roof"));
        assert!(mill.move_up(1, &name("roof")).is_empty());
        assert_eq!(mill.take(&[(3, at("roof"))]), [3]);
        assert!(!mill.claim(&name("roof"), 1));
        assert_eq!(mill.holder(&name("roof")), Some(3));
    }

    #[test]
    fn a_man_moves_up_only_to_a_free_post() {
        let mut mill = mill();
        assert!(mill.move_up(2, &name("door")).is_empty());
        assert_eq!(mill.move_up(2, &name("loft")), [2]);
        assert_eq!(told(&mill), ["door [1]", "loft [2]", "weir []"]);
    }

    #[test]
    fn who_is_relieved_takes_the_post_that_the_other_left() {
        let mut mill = mill();
        assert!(!mill.claim(&name("loft"), 2), "nobody is there to relieve");
        assert!(mill.claim(&name("door"), 2));
        assert!(!mill.claim(&name("door"), 3), "another is on his way");
        assert_eq!((mill.claimant(&name("door")), mill.post_of(2)), (Some(2), Some(at("weir"))));
        assert_eq!(mill.hand_over(&name("door")), [1, 2]);
        assert_eq!(told(&mill), ["door [2]", "loft []", "weir [1]"]);
        assert!(mill.hand_over(&name("door")).is_empty(), "nobody is on his way");
    }

    #[test]
    fn who_is_relieved_by_a_man_without_a_post_stays_beside_him() {
        let mut mill = mill();
        assert!(mill.claim(&name("door"), 3));
        assert_eq!(mill.hand_over(&name("door")), [1, 3]);
        assert_eq!(told(&mill), ["door [3, 1]", "loft []", "weir [2]"]);
    }

    #[test]
    fn a_relief_is_off_when_either_man_goes_or_the_one_who_comes_is_drawn_to_another_post() {
        let door = name("door");
        for gone in [1, 3] {
            let mut mill = mill();
            assert!(mill.claim(&door, 3));
            let _ = mill.leave(gone);
            assert_eq!(mill.claimant(&door), None, "{gone} is gone");
        }
        let mut mill = mill();
        assert!(mill.claim(&door, 3));
        assert!(mill.claim(&name("weir"), 3));
        assert_eq!((mill.claimant(&door), mill.claimant(&name("weir"))), (None, Some(3)));
        mill.drop_claim(&name("weir"));
        assert_eq!(mill.claimant(&name("weir")), None);
    }
}
