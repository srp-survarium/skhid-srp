//! Those who return for the dead of another group: they have somewhere to come in and a post to go to, and they are no
//! more than can be missed. These rules look at the compiled mission, for they go by its map.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;

use mission::cast::{Group, People, Returns, Routine};
use mission::map::PostPlace;
use mission::{Mission, Name, men_of_line};

use super::Breach;
use crate::files::{FileFault, Sources};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReturnSlip {
    /// The group lives at no site, so who returns to it has nowhere to go.
    NoSite,
    /// It returns for its own dead.
    OfItself,
    /// More can come than the group has who could die.
    TooMany { of: Name, most: i64, men: i64 },
    /// No point is named and the site has no entry.
    NoWayIn { site: Name },
    /// The site has fewer posts than men who live there and men who return there.
    NoFreePost { site: Name, posts: i64, men: i64 },
}

pub(super) fn faults(sources: &Sources, mission: &Mission) -> Vec<FileFault> {
    let at_most = at_the_start(mission);
    let mut faults = Vec::new();
    for (file, line) in sources.groups() {
        let name: Name = line.one("id");
        let group = &mission.cast.groups[&name];
        for (returns, written) in group.returns.iter().zip(line.block().all("returns")) {
            let slips = slips(mission, &at_most, &name, group, returns).into_iter();
            faults.extend(slips.map(|slip| file.fault(written.node.line, Breach::Return(slip))));
        }
    }
    faults
}

fn slips(mission: &Mission, at_most: &BTreeMap<&Name, i64>, name: &Name, group: &Group, returns: &Returns) -> Vec<ReturnSlip> {
    let players = most_players(mission);
    let mut slips = Vec::new();
    if returns.of == *name {
        slips.push(ReturnSlip::OfItself);
    }
    // A template group's men come by waves, and how many have come by some time nothing here says.
    let of = &mission.cast.groups[&returns.of];
    let (seats, men) = (returns.seats(players), at_most[&returns.of]);
    if of.mix.is_empty() && seats > men {
        slips.push(ReturnSlip::TooMany { of: returns.of.clone(), most: seats, men });
    }
    let Some(Routine::Site(site)) = &group.life else {
        slips.push(ReturnSlip::NoSite);
        return slips;
    };
    let its = &mission.map.sites[site];
    if returns.from.is_empty() && its.entries.is_empty() {
        slips.push(ReturnSlip::NoWayIn { site: site.clone() });
    }
    let posts = its.manned_while_calm().filter(|post| post.place != PostPlace::Inside).count() as i64;
    let living_there = mission.cast.groups.iter().filter(|(_, group)| group.life == Some(Routine::Site(site.clone())));
    let men = living_there.map(|(name, group)| at_most[name] + group.returns.iter().map(|returns| returns.seats(players)).sum::<i64>()).sum();
    if men > posts {
        slips.push(ReturnSlip::NoFreePost { site: site.clone(), posts, men });
    }
    slips
}

fn most_players(mission: &Mission) -> u8 {
    u8::try_from(mission.head.humans.most).unwrap_or(u8::MAX)
}

/// How many men each group has as the largest match begins.
fn at_the_start(mission: &Mission) -> BTreeMap<&Name, i64> {
    let players = most_players(mission);
    let factors = mission.head.difficulties.iter().map(|level| mission.shared.difficulties[level].count);
    let factor = factors.fold(0.0, f64::max);
    let foes = mission.cast.foes();
    let of_group = |group: &Group| {
        let factor = if foes.contains(&group.side) { factor } else { 1.0 };
        let men = group.people.iter().map(|people| match people {
            People::Character(character) => i64::from(character.starts.as_ref().is_none_or(|start| start.has_body)),
            People::Unnamed { count, per_player, .. } => men_of_line(*count, *per_player, players, factor),
            People::Wave { .. } => 0,
        });
        men.sum()
    };
    mission.cast.groups.iter().map(|(name, group)| (name, of_group(group))).collect()
}

impl fmt::Display for ReturnSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReturnSlip::NoSite => f.write_str("who returns goes to a post of the group's site, and this group lives at none"),
            ReturnSlip::OfItself => f.write_str("a group's own dead do not return to it: 'of' names another group"),
            ReturnSlip::TooMany { of, most, men } => {
                write!(f, "up to {most} can return, and '{of}' has {men} men who could die: 'most' is that many at the most")
            }
            ReturnSlip::NoWayIn { site } => {
                write!(f, "nobody can come in: this line has no 'from', and the site '{site}' has no entry")
            }
            ReturnSlip::NoFreePost { site, posts, men } => write!(
                f,
                "the site '{site}' has {posts} posts for calm men and {men} who live there or return there: whoever returns would find none free"
            ),
        }
    }
}
