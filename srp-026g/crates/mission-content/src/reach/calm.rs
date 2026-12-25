//! The routes that men walk calmly, by day: patrols, and the rounds of a post. A calm man climbs no stairs and takes no steep bank, and
//! between two places where he stands there has to be room for a calm walk.

use std::collections::BTreeSet;

use mission::Name;

use super::legs::{Leg, legs, place};
use super::{Floors, Gait, Unreached, lines, metres_of};
use crate::files::{FileFault, Sources};

/// A calm walk is its setting-off, whole steps and its stopping: nearer than this he does not go calmly from one stand to the next,
/// metres.
const SHORTEST_M: f64 = 5.7;

pub(super) fn faults(sources: &Sources, floors: &dyn Floors) -> Vec<FileFault> {
    let calm = routes(sources);
    let waits = waits(sources);
    let mut told = BTreeSet::new();
    let mut faults = Vec::new();
    for Leg { file, line, route, from, to } in legs(sources) {
        // Both ways along a leg are one fault.
        let ends = [from.clone().min(to.clone()), from.clone().max(to.clone())];
        if !calm.contains(&route) || told.contains(&ends) {
            continue;
        }
        let [starts, stops] = [&from, &to].map(|point| place(sources, point));
        let both_wait = [&from, &to].iter().all(|&point| waits.contains(&(route.clone(), point.clone())));
        let slip = match floors.way(starts, stops, Gait::Calm, &[]) {
            // A leg that nobody walks at all is told as such, and is not asked twice where there is a calm way.
            None if floors.on_foot(starts, stops).is_none() => continue,
            None => Unreached::NoCalmWay { from, to },
            Some(way) if both_wait && metres_of(&way) < SHORTEST_M => {
                Unreached::ShortCalmLeg { from, to, metres: metres_of(&way), least: SHORTEST_M }
            }
            Some(_) => continue,
        };
        told.insert(ends);
        faults.push(file.fault(line, slip));
    }
    faults
}

/// The routes of the patrols and of the posts that walk.
fn routes(sources: &Sources) -> BTreeSet<Name> {
    let patrols = sources.groups().filter_map(|(_, group)| group.block().at_most_once("life")?.block().at_most_once("patrol"));
    let posts = lines(sources, "sites", "site").flat_map(|(_, site)| site.block().all("post"));
    let patrols = patrols.map(|patrol| patrol.one::<Vec<Name>>("route"));
    let posts = posts.filter_map(|post| post.at_most_one::<Vec<Name>>("route"));
    patrols.chain(posts).flatten().collect()
}

/// The points at which a route has its walker wait, each with the route.
fn waits(sources: &Sources) -> BTreeSet<(Name, Name)> {
    let routes = lines(sources, "routes", "route");
    let stops = routes.flat_map(|(_, route)| {
        let id: Name = route.one("id");
        let stops = route.block().deep().into_iter().filter(|line| line.word() == "stop" && line.has("wait"));
        stops.map(move |stop| (id.clone(), stop.one("at")))
    });
    stops.collect()
}
