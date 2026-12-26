//! The grenades and the smoke the tracker follows: a throw's launch from its key ([`Launch`]), the worlds' grenade bodies told to the throws
//! ([`Pairing`]), and the clouds.

use mapdata::{Vec3, World};
use survarium::v026g::match_msgs::grenades::{GrenadeBody, Motion};

use super::{Blast, Place, PlaceState, Tracker};
use super::super::arc::{self, Flight, Grenade, Mesh};
use super::super::live_grenades::{LiveGrenade, Phase, ThrowCounts, Whose};
#[cfg(test)]
use super::super::side::{Crew, column};
use super::super::side::Side;
use super::super::smoke::{Cloud, CloudKey, Flown, MatchMs, SmokeCounts};

/// `count` made of the smokes `by` threw.
pub(super) fn count_smoke(places: &mut [PlaceState], by: Place, count: impl FnOnce(&mut SmokeCounts)) {
    if let Some(state) = places.get_mut(by) {
        count(&mut state.smokes);
    }
}

impl Tracker {
    /// The fragmentation grenades in the match now.
    #[cfg(test)]
    pub(crate) fn live_grenades(&self) -> &[LiveGrenade] {
        &self.grenades
    }

    /// What the throw keys came to so far.
    pub(crate) fn throw_counts(&self) -> ThrowCounts {
        self.throws
    }

    /// Notes the listing decisions from now on, or stops.
    pub(crate) fn note_listings(&mut self, on: bool) {
        self.listing_notes = on;
    }

    /// The fragmentation grenades `place` holds now in its kit in use, where its pockets are known ([`Throws::frags_left`]).
    pub(crate) fn frags_left(&self, place: Place) -> Option<u16> {
        self.places.get(place)?.throws.frags_left()
    }

    /// [smoke] The quick-use key that throws a smoke from `place`'s kit in use now ([`Throws::smoke_key`]).
    pub(crate) fn smoke_key(&self, place: Place) -> Option<u32> {
        self.places.get(place)?.throws.smoke_key()
    }

    /// The quick-use key that fires the artefact of `place`'s kit in use ([`Throws::artefact_key`]).
    pub(crate) fn artefact_key(&self, place: Place) -> Option<u32> {
        self.places.get(place)?.throws.artefact_key()
    }

    /// The grenade throw power (modifier 27's sum) of the kit `place` uses, where its pockets are known (else 0): its throws
    /// fly at `throw_power x max(0, 1 + this)` (`arc::Grenade::thrown_with`).
    pub(crate) fn throw_power(&self, place: Place) -> f32 {
        self.places.get(place).map_or(0.0, |state| state.throws.throw_power())
    }

    /// The smoke clouds in the match now, those still in the air included ([`super::smoke`]).
    #[cfg(test)]
    pub(crate) fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    /// What each place's smoke throw keys came to so far, with its side.
    pub(crate) fn smokes(&self) -> impl Iterator<Item = (Side, SmokeCounts)> {
        self.places.iter().map(|state| (state.side, state.smokes))
    }

    /// [`Self::smokes`] summed by the thrower's [`column`].
    #[cfg(test)]
    pub(crate) fn smoke_columns(&self) -> [SmokeCounts; Crew::MOST] {
        let mut all = [SmokeCounts::default(); Crew::MOST];
        for (side, counts) in self.smokes() {
            all[column(side)] += counts;
        }
        all
    }

    /// The launched grenades a trusted world made at `time` shows (`match_msgs::grenades`): a smoke's cloud is put where its
    /// grenade goes off (on the floor under it), in place of the arc's prediction.
    ///
    /// - **Which throw a body is** ([`Self::pair_body`]): the cloud already placed on it by its id; else the throw (a cloud
    ///   still on the arc, or a frag) whose blast is the body's within [`super::smoke::BLAST_MATCH_MS`]; else, for a body
    ///   no throw takes so, a human's cloud still on the arc whose grenade went off later by up to
    ///   [`super::smoke::LATE_BLAST_MS`] (his press). In each pass the best match goes first ([`Self::assign`]). The
    ///   world's blast is the press plus the fuse on the 50 ms grid (PROVEN, `match_msgs::grenades`), so a cloud paired
    ///   takes it as its pour time.
    /// - **Where** ([`Self::place_cloud`]): a body at rest ([`Motion::Resting`]) where it lies ([`Placed::Seen`]); a
    ///   moving one carried on to its blast ([`super::smoke::carried_on`], [`Placed::LastSeen`]). A later sighting wins,
    ///   but a moving one never moves a cloud a sighting at rest placed.
    /// - A cloud still on the arc with a body in its own or its late window this world, paired or not and whoever threw
    ///   it, is not proven absent ([`Flown::shown`]): a bot's blast came 150 ms late once in the live matches (1 of about
    ///   370 clouds with a grenade), and such a cloud stays on the arc as before rather than being dropped.
    ///
    /// One note for the first placing of each cloud, and for any later one that moves it
    /// [`super::smoke::BODY_NOTE_M`] or more.
    ///
    /// [`Placed::Seen`]: super::smoke::Placed::Seen
    /// [`Placed::LastSeen`]: super::smoke::Placed::LastSeen
    pub(crate) fn grenade_bodies(&mut self, bodies: &[GrenadeBody], world: Option<&World>, time: u32) {
        use super::super::smoke::Placed;
        self.bodies_read = true;
        let shown: Vec<CloudKey> = self
            .clouds
            .iter()
            .filter(|c| c.placed == Placed::Arc)
            .filter(|c| bodies.iter().any(|b| [Window::Own, Window::Late].iter().any(|w| w.takes(c.pours.0, b.blast.0))))
            .map(Cloud::key)
            .collect();
        for flown in self.flown.iter_mut().filter(|f| shown.contains(&f.key)) {
            flown.shown += 1;
        }
        // By id or in the blast's own window first, for every body: a late pairing never takes a cloud whose own body
        // this world shows too.
        let late = self.assign(bodies.iter().collect(), Window::Own, world, time);
        self.assign(late, Window::Late, world, time);
    }

    /// Pairs `bodies` with the clouds `window` takes them for ([`Self::pair_body`]), the best match first, each body and
    /// each cloud once, and places them ([`Self::place_cloud`]). Returns the bodies no throw in the window was for.
    fn assign<'b>(
        &mut self,
        bodies: Vec<&'b GrenadeBody>,
        window: Window,
        world: Option<&World>,
        time: u32,
    ) -> Vec<&'b GrenadeBody> {
        let mut offers: Vec<(f32, usize, usize)> = Vec::new();
        let mut none = Vec::new();
        for (b, body) in bodies.iter().enumerate() {
            match self.pair_body(body, window) {
                Pairing::Clouds(clouds) if clouds.is_empty() => none.push(*body),
                Pairing::Clouds(clouds) => offers.extend(clouds.into_iter().map(|(index, match_m)| (match_m, b, index))),
                Pairing::NotCloud => {}
            }
        }
        offers.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut bodies_taken, mut clouds_taken) = (Vec::new(), Vec::new());
        for (_, b, index) in offers {
            if bodies_taken.contains(&b) || clouds_taken.contains(&index) {
                continue;
            }
            bodies_taken.push(b);
            clouds_taken.push(index);
            self.place_cloud(index, bodies[b], world, time, window == Window::Late);
        }
        none
    }

    /// Whether a grenade going off at `blast` may be `cloud`'s by the late window: a human's cloud only (a bot's press is
    /// the server's own input, its blast on time).
    fn late_for(&self, cloud: &Cloud, blast: u32) -> bool {
        self.places.get(cloud.by).is_some_and(|state| !state.bot) && Window::Late.takes(cloud.pours.0, blast)
    }

    /// Which throws `body` may be ([`Self::grenade_bodies`]): the cloud already placed on it by its id; else the clouds
    /// still on the arc whose predicted blast `window` takes (by [`Window::Late`] a human's only), each with how well it
    /// matches, unless a frag may be it: a listed one whose predicted blast is within [`super::smoke::BLAST_MATCH_MS`],
    /// or a human's (listed, or spent within [`super::smoke::LATE_BLAST_MS`]) whose blast either window takes, in both
    /// passes (his frag goes off as late as his smoke; a bot's frag, like its smoke, on time):
    /// - a body at rest: by the clouds' predicted rests; a frag's predicted rest nearer than the nearest cloud's takes it;
    /// - a moving body: by the throw's path ([`Flown::path_m`]; a cloud with no launch record, by its rest); any such frag
    ///   takes it (a body in flight is between its thrower and its rest, and a frag thrown back along a smoke's line is
    ///   not told from it there; the drop waits, [`Flown::shown`]).
    fn pair_body(&self, body: &GrenadeBody, window: Window) -> Pairing {
        use super::super::smoke::Placed;
        let at = Vec3::from_array(body.place.0);
        let blast = body.blast.0;
        let by_id = self.clouds.iter().position(
            |c| matches!(c.placed, Placed::Seen { id, .. } | Placed::LastSeen { id, .. } if id == body.id),
        );
        if let Some(index) = by_id {
            return Pairing::Clouds(vec![(index, 0.0)]);
        }
        let frag_m = self
            .grenades
            .iter()
            .filter_map(|g| match g.phase {
                Phase::Flying { rest, .. } | Phase::InDeadHand { at: rest, .. } => {
                    Some((g.blast_at(), rest, g.whose == Whose::Human))
                }
                Phase::Pressed { .. } => None,
            })
            .chain(self.spent_frags.iter().map(|&(predicted, rest)| (predicted, rest, true)))
            .filter(|&(predicted, _, human)| {
                Window::Own.takes(predicted, blast) || (human && Window::Late.takes(predicted, blast))
            })
            .map(|(_, rest, _)| rest.distance_xz(at))
            .min_by(f32::total_cmp);
        let moving = matches!(body.motion, Motion::Moving(_));
        if moving && frag_m.is_some() {
            return Pairing::NotCloud;
        }
        let clouds: Vec<(usize, f32, f32)> = self
            .clouds
            .iter()
            .enumerate()
            .filter(|(_, c)| c.placed == Placed::Arc)
            .filter(|(_, c)| match window {
                Window::Own => window.takes(c.pours.0, blast),
                Window::Late => self.late_for(c, blast),
            })
            .map(|(index, c)| {
                let rest_m = c.centre.distance_xz(at);
                let path_m = self.flown.iter().find(|f| f.key == c.key()).map_or(rest_m, |f| f.path_m(c.centre, at));
                (index, if moving { path_m } else { rest_m }, rest_m)
            })
            .collect();
        let nearest_rest_m = clouds.iter().map(|c| c.2).min_by(f32::total_cmp);
        match (nearest_rest_m, frag_m) {
            (Some(rest_m), Some(frag_m)) if frag_m < rest_m => Pairing::NotCloud,
            (None, Some(_)) => Pairing::NotCloud,
            _ => Pairing::Clouds(clouds.into_iter().map(|(index, match_m, _)| (index, match_m)).collect()),
        }
    }

    /// Puts cloud `index` where `body`, as the world made at `time` shows it, goes off ([`Self::grenade_bodies`]), its
    /// blast the cloud's pour time; `late`: paired by a blast later than the predicted pour.
    fn place_cloud(&mut self, index: usize, body: &GrenadeBody, world: Option<&World>, time: u32, late: bool) {
        use super::super::smoke::{BODY_NOTE_M, Carried, Placed};
        let Some(cloud) = self.clouds.get_mut(index) else {
            return;
        };
        let seen = Vec3::from_array(body.place.0);
        let left_ms = body.blast.0.saturating_sub(time);
        let (rest, moving) = match body.motion {
            Motion::Resting => (seen, None),
            // A sighting at rest stands: the body was where it goes off.
            Motion::Moving(_) if matches!(cloud.placed, Placed::Seen { .. }) => return,
            Motion::Moving(velocity) => {
                let mesh = world.map(|world| &*world.sight);
                let (rest, carried) = super::super::smoke::carried_on(seen, Vec3::from_array(velocity.0), left_ms, mesh);
                (rest, Some((velocity.speed(), carried)))
            }
        };
        let floor = world.and_then(|world| super::super::smoke::floor_under(&world.sight, rest));
        let centre = floor.map_or(rest, |y| Vec3::new(rest.x, y, rest.z));
        let moved = cloud.centre.distance_xz(centre);
        let was = cloud.placed;
        let predicted = cloud.pours;
        let dm = (moved * 10.0).round() as u32;
        count_smoke(&mut self.places, cloud.by, |counts| {
            match (was, &moving) {
                // The arc's error, against the first sighting.
                (Placed::Arc, None) => {
                    counts.bodies_seen += 1;
                    counts.moved_dm += dm;
                }
                (Placed::Arc, Some(_)) => {
                    counts.last_seen += 1;
                    counts.last_seen_dm += dm;
                }
                (Placed::LastSeen { .. }, None) => counts.last_rested += 1,
                _ => {}
            }
            if late {
                counts.late_paired += 1;
            }
        });
        if was == Placed::Arc || moved >= BODY_NOTE_M {
            let from = match was {
                Placed::Mission => "the mission's point",
                Placed::Arc => "the arc's rest",
                Placed::DeadHand => "the dead thrower's body",
                Placed::Switch => "the dead thrower's body (Dead Man's Switch)",
                Placed::Seen { .. } | Placed::LastSeen { .. } => "its last sighting",
            };
            let paired = if late {
                format!(
                    "; paired by the body (blast {} ms after the predicted pour at {} ms)",
                    body.blast.0.saturating_sub(predicted.0),
                    predicted.0
                )
            } else {
                String::new()
            };
            let (id, by) = (body.id.0, cloud.by);
            self.notes.push(match moving {
                None => format!(
                    "smoke cloud by player {by} put on its grenade {id} at rest at ({:.1}, {:.1}, {:.1}) in the world at {time} ms: {moved:.1} m from {from}{paired}",
                    seen.x, seen.y, seen.z
                ),
                Some((speed, carried)) => format!(
                    "smoke cloud by player {by} put on its grenade {id} last seen moving at {speed:.1} m/s at ({:.1}, {:.1}, {:.1}) in the world at {time} ms, {left_ms} ms before its blast: {} ({:.1}, {:.1}, {:.1}), {moved:.1} m from {from}{paired}",
                    seen.x,
                    seen.y,
                    seen.z,
                    match carried {
                        Carried::AsSeen => "goes off there,",
                        Carried::Flown => "flown on to",
                    },
                    centre.x,
                    centre.y,
                    centre.z
                ),
            });
        }
        cloud.centre = centre;
        cloud.pours = MatchMs(body.blast.0);
        cloud.placed = match moving {
            None => Placed::Seen { world_ms: time, id: body.id },
            Some(_) => Placed::LastSeen { world_ms: time, id: body.id },
        };
    }

    /// [smoke.bodies] The launch record of `cloud`, launched at `launched` from the release point `from`: its body is
    /// looked for from the launch, a human's from [`super::smoke::LATE_BLAST_MS`] later (his press, and so his launch,
    /// can come that much after the server's).
    fn flown_of(&self, cloud: &Cloud, launched: MatchMs, from: Vec3) -> Flown {
        let human = self.places.get(cloud.by).is_some_and(|state| !state.bot);
        let body_from = if human { launched.plus(super::super::smoke::LATE_BLAST_MS) } else { launched };
        Flown { key: cloud.key(), launched, body_from, from, pours: cloud.pours, worlds: 0, shown: 0 }
    }

    /// [smoke.bodies] Drops each thrown cloud whose grenade no world of its flight showed, once its pour time comes
    /// ([`Flown::unseen`]): its thrower died between the press and the launch (the world that shows the death came after
    /// the launch's poll), or the game took no throw. In the 13 logged live matches 17 thrown clouds had no grenade in any
    /// world, each hiding for 26 s at 7.2-25.9 m from the thrower, behind 192 "lost to smoke" notes, while every real smoke
    /// grenade was seen; replayed through this rule, 15 of them are dropped, no real cloud is, and 2 stay as before (a
    /// body of another grenade in the window; worlds 2 s apart around a human's throw). Keeps the launch records of the
    /// clouds still on the arc only.
    fn drop_unseen(&mut self, now: MatchMs) {
        use super::super::smoke::Placed;
        let clouds = &self.clouds;
        self.flown
            .retain(|flown| clouds.iter().any(|c| c.key() == flown.key && c.placed == Placed::Arc));
        let bodies_read = self.bodies_read;
        let unseen: Vec<Flown> = self.flown.iter().filter(|f| f.unseen(now, bodies_read)).copied().collect();
        if unseen.is_empty() {
            return;
        }
        self.flown.retain(|flown| !flown.unseen(now, bodies_read));
        for flown in unseen {
            let Some(index) = self.clouds.iter().position(|c| c.key() == flown.key) else {
                continue;
            };
            let cloud = self.clouds.remove(index);
            count_smoke(&mut self.places, cloud.by, |counts| counts.no_grenade += 1);
            let thrower = match self.places.get(cloud.by).map(|state| state.alive) {
                Some(false) => match self.deaths.iter().rev().find(|death| death.place == cloud.by) {
                    Some(death) => format!("thrower dead since {} ms", death.time),
                    None => "thrower dead".to_string(),
                },
                _ => "thrower alive".to_string(),
            };
            self.notes.push(format!(
                "smoke cloud by player {} ({}) at ({:.1}, {:.1}, {:.1}) dropped at its blast at {} ms: no grenade in any world ({} worlds since the launch at {} ms; {thrower})",
                cloud.by, cloud.side, cloud.centre.x, cloud.centre.y, cloud.centre.z, cloud.pours.0, flown.worlds, flown.launched.0
            ));
        }
    }

    /// A cloud put in the match as if thrown (tests: a bench or a probe with no human thrower).
    #[cfg(test)]
    pub(crate) fn add_cloud(&mut self, cloud: Cloud) {
        self.clouds.push(cloud);
    }

    /// A frag listed as thrown (tests: a replay of a match's listings).
    #[cfg(test)]
    pub(crate) fn add_listed_frag(&mut self, grenade: LiveGrenade) {
        self.grenades.push(grenade);
    }

    /// A cloud put in the match as thrown at `launched` from the release point `from` (tests: its launch record,
    /// [`Flown`]).
    #[cfg(test)]
    pub(crate) fn add_thrown_cloud(&mut self, cloud: Cloud, launched: u32, from: Vec3) {
        let flown = self.flown_of(&cloud, MatchMs(launched), from);
        self.flown.push(flown);
        self.clouds.push(cloud);
    }

    /// The clouds, to change one (tests).
    #[cfg(test)]
    pub(crate) fn clouds_mut_for_test(&mut self) -> &mut [Cloud] {
        &mut self.clouds
    }

    /// The grenades due to leave the hand at `clock` (the client's launch, [`arc::launch_at`] of the press and the
    /// release seen) get their landing: the arc model from the thrower's body as reckoned now, from his release point,
    /// over the map's bullet mesh (`arc::Flight::landing`); entries past their blast go. With no map, or the key still
    /// held, a grenade stays pressed.
    pub(crate) fn launch_grenades(&mut self, clock: u32, world: Option<&World>) {
        let grenades = std::mem::take(&mut self.grenades);
        let mut kept = Vec::with_capacity(grenades.len());
        self.spent_frags
            .retain(|&(blast, _)| clock <= blast.saturating_add(super::super::smoke::LATE_BLAST_MS));
        for mut grenade in grenades {
            if !grenade.live_at(clock) {
                self.went_off(&grenade);
                if let Phase::Flying { rest, .. } | Phase::InDeadHand { at: rest, .. } = grenade.phase
                    && grenade.whose == Whose::Human
                    && clock <= grenade.blast_at().saturating_add(super::super::smoke::LATE_BLAST_MS)
                {
                    self.spent_frags.push((grenade.blast_at(), rest));
                }
                continue;
            }
            // A thrower dead with the grenade still in his hand: it goes off there ([`Phase::InDeadHand`]).
            if matches!(grenade.phase, Phase::Pressed { .. }) && !self.places.get(grenade.by).is_some_and(|s| s.lives_since(grenade.press)) {
                self.throws.died_throwing += 1;
                if let Some(at) = self.fell_at(grenade.by) {
                    grenade.phase = Phase::InDeadHand { died: clock, at };
                    kept.push(grenade);
                }
                continue;
            }
            let throw_mod = self.places.get(grenade.by).map_or(0.0, |s| s.throws.throw_time_modifier());
            if let Phase::Pressed { release: Some(release), .. } = grenade.phase
                && let launched = arc::launch_at_with(grenade.press, release, throw_mod)
                && clock >= launched
                && let Some(world) = world
            {
                match self.launch_of(grenade.by, grenade.grenade, launched - grenade.press, world) {
                    Launch::Dead => {
                        self.throws.died_throwing += 1;
                        if let Some(at) = self.fell_at(grenade.by) {
                            grenade.phase = Phase::InDeadHand { died: clock, at };
                            kept.push(grenade);
                        }
                        continue;
                    }
                    Launch::Airburst { t, at, .. } => {
                        log::debug!(
                            "airburst frag by player {} ({}) at ({:.1}, {:.1}, {:.1}) after {:.2} s flight",
                            grenade.by, grenade.side, at.x, at.y, at.z, t
                        );
                        grenade.phase = Phase::Flying {
                            launched,
                            lands: launched + (t * 1000.0).round() as u32,
                            rest: at,
                        };
                        self.throws.launched += 1;
                    }
                    Launch::Lands { landing, .. } => {
                        grenade.phase = Phase::Flying {
                            launched,
                            lands: launched + (landing.contact.t * 1000.0) as u32,
                            rest: landing.rest,
                        };
                        self.throws.launched += 1;
                    }
                }
            }
            kept.push(grenade);
        }
        self.grenades = kept;
        self.launch_smoke(clock, world);
    }

    /// The smoke grenades due to leave the hand at `clock` become clouds where the arc puts them to rest (as a
    /// frag's landing, with the smoke's throw speed), or at the thrower's feet when cooked in hand until fuse
    /// expiry; clouds past their end go. With no map a released smoke not yet past its fuse stays in the hand.
    /// A listed frag has gone off: where it lay, or else where its thrower has it in his hand. One that the server assumes and no
    /// game throws is nothing.
    fn went_off(&mut self, grenade: &LiveGrenade) {
        let at = match grenade.phase {
            Phase::Flying { rest, .. } | Phase::InDeadHand { at: rest, .. } => Some(rest),
            Phase::Pressed { .. } => self.last_feet(grenade.by),
        };
        if let Some(at) = at.filter(|_| grenade.whose != Whose::Assumed) {
            self.goes_off(Blast { at, time: grenade.blast_at(), by: Some(grenade.by) });
        }
    }

    /// Something has gone off.
    pub(crate) fn goes_off(&mut self, blast: Blast) {
        self.blasts.push(blast);
    }

    fn launch_smoke(&mut self, clock: u32, world: Option<&World>) {
        let now = MatchMs(clock);
        self.clouds.retain(|cloud| cloud.live_at(now));
        self.drop_unseen(now);
        let throws = std::mem::take(&mut self.smoke_throws);
        let mut kept = Vec::with_capacity(throws.len());
        for throw in throws {
            let pours = throw.press.plus(throw.grenade.cloud.fuse_ms);
            let throw_mod = self.places.get(throw.by).map_or(0.0, |s| s.throws.throw_time_modifier());
            let launch = throw
                .release
                .map(|release| arc::launch_at_with(throw.press.0, release.0, throw_mod))
                .filter(|&launch| launch < pours.0);
            // A thrower dead with the pin out: the smoke goes off in his hand ([`super::smoke::Placed::DeadHand`]).
            if !self.places.get(throw.by).is_some_and(|s| s.lives_since(throw.press.0)) {
                match self.fell_at(throw.by) {
                    Some(at) => {
                        let mut cloud =
                            throw.cloud_at(at, |rest| world.and_then(|world| super::super::smoke::floor_under(&world.sight, rest)));
                        cloud.placed = super::super::smoke::Placed::DeadHand;
                        if cloud.live_at(now) {
                            self.notes.push(format!(
                                "smoke cloud by player {} ({}) in his dead hand at ({:.1}, {:.1}, {:.1}), pours at {} ms",
                                cloud.by, cloud.side, cloud.centre.x, cloud.centre.y, cloud.centre.z, cloud.pours.0
                            ));
                            self.clouds.push(cloud);
                            count_smoke(&mut self.places, throw.by, |counts| {
                                counts.clouds += 1;
                                counts.dead_hand += 1;
                            });
                        }
                    }
                    None => count_smoke(&mut self.places, throw.by, |counts| counts.dropped += 1),
                }
                continue;
            }
            // Cooked in hand until fuse expiry (never released, or released too late to launch before the fuse ends).
            if launch.is_none() && now >= pours {
                match self.last_feet(throw.by) {
                    Some(at) => {
                        let cloud =
                            throw.cloud_at(at, |rest| world.and_then(|world| super::super::smoke::floor_under(&world.sight, rest)));
                        if cloud.live_at(now) {
                            let c = cloud.centre;
                            log::debug!(
                                "hand-cooked smoke cloud by player {} ({}) at ({:.1}, {:.1}, {:.1}), pours at {} ms",
                                cloud.by, cloud.side, c.x, c.y, c.z, cloud.pours.0
                            );
                            self.notes.push(format!(
                                "smoke cloud by player {} ({}) cooked in hand at ({:.1}, {:.1}, {:.1}), pours at {} ms, gone at {} ms",
                                cloud.by, cloud.side, c.x, c.y, c.z, cloud.pours.0, cloud.ends().0
                            ));
                            self.clouds.push(cloud);
                            count_smoke(&mut self.places, throw.by, |counts| counts.clouds += 1);
                        }
                    }
                    None => count_smoke(&mut self.places, throw.by, |counts| counts.dropped += 1),
                }
                continue;
            }
            let (Some(world), Some(launch)) = (world, launch.filter(|&launch| clock >= launch)) else {
                kept.push(throw);
                continue;
            };
            let launched = MatchMs(launch);
            match self.launch_of(throw.by, throw.grenade.flight, launch - throw.press.0, world) {
                Launch::Lands { from, landing } => {
                    // The floor under the rest: straight down the bullet mesh from just over it.
                    let cloud = throw.cloud_at(landing.rest, |rest| super::super::smoke::floor_under(&world.sight, rest));
                    if cloud.live_at(now) {
                        let c = cloud.centre;
                        self.notes.push(format!(
                            "smoke cloud by player {} ({}) at ({:.1}, {:.1}, {:.1}), pours at {} ms, gone at {} ms",
                            cloud.by,
                            cloud.side,
                            c.x,
                            c.y,
                            c.z,
                            cloud.pours.0,
                            cloud.ends().0
                        ));
                        let flown = self.flown_of(&cloud, launched, from);
                        self.flown.push(flown);
                        self.clouds.push(cloud);
                        count_smoke(&mut self.places, throw.by, |counts| counts.clouds += 1);
                    }
                }
                Launch::Airburst { from, t, at } => {
                    let cloud = throw.cloud_at(at, |rest| super::super::smoke::floor_under(&world.sight, rest));
                    if cloud.live_at(now) {
                        let c = cloud.centre;
                        log::debug!(
                            "airburst smoke cloud by player {} ({}) at ({:.1}, {:.1}, {:.1}) after {:.2} s flight, pours at {} ms",
                            cloud.by, cloud.side, c.x, c.y, c.z, t, cloud.pours.0
                        );
                        self.notes.push(format!(
                            "smoke cloud by player {} ({}) airburst at ({:.1}, {:.1}, {:.1}), pours at {} ms, gone at {} ms",
                            cloud.by, cloud.side, c.x, c.y, c.z, cloud.pours.0, cloud.ends().0
                        ));
                        let flown = self.flown_of(&cloud, launched, from);
                        self.flown.push(flown);
                        self.clouds.push(cloud);
                        count_smoke(&mut self.places, throw.by, |counts| counts.clouds += 1);
                    }
                }
                Launch::Dead => count_smoke(&mut self.places, throw.by, |counts| counts.dropped += 1),
            }
        }
        self.smoke_throws = kept;
    }

    /// Where `by` fell, who died since his press ([`PlaceState::lives_since`]), alive again or not.
    fn fell_at(&self, by: Place) -> Option<Vec3> {
        self.places.get(by).and_then(|state| state.fallen()).map(|(_, feet)| feet)
    }

    /// Where `by`'s body was last placed: its reckoning while alive, where it fell once dead (the body's `last_alive`).
    fn last_feet(&self, by: Place) -> Option<Vec3> {
        self.places.get(by).and_then(|state| state.body.last_alive()).map(|(_, feet)| feet)
    }

    /// Where a grenade `grenade` let go by `by` lands, from its thrower's body now: from his release point, with the
    /// fuse left after a launch `launch_ms` after the press. When the fuse expires in the air before touching geometry,
    /// resolves the mid-air detonation point at `max_s.max(0.0)`.
    fn launch_of(&self, by: Place, grenade: Grenade, launch_ms: u32, world: &World) -> Launch {
        let Some(state) = self.places.get(by).filter(|state| state.alive) else {
            return Launch::Dead;
        };
        let Some(e) = state.body.estimate().copied() else {
            return Launch::Dead;
        };
        let pitch = e.view_pitch();
        let crouched = state.body.is_crouched(&e, e.keys, Some(&world.grid));
        let thrower = arc::Thrower { feet: e.feet, crouched, launch_ms };
        let flight = Flight::thrown_by(grenade, &thrower, e.yaw, pitch);
        let from = flight.start;
        match flight.landing(&Mesh(&world.sight)) {
            Some(landing) => Launch::Lands { from, landing },
            None => {
                let t = flight.max_s.max(0.0);
                Launch::Airburst { from, t, at: flight.position_at(t) }
            }
        }
    }
}

/// What a grenade's launch came to.
enum Launch {
    /// The thrower is dead or not placed: nothing was thrown.
    Dead,
    /// The throw touches ground within the flight's time; `from`: the release point.
    Lands { from: Vec3, landing: arc::Landing },
    /// The fuse expires in the air before touching geometry (cooked airburst or high throw).
    Airburst { from: Vec3, t: f32, at: Vec3 },
}

/// [smoke.bodies] Which throws a world's grenade body may be ([`Tracker::pair_body`]).
#[derive(Clone, Debug, PartialEq)]
enum Pairing {
    /// The clouds of the tracker's at these indexes, each with how far the body is from what it is matched by, metres;
    /// none: no throw's in the window asked.
    Clouds(Vec<(usize, f32)>),
    /// A frag's, or not told from one: it moves no cloud.
    NotCloud,
}

/// [smoke.bodies] Which world's blasts may be a throw's ([`Tracker::pair_body`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Window {
    /// Its predicted blast within [`super::smoke::BLAST_MATCH_MS`].
    Own,
    /// Later than that by up to [`super::smoke::LATE_BLAST_MS`] (a human's press).
    Late,
}

impl Window {
    /// Whether a world's blast at `blast` is in this window of a predicted blast at `predicted`.
    fn takes(self, predicted: u32, blast: u32) -> bool {
        use super::super::smoke::{BLAST_MATCH_MS, LATE_BLAST_MS};
        match self {
            Self::Own => predicted.abs_diff(blast) <= BLAST_MATCH_MS,
            Self::Late => {
                blast > predicted.saturating_add(BLAST_MATCH_MS) && blast <= predicted.saturating_add(LATE_BLAST_MS)
            }
        }
    }
}
