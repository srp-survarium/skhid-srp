//! Patch 609's side of the mate who helps a fallen player up: what he holds the use key on, which of his keys are
//! taken, and where his body goes. When he is held, where he is to be and what has to be free is the crate's
//! (`mission_rule::Engaged`, `helper_step`, `room_probes`); his clips are downed.rs's, as the fallen player's.
#![forbid(unsafe_code)]

use mission_rule::{Engaged, Place, State, helper_step, room_probes};

use crate::mission_rule::with_rule;
use crate::mission_squad::own;
use crate::vostok::freeze::World;
use crate::vostok::mission_squad::{Input, WalkStep};
use crate::vostok::world::Player;
use crate::vostok::{ActionMask, Context, Flow, NoExit};

/// The height over a fallen player's feet of the level ray to a place that has to be free.
const WAIST_M: f32 = 0.8;
/// How much higher or lower than under him the ground may be there, and from how high it is looked for.
const LEVEL_M: f32 = 0.1;
const OVERHEAD_M: f32 = 0.5;

/// The fallen mate on whom `player` holds the use key, and whether there is room to pull him up. A helper is turned
/// and bent by the rule, so of the one he helps it is not asked whether he looks at him: `looked_at` is for the rest.
pub fn sight(
    rule: &State,
    player: &Player<'_>,
    looked_at: impl FnOnce() -> Option<Place>,
    world: &World,
) -> (Option<Place>, bool) {
    let helps = match Place::new(player.place()).and_then(|place| rule.engaged(place)) {
        Some(Engaged::Helps { fallen, .. }) => Some(fallen),
        Some(Engaged::Pulls { .. }) | None => None,
    };
    let uses = player.holds_use().then(|| helps.or_else(looked_at)).flatten();
    let room = helps.and_then(|fallen| room_beside(player, fallen, world)).unwrap_or(true);
    (uses, room)
}

/// Whether the places of the pull beside the one at `fallen` are free of the map and level with him.
fn room_beside(player: &Player<'_>, fallen: Place, world: &World) -> Option<bool> {
    let near = own(Place::new(player.place())?)?;
    let lies = player.mate(own(fallen)?)?;
    let feet = lies.feet();
    let up = |[x, y, z]: [f32; 3], by: f32| [x, y + by, z];
    Some(room_probes(feet, lies.facing()).into_iter().all(|there| {
        world.clear_line(near, up(feet, WAIST_M), up(there, WAIST_M))
            && world.clear_line(near, up(there, OVERHEAD_M), up(there, LEVEL_M))
            && !world.clear_line(near, up(there, LEVEL_M), up(there, -LEVEL_M))
    }))
}

/// Whether an input of the helper at `place` is not taken: while the bar runs, any that keeps the use key down, so
/// that letting go is heard; while he pulls, any. The key that kills one's own player is always taken.
pub fn holds_input(rule: &State, place: Place, input: &Input<'_>) -> bool {
    !input.gives_up
        && match rule.engaged(place) {
            Some(Engaged::Helps { .. }) => input.uses,
            Some(Engaged::Pulls { .. }) => true,
            None => false,
        }
}

/// A helper's tick: the keys that he had down before are let go but the one he helps with, and he looks level, or
/// the look layer would bend him.
pub fn hold(player: &mut Player<'_>) {
    let Some(place) = Place::new(player.place()) else { return };
    let kept = match with_rule(player.thread(), |rule, _| rule.engaged(place)).flatten() {
        Some(Engaged::Helps { .. }) => ActionMask::USE,
        Some(Engaged::Pulls { .. }) => ActionMask::NONE,
        None => return,
    };
    player.keep_keys(kept);
    player.look_level();
}

/// A step of a player's body: a helper's goes where the rule walks it, whatever his clip says, and turns with it.
pub fn on_walk_target(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(walk) = WalkStep::at(ctx) else { return Flow::Continue };
    let Some(place) = Place::new(walk.player.place()) else { return Flow::Continue };
    let engaged = with_rule(walk.player.thread(), |rule, _| rule.engaged(place)).flatten();
    let Some(engaged) = engaged else { return Flow::Continue };
    let Some(lies) = own(engaged.fallen()).and_then(|fallen| walk.player.mate(fallen)) else { return Flow::Continue };
    let player = &walk.player;
    let step = helper_step(engaged, player.time(), walk.ms, lies.feet(), lies.facing(), player.feet());
    walk.go_to(step.feet);
    player.turn_toward(step.facing, step.turn);
    Flow::Continue
}
