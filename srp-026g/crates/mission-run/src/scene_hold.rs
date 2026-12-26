//! A short scene holds its characters. Each stays where the scene took him or last put him (`teleport`, `go`), facing
//! as that says, whatever he was ordered before: without this he walks back to that order in the middle of a shot. The
//! scene's end, or a later order of the story's, lets him go.

use std::collections::BTreeMap;

use mission::Name;

/// Where a scene holds a man.
#[derive(Clone, Debug, PartialEq)]
pub enum Held<P> {
    /// Where he stood when it took him.
    Took(P),
    /// At the point to which it last sent him or where it set him down.
    Sent(Name),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneHold<P>(BTreeMap<usize, Option<Held<P>>>);

impl<P> Default for SceneHold<P> {
    fn default() -> Self {
        SceneHold(BTreeMap::new())
    }
}

impl<P: Clone> SceneHold<P> {
    /// The characters of the scene that is shown are these; none with no scene. `here`: where a man stands now, none if he
    /// is not there to be held. Gives the men whom it has just taken or let go.
    pub fn casts(&mut self, men: &[usize], here: impl Fn(usize) -> Option<P>) -> Vec<usize> {
        let mut changed: Vec<usize> = self.0.keys().copied().filter(|man| !men.contains(man)).collect();
        self.0.retain(|man, _| men.contains(man));
        for &man in men {
            match self.0.entry(man) {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    let took = here(man).map(Held::Took);
                    if took.is_some() {
                        changed.push(man);
                    }
                    slot.insert(took);
                }
                std::collections::btree_map::Entry::Occupied(mut slot) if slot.get().is_none() => {
                    if let Some(feet) = here(man) {
                        slot.insert(Some(Held::Took(feet)));
                        changed.push(man);
                    }
                }
                std::collections::btree_map::Entry::Occupied(_) => {}
            }
        }
        changed
    }

    /// The scene sends him to this point or sets him down there. False: it does not hold him.
    pub fn sends(&mut self, man: usize, point: &Name) -> bool {
        self.0.get_mut(&man).map(|held| *held = Some(Held::Sent(point.clone()))).is_some()
    }

    /// He has an order of the story's from now on.
    pub fn lets_go(&mut self, man: usize) {
        self.0.remove(&man);
    }

    pub fn of(&self, man: usize) -> Option<&Held<P>> {
        self.0.get(&man).and_then(Option::as_ref)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_man_is_held_where_the_scene_last_put_him_until_it_ends() {
        let tree = Name::new("tree").expect("a name");
        let mut hold = SceneHold::default();
        assert!(!hold.sends(2, &tree), "no scene holds him");
        assert_eq!(hold.casts(&[2, 5], |man| (man == 2).then_some(1.0)), [2], "one who is not there is not held");
        assert_eq!(hold.of(2), Some(&Held::Took(1.0)));
        assert!(hold.sends(2, &tree));
        assert_eq!(hold.casts(&[2, 5], |_| Some(9.0)), [5], "the next shot takes nobody anew");
        assert_eq!(hold.of(2), Some(&Held::Sent(tree.clone())));
        hold.lets_go(5);
        assert_eq!(hold.casts(&[], |_| None), [2]);
        assert_eq!(hold.of(2), None);
    }

    #[test]
    fn a_cast_man_who_enters_late_keeps_the_point_the_scene_sent_him_to() {
        let bank = Name::new("bank").expect("a name");
        let mut hold = SceneHold::default();
        assert_eq!(hold.casts(&[3], |_| None), Vec::<usize>::new());
        assert_eq!(hold.of(3), None);
        assert!(hold.sends(3, &bank));
        assert_eq!(hold.of(3), Some(&Held::Sent(bank.clone())));
        assert_eq!(hold.casts(&[3], |_| Some(9.0)), Vec::<usize>::new());
        assert_eq!(hold.of(3), Some(&Held::Sent(bank)));
    }
}
