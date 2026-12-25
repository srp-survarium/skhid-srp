//! Ambushes: something can spring each, it is fair, and what the story says of it is meant for it. These rules look
//! at the compiled mission, for they go by its map and by what its rules and remarks are.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::ambush::Ambush;
use mission::condition::{Comparison, Condition, Quantity, Reading};
use mission::story::{Deed, Event, Fires, Happening, Order, Step};
use mission::{Company, Mission, Name, Who};

use super::Breach;
use crate::files::{FileFault, Sources};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AmbushSlip {
    /// Its spring line names nothing, and no step springs it.
    NothingSprings,
    /// The order to lie in wait in it is given to others than its group.
    OthersLie { group: Name },
    /// It says where to fall back, and not when.
    NeverFallsBack,
    /// Nothing warns of it.
    NoTell,
    /// The remark that warns of it does not say where it is made.
    TellNowhere(Name),
    TellInKillArea(Name),
    /// The only remark that warns of it may have been made before the men lie in wait.
    TellUsedUp(Name),
    /// Who takes the thing there is inside the area already, so the remark never comes.
    TellWhereThingLies { remark: Name, thing: Name },
}

pub(super) fn faults(sources: &Sources, mission: &Mission) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for (file, line) in sources.lines_of("encounters", "ambush") {
        let name: Name = line.one("id");
        let slips = slips(mission, &name, &mission.ambushes[&name]).into_iter();
        faults.extend(slips.map(|slip| file.fault(line.node.line, Breach::Ambush(slip))));
    }
    faults
}

fn slips(mission: &Mission, name: &Name, ambush: &Ambush) -> Vec<AmbushSlip> {
    let mut slips = Vec::new();
    let mut is_sprung_by_a_step = false;
    mission.every_step(|step| {
        is_sprung_by_a_step |= matches!(step, Step::Deed(Deed::Spring(of)) if of == name);
        if let Some(group) = ordered_to_lie(step, name)
            && group != ambush.group
        {
            slips.push(AmbushSlip::OthersLie { group });
        }
    });
    if ambush.spring.carrier_of.is_none() && !is_sprung_by_a_step {
        slips.push(AmbushSlip::NothingSprings);
    }
    if ambush.withdraw.as_ref().is_some_and(|then| then.after.is_none() && then.dead.is_none()) {
        slips.push(AmbushSlip::NeverFallsBack);
    }
    slips.extend(of_tells(mission, name, ambush));
    slips
}

/// Whom this step orders to lie in wait in the ambush `name`, if it orders anybody: a group, or a man or a side by
/// its own name.
fn ordered_to_lie(step: &Step, name: &Name) -> Option<Name> {
    let (who, order) = match step {
        Step::Deed(Deed::Order { who, order }) => (who.clone(), order),
        Step::Deed(Deed::Wave { group, order: Some(order), .. }) => {
            (Who::Company(Company::Group(group.clone())), order)
        }
        _ => return None,
    };
    if !matches!(order, Order::Ambush(of) if of == name) {
        return None;
    }
    match who {
        Who::Character(one) => Some(one),
        Who::Company(Company::Group(one) | Company::Side(one)) => Some(one),
        Who::Humans => None,
    }
}

fn of_tells(mission: &Mission, name: &Name, ambush: &Ambush) -> Vec<AmbushSlip> {
    if ambush.tells.is_empty() {
        return vec![AmbushSlip::NoTell];
    }
    let mut slips = Vec::new();
    for tell in &ambush.tells {
        let remark = &mission.remarks[tell];
        let Event::Happening(Happening::Enter { area, .. }) = &remark.on else {
            slips.push(AmbushSlip::TellNowhere(tell.clone()));
            continue;
        };
        let point = |point: &Name| mission.map.points[point].position;
        let meets = |one: &Name, other: &Name| mission.map.areas[one].meets(&mission.map.areas[other], point);
        let (tell_areas, kill_areas) = (drawn_as(mission, area), drawn_as(mission, &ambush.kill));
        if tell_areas.iter().any(|one| kill_areas.iter().any(|other| meets(one, other))) {
            slips.push(AmbushSlip::TellInKillArea(tell.clone()));
        }
        if let Some(thing) = &ambush.spring.carrier_of {
            let lies = mission.carried[thing].at.iter().flat_map(|at| drawn_as(mission, at));
            let holds = |at: &Name| tell_areas.iter().any(|area| mission.map.is_inside(area, point(at)));
            if lies.into_iter().any(holds) {
                let (remark, thing) = (tell.clone(), thing.clone());
                slips.push(AmbushSlip::TellWhereThingLies { remark, thing });
            }
        }
    }
    if let [only] = &ambush.tells[..]
        && is_used_up(mission, name, ambush, only)
    {
        slips.push(AmbushSlip::TellUsedUp(only.clone()));
    }
    slips
}

/// The names of the map that this name can stand for: itself, or what the variants draw an alias as.
fn drawn_as<'a>(mission: &'a Mission, name: &'a Name) -> Vec<&'a Name> {
    let options = mission.head.variants.iter().flat_map(|variant| &variant.options);
    let aliases = options.flat_map(|option| &option.aliases);
    let drawn: Vec<&Name> = aliases.filter(|alias| alias.name == *name).map(|alias| &alias.names).collect();
    if drawn.is_empty() { vec![name] } else { drawn }
}

/// A remark that is made once can be gone before the men lie in wait, unless it asks, besides the variant, for one of
/// the two things that say they do: that men of the group are alive, or that the thing is carried whose taking lays
/// the ambush.
fn is_used_up(mission: &Mission, name: &Name, ambush: &Ambush, tell: &Name) -> bool {
    let remark = &mission.remarks[tell];
    if matches!(remark.fires, Fires::Again(_)) {
        return false;
    }
    let parts = match &remark.only_if {
        Some(Condition::All(parts)) => parts.iter().collect(),
        only => Vec::from_iter(only),
    };
    let is_variant = |part: &&Condition| matches!(part, Condition::Drawn { .. });
    let others: Vec<&Condition> = parts.into_iter().filter(|part| !is_variant(part)).collect();
    let [only] = others[..] else {
        return true;
    };
    !says_they_lie(mission, name, ambush, only)
}

fn says_they_lie(mission: &Mission, name: &Name, ambush: &Ambush, condition: &Condition) -> bool {
    let Condition::Numbers { left: Quantity::Reading(reading), is, right: Quantity::Number(number) } = condition else {
        return false;
    };
    match reading {
        Reading::Alive(Company::Group(group)) => {
            *group == ambush.group && *is == Comparison::AtLeast && *number == 1.0
        }
        Reading::Carried(thing) => *is == Comparison::Equal && *number == 1.0 && is_laid_by_taking(mission, name, thing),
        _ => false,
    }
}

/// Whether a rule on the taking of the thing orders the ambush.
fn is_laid_by_taking(mission: &Mission, name: &Name, thing: &Name) -> bool {
    let mut rules = mission.rules().filter(|rule| {
        matches!(&rule.on, Event::Happening(Happening::Taken { thing: taken, .. }) if taken == thing)
    });
    rules.any(|rule| {
        let mut lays = false;
        Step::walk(&rule.steps, &mut |step| lays |= ordered_to_lie(step, name).is_some());
        lays
    })
}

impl fmt::Display for AmbushSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AmbushSlip::NothingSprings => f.write_str(
                "nothing springs it but its men being found: give its spring line carrier-of=, or a rule the step 'spring'",
            ),
            AmbushSlip::OthersLie { group } => {
                write!(f, "'{group}' is ordered to lie in wait in it, and only its group= does")
            }
            AmbushSlip::NeverFallsBack => f.write_str("its 'then' line says where to and not when: after= or dead="),
            AmbushSlip::NoTell => f.write_str("an ambush is fair: it needs a 'tell' that warns the players"),
            AmbushSlip::TellNowhere(remark) => write!(
                f,
                "the remark '{remark}' warns of it, so it is made as the players come to a place: on enter="
            ),
            AmbushSlip::TellInKillArea(remark) => write!(
                f,
                "the remark '{remark}' warns too late: its area reaches into the killing area"
            ),
            AmbushSlip::TellUsedUp(remark) => write!(
                f,
                "the remark '{remark}' can be used up before its men lie in wait: if= asks alive(its group) >= 1, or carried(the thing whose taking lays it) == 1, and besides them only the variant"
            ),
            AmbushSlip::TellWhereThingLies { remark, thing } => write!(
                f,
                "the remark '{remark}' is made where '{thing}' can lie: who takes it there is inside already"
            ),
        }
    }
}
