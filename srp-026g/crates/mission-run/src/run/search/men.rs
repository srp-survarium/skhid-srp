//! The characters of a mission, as far as the search follows them: who can die, who has no body yet, and what a
//! condition reads of them.

use std::collections::{BTreeMap, BTreeSet};

use mission::cast::{Character, People};
use mission::condition::Reading;
use mission::story::{Event, Happening, Rule};
use mission::{Company, DeadEnd, Drawn, Name, NameKind, Spot, Whereabouts, Who};

pub(super) struct Men {
    /// Those whose death can change the story.
    pub mortal: BTreeSet<Name>,
    /// Of those, groups whom nothing tells apart: which of one of them is dead is all the same, only how many.
    alike: Vec<Vec<Name>>,
    /// Those who have no body until the story brings them.
    pub unbrought: BTreeSet<Name>,
    companies: Vec<OfCompany>,
}

/// The characters of a group or of a side.
struct OfCompany {
    company: Company,
    characters: Vec<Name>,
    /// Nobody else is of it, so how many of it live is known.
    is_all: bool,
}

/// Who is not there at one place of the search.
#[derive(Clone, Copy)]
pub(super) struct Gone<'a> {
    pub dead: &'a BTreeSet<Name>,
    pub unbrought: &'a BTreeSet<Name>,
}

impl Gone<'_> {
    pub fn has(self, name: &Name) -> bool {
        self.dead.contains(name) || self.unbrought.contains(name)
    }
}

fn characters(mission: &Drawn) -> impl Iterator<Item = (&Name, &Character)> {
    let groups = mission.cast.groups.iter();
    groups.flat_map(|(group, of)| {
        of.people.iter().filter_map(move |people| match people {
            People::Character(character) => Some((group, character)),
            People::Unnamed { .. } | People::Wave { .. } => None,
        })
    })
}

/// The characters of a group of whom the story names none: it hears of their deaths by their group or their side alone, so
/// they are one like another. Who has a body and who has none are not.
fn alike(mission: &Drawn, mortal: &BTreeSet<Name>) -> Vec<Vec<Name>> {
    let named = mission.story_asks();
    let mut alike: BTreeMap<(&Name, bool), Vec<Name>> = BTreeMap::new();
    for (group, character) in characters(mission) {
        let has_body = character.starts.as_ref().is_none_or(|start| start.has_body);
        let is_one_of_many = character.needed.is_none() && !named.contains(&(NameKind::Character, character.name.clone()));
        if is_one_of_many && mortal.contains(&character.name) {
            alike.entry((group, has_body)).or_default().push(character.name.clone());
        }
    }
    alike.into_values().filter(|alike| alike.len() > 1).collect()
}

/// The character without whom this cannot happen.
pub(super) fn man_of(happening: &Happening) -> Option<&Name> {
    match happening {
        Happening::Use { spot: Spot::Character(name), .. }
        | Happening::Look { at: Spot::Character(name), .. }
        | Happening::Enter { who: Who::Character(name), .. }
        | Happening::Arrived { who: name, .. }
        | Happening::Opened { by: Some(Who::Character(name)), .. } => Some(name),
        _ => None,
    }
}

impl Men {
    /// `readings`: what the mission's conditions ask.
    pub fn of<'a>(mission: &Drawn, readings: impl Iterator<Item = &'a Reading>) -> Men {
        let mut men = Men { mortal: BTreeSet::new(), alike: Vec::new(), unbrought: BTreeSet::new(), companies: Vec::new() };
        let mut sides: Vec<OfCompany> = Vec::new();
        for (group, of) in &mission.cast.groups {
            let mut characters = Vec::new();
            let mut is_all = true;
            for people in &of.people {
                let People::Character(character) = people else {
                    is_all = false;
                    continue;
                };
                characters.push(character.name.clone());
                if character.starts.as_ref().is_some_and(|start| !start.has_body) {
                    men.unbrought.insert(character.name.clone());
                }
            }
            let side = Company::Side(of.side.clone());
            let place = sides.iter().position(|one| one.company == side).unwrap_or_else(|| {
                sides.push(OfCompany { company: side, characters: Vec::new(), is_all: true });
                sides.len() - 1
            });
            sides[place].characters.extend(characters.iter().cloned());
            sides[place].is_all &= is_all;
            men.companies.push(OfCompany { company: Company::Group(group.clone()), characters, is_all });
        }
        men.companies.append(&mut sides);
        let rules: Vec<&Rule> = mission.every_rule().map(|(_, rule)| rule).collect();
        men.mortal.extend(men.asked_by(mission, readings, &rules));
        men.alike = alike(mission, &men.mortal);
        men
    }

    /// Those whose death, or whose not being there yet, these readings, these rules or a talk can go by; and those whom the
    /// mission does not outlive.
    pub fn asked_by<'a>(&self, mission: &Drawn, readings: impl Iterator<Item = &'a Reading>, rules: &[&Rule]) -> BTreeSet<Name> {
        let mut asked = BTreeSet::new();
        for reading in readings {
            self.follow_the_read(reading, &mut asked);
        }
        asked.extend(mission.talks.values().map(|talk| talk.with.clone()));
        for rule in rules {
            let Event::Happening(happening) = &rule.on else {
                continue;
            };
            asked.extend(man_of(happening).cloned());
            // Whose death a rule waits for can die.
            if let Happening::Killed(Who::Character(name)) = happening {
                asked.insert(name.clone());
            }
        }
        let needed = characters(mission).filter(|(_, character)| matches!(character.needed, Some(DeadEnd::Fail(_))));
        asked.extend(needed.map(|(_, character)| character.name.clone()));
        asked
    }

    fn follow_the_read(&self, reading: &Reading, asked: &mut BTreeSet<Name>) {
        match reading {
            Reading::Killed(Who::Character(name)) | Reading::Health(name) | Reading::Waiting(name) => {
                asked.insert(name.clone());
            }
            Reading::Killed(Who::Company(company)) | Reading::Alive(company) | Reading::Left(company) => {
                asked.extend(self.all_of(company).unwrap_or_default().iter().cloned());
            }
            Reading::Near(one, other) => {
                for whereabouts in [one, other] {
                    if let Whereabouts::At(Spot::Character(name)) = whereabouts {
                        asked.insert(name.clone());
                    }
                }
            }
            _ => {}
        }
    }

    /// The same dead, but of those whom nothing tells apart the first ones.
    pub fn as_one_of_the_alike(&self, dead: &BTreeSet<Name>) -> BTreeSet<Name> {
        let mut dead = dead.clone();
        for alike in &self.alike {
            let count = alike.iter().filter(|name| dead.remove(*name)).count();
            dead.extend(alike.iter().take(count).cloned());
        }
        dead
    }

    /// Whether another who is alike stands for this one: of those alike that are there, the first is the one to die.
    pub fn has_a_stand_in(&self, name: &Name, gone: Gone) -> bool {
        let of = self.alike.iter().find(|alike| alike.contains(name));
        of.is_some_and(|alike| alike.iter().take_while(|one| *one != name).any(|one| !gone.has(one)))
    }

    fn company(&self, company: &Company) -> Option<&OfCompany> {
        self.companies.iter().find(|one| one.company == *company)
    }

    /// Everybody of it, if it is of characters only.
    fn all_of(&self, company: &Company) -> Option<&[Name]> {
        let of = self.company(company)?;
        (of.is_all && !of.characters.is_empty()).then_some(of.characters.as_slice())
    }

    /// The characters who get a body with this order to bring.
    pub fn brought<'a>(&'a self, who: &'a Who) -> &'a [Name] {
        match who {
            Who::Character(name) => std::slice::from_ref(name),
            Who::Company(company) => self.company(company).map_or(&[], |of| &of.characters),
            Who::Humans => &[],
        }
    }

    /// What the reading says where the dead and the missing decide it; None: the world is free to say.
    pub fn known(&self, reading: &Reading, gone: Gone) -> Option<f64> {
        let flag = |yes: bool| f64::from(u8::from(yes));
        let count = |company: &Company, is: &dyn Fn(&Name) -> bool| {
            let characters = self.all_of(company)?.iter();
            Some(characters.filter(|name| is(name)).count() as f64)
        };
        match reading {
            Reading::Killed(Who::Character(name)) => Some(flag(gone.dead.contains(name))),
            Reading::Killed(Who::Company(company)) => count(company, &|name| gone.dead.contains(name)),
            Reading::Alive(company) => count(company, &|name| !gone.has(name)),
            // Those who are ordered and have not come yet count too.
            Reading::Left(company) => count(company, &|name| !gone.dead.contains(name)),
            Reading::Health(name) | Reading::Waiting(name) => gone.dead.contains(name).then_some(0.0),
            // Whatever is nowhere is endlessly far away.
            Reading::Near(one, other) => [one, other]
                .into_iter()
                .any(|whereabouts| matches!(whereabouts, Whereabouts::At(Spot::Character(name)) if gone.has(name)))
                .then_some(f64::INFINITY),
            _ => None,
        }
    }
}
