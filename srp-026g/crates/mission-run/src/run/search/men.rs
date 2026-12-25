//! The characters of a mission, as far as the search follows them: who can die, who has no body yet, and what a
//! condition reads of them.

use std::collections::BTreeSet;

use mission::cast::People;
use mission::condition::Reading;
use mission::story::{Event, Happening};
use mission::{Company, DeadEnd, Drawn, Name, Spot, Whereabouts, Who};

pub(super) struct Men {
    /// Those whose death can change the story.
    pub mortal: BTreeSet<Name>,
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
        let mut men = Men { mortal: BTreeSet::new(), unbrought: BTreeSet::new(), companies: Vec::new() };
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
                if matches!(character.needed, Some(DeadEnd::Fail(_))) {
                    men.mortal.insert(character.name.clone());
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
        for reading in readings {
            men.follow_the_read(reading);
        }
        men.mortal.extend(mission.talks.values().map(|talk| talk.with.clone()));
        for (_, rule) in mission.every_rule() {
            let Event::Happening(happening) = &rule.on else {
                continue;
            };
            men.mortal.extend(man_of(happening).cloned());
            // Whose death a rule waits for can die.
            if let Happening::Killed(Who::Character(name)) = happening {
                men.mortal.insert(name.clone());
            }
        }
        men
    }

    fn follow_the_read(&mut self, reading: &Reading) {
        match reading {
            Reading::Killed(Who::Character(name)) | Reading::Health(name) | Reading::Waiting(name) => {
                self.mortal.insert(name.clone());
            }
            Reading::Killed(Who::Company(company)) | Reading::Alive(company) | Reading::Left(company) => {
                let characters = self.all_of(company).map(<[Name]>::to_vec).unwrap_or_default();
                self.mortal.extend(characters);
            }
            Reading::Near(one, other) => {
                for whereabouts in [one, other] {
                    if let Whereabouts::At(Spot::Character(name)) = whereabouts {
                        self.mortal.insert(name.clone());
                    }
                }
            }
            _ => {}
        }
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
