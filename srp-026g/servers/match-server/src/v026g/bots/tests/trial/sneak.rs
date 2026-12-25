//! How a test player goes past the enemies unseen: by a way that shows him to them from as far off as the map allows, crouched, from one
//! place out of their sight to the next. Into the open he goes when the reckoning says that nobody would notice him, the one that tells the
//! quiet guide when to say "now" (`foresight::passage`).

use std::cell::RefCell;
use std::collections::HashMap;

use mission::words::Alert;

use super::super::aimpoint::{PartsLook, look_parts};
use super::super::alert::Gap;
use super::super::encode::Decision;
use super::super::foresight::Ground;
use super::super::foresight::men::{STEP_MS, Stand};
use super::super::foresight::passage::Will;
use super::super::kin::wrap;
use super::super::sense::Senses;
use super::super::smoke::Veil;
use super::super::tuning::Parts;
use super::super::view::PlaceView;
use super::acted::Acted;
use super::player::Now;
use super::walk::{THERE_M, Walks, Way};
use super::*;

/// He is in the open where a man this near could see him, metres. The first that leaves a way is taken.
const OPEN_M: [f32; 6] = [80.0, 60.0, 45.0, 30.0, 20.0, 10.0];
/// Never nearer to a man, metres, where there is room.
const OFF_M: f32 = 3.0;
/// He crouches as soon as a man is this near, metres.
const CROUCHES_M: f32 = 60.0;
/// So long he waits for a gap before he takes that there is none, ms.
const WAITS_MS: u32 = 120_000;
/// He asks again after so long, ms.
const ASKS_MS: u32 = 500;
/// The men's duties are run ahead so many steps, 40 s: what they may see by then he keeps out of.
const AHEAD_STEPS: usize = (40_000 / STEP_MS) as usize;

pub(super) struct Sneak {
    place: Place,
    /// How alert each enemy was when he began, by place.
    before: Vec<(Place, Alert)>,
    /// Up to the next place out of sight, and the floors after it.
    way: Way,
    rest: Vec<NodeId>,
    waits: Option<Waits>,
    ground: Ground,
}

/// He is out of sight, and before him lies the open.
struct Waits {
    since: u32,
    asked: u32,
}

impl Sneak {
    /// None: no way leads there at all.
    pub(super) fn begins(tick: u32, place: Place, sees: &Acted, from: NodeId, to: NodeId) -> Option<Self> {
        let grid = &sees.game.world.grid;
        let watch = Watch::of(place, sees, Asked::WhoStand)?;
        let men: Vec<Vec3> = sees.enemies_of(place).iter().map(|man| man.feet).collect();
        let leaves_room = |floor| men.iter().all(|man| man.distance_xz(grid.position(floor)) >= OFF_M);
        let floors = OPEN_M.into_iter().find_map(|open_m| {
            let floors = Walks::from(grid, from, Some(to), |floor| leaves_room(floor) && !watch.sees(floor, open_m)).way_to(to)?;
            eprintln!("{tick} ms: player {place} goes where nobody looks at him from nearer than {open_m} m");
            Some(floors)
        });
        let rest = floors.or_else(|| Walks::from(grid, from, Some(to), |_| true).way_to(to))?;
        let before = sees.enemies_of(place).iter().filter_map(|man| Some((man.place, level_of(sees, man.place)?))).collect();
        Some(Self { place, before, way: Way::along(tick, vec![from]), rest, waits: None, ground: Ground::default() })
    }

    pub(super) fn goes_on(&mut self, tick: u32, sees: &Acted) -> Now {
        if let Some(why) = self.is_noticed(sees) {
            return Now::Fails(why);
        }
        let (grid, body) = (&sees.game.world.grid, &sees.game.bodies[self.place]);
        let is_near = sees.enemies_of(self.place).iter().any(|man| man.feet.distance_xz(body.feet) <= CROUCHES_M);
        let crouch = if is_near { key::CROUCH } else { 0 };
        let stays = Now::Goes(Decision { keys: crouch, turn: (0.0, 0.0) });
        if self.waits.is_none()
            && let Some(Decision { keys, turn }) = self.way.goes_on(tick, grid, body)
        {
            return Now::Goes(Decision { keys: keys | crouch, turn });
        }
        if self.waits.as_ref().is_some_and(|waits| tick < waits.asked + ASKS_MS) {
            return stays;
        }
        let Some(watch) = Watch::of(self.place, sees, Asked::All) else { return stays };
        let Some((covered, shows)) = self.next_cover(&watch) else { return Now::Done };
        if !shows {
            self.sets_out(tick, covered);
            return stays;
        }
        let waits = self.waits.get_or_insert(Waits { since: tick, asked: 0 });
        if tick > waits.since + WAITS_MS {
            return Now::Fails(format!("he waits at {:?}, and in {} s nobody looks away", body.feet, WAITS_MS / 1000));
        }
        waits.asked = tick;
        let to = grid.position(self.rest[covered]);
        let gap = sees.gap_for(self.place, to, &mut self.ground);
        if gap == Some(Gap::Free) {
            eprintln!("{tick} ms: player {} goes from {:?} to {to:?} after {} ms", self.place, body.feet, tick - waits.since);
            self.sets_out(tick, covered);
        }
        stays
    }

    /// The next place on his way where he can stay unseen, or its end, as a number in the rest of it; and whether he is seen before it. None:
    /// he is at the end.
    fn next_cover(&self, watch: &Watch) -> Option<(usize, bool)> {
        /// So far he goes at the most in one go, metres.
        const STRETCH_M: f32 = 25.0;
        let grid = &watch.world.grid;
        let end = grid.position(*self.rest.last()?);
        if grid.position(self.rest[0]).distance_xz(end) <= THERE_M && self.rest.len() == 1 {
            return None;
        }
        let begins = grid.position(self.rest[0]);
        // At the very edge of his cover he would not be out of sight: he stands a little beside a floor.
        let is_open = |floor: NodeId| watch.sees(floor, OPEN_M[0]) || grid.links(floor).any(|(beside, _)| watch.sees(beside, OPEN_M[0]));
        let mut shows = false;
        let mut last = 0;
        for (n, &floor) in self.rest.iter().enumerate().skip(1) {
            let open = is_open(floor);
            if shows && !open {
                return Some((n, true));
            }
            if !shows && (open || grid.position(floor).distance_xz(begins) > STRETCH_M) {
                if last > 0 {
                    return Some((last, false));
                }
                shows = open;
            }
            last = n;
        }
        Some((last, shows))
    }

    fn sets_out(&mut self, tick: u32, to: usize) {
        self.way = Way::along(tick, self.rest[..=to].to_vec());
        self.rest.drain(..to);
        self.waits = None;
    }

    /// An enemy is more alert than he was when this began.
    fn is_noticed(&self, sees: &Acted) -> Option<String> {
        self.before.iter().find_map(|&(man, before)| {
            let now = level_of(sees, man)?;
            (now > before).then(|| format!("the man at place {man} was {before:?} and is {now:?}"))
        })
    }
}

fn level_of(sees: &Acted, man: Place) -> Option<Alert> {
    sees.bots()?.bots[man].as_ref()?.features.alert.level()
}

/// The enemies of a player who are calm, and what each may see from where his duty has him in the next while.
struct Watch<'a> {
    men: Vec<Man>,
    /// The player, crouched.
    him: PlaceView,
    world: &'a World,
    /// By floor: how near the nearest of them is who may see it.
    seen: RefCell<HashMap<NodeId, f32>>,
}

struct Man {
    senses: Senses,
    /// Where he stands and which way he looks, each once.
    stands: Vec<PlaceView>,
}

/// Which of the enemies are asked about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// Who walks is elsewhere by the time that the player comes there.
    WhoStand,
    All,
}

impl<'a> Watch<'a> {
    /// None: no world has shown the player yet.
    fn of(player: Place, sees: &'a Acted, asked: Asked) -> Option<Self> {
        let him = sees.reckoned(player)?;
        let him = PlaceView { keys: key::CROUCH, fix_feet: None, velocity: [0.0; 2], ..him };
        Some(Self { men: men(player, sees, asked), him, world: &sees.game.world, seen: RefCell::default() })
    }

    /// Whether one of them who is nearer than this may see somebody who crouches on this floor.
    fn sees(&self, floor: NodeId, within_m: f32) -> bool {
        let known = self.seen.borrow().get(&floor).copied();
        let nearest = known.unwrap_or_else(|| {
            let nearest = self.nearest_who_sees(self.world.grid.position(floor));
            self.seen.borrow_mut().insert(floor, nearest);
            nearest
        });
        nearest <= within_m
    }

    fn nearest_who_sees(&self, feet: Vec3) -> f32 {
        let him = PlaceView { feet, ..self.him.clone() };
        let sight = &self.world.sight;
        let stands = self.men.iter().flat_map(|man| man.stands.iter().map(move |stand| (man, stand)));
        let near = stands.filter(|(_, stand)| stand.feet.distance_xz(feet) <= OPEN_M[0]);
        let looks = near.filter(|(man, stand)| man.senses.far(stand, &him).is_some());
        let see = looks.filter(|(_, stand)| look_parts(Parts::ChestAndHead, stand.eye(), &him, sight, Veil::Clear, || true) == PartsLook::Shows);
        see.map(|(_, stand)| stand.feet.distance_xz(feet)).fold(f32::INFINITY, f32::min)
    }
}

fn men(player: Place, sees: &Acted, asked: Asked) -> Vec<Man> {
    let mut men = Vec::new();
    sees.with_watchers(player, AHEAD_STEPS, |watcher| {
        if asked == Asked::WhoStand && watcher.walks() {
            return;
        }
        let stands = match &watcher.will {
            Will::Stand(stands) => stands.clone(),
            // He may turn anywhere.
            Will::LookAnywhere | Will::Relief => (0..8).map(|eighth| Stand { feet: watcher.man.feet, yaw: eighth as f32 * std::f32::consts::FRAC_PI_4 }).collect(),
        };
        let mut views: Vec<PlaceView> = Vec::new();
        for Stand { feet, yaw } in stands {
            let is_like = |view: &PlaceView| view.feet.distance_xz(feet) < 1.0 && wrap(view.yaw - yaw).abs() < 0.2;
            if !views.iter().any(is_like) {
                views.push(PlaceView { feet, yaw, ..watcher.man.clone() });
            }
        }
        men.push(Man { senses: watcher.senses, stands: views });
    });
    men
}
