//! The native side of a fallen player's body: the game's pick of a standing man's clips and its request, and what
//! his tree plays of the fallen player's list.

use mission_rule::{DownedClip, Place};
use weapon_modules::DictId;

use super::calm_walk::{List, gun, replace, staying};
use super::context::Context;
use super::types::GameTime;
use super::world::read;
use crate::raw;

/// A second, the shortest a way in can be said to last and still be over at the next look.
const AT_ONCE_S: f32 = 0.001;

/// The entry of the standing table that has `clip`.
const fn entry(clip: DownedClip) -> u32 {
    clip as u32
}

/// The clips the game picked for a man who stands, whatever his weapon does.
pub struct StandPick {
    pair: raw::ClipPair,
    place: Place,
    time: GameTime,
    gun: Option<DictId>,
}

impl StandPick {
    /// At `calm_walk.stand_clips`.
    pub fn at(ctx: &Context<'_>) -> Option<StandPick> {
        use raw::site::calm_walk_stand_clips as site;
        // SAFETY: the site's frame, whose pair was just made, and its state with its live player.
        unsafe {
            let frame = site::frame(ctx)?;
            let player = frame.state()?.player()?;
            let (place, time) = (Place::new(read(player.place()))?, GameTime(read(player.time())));
            Some(StandPick { pair: frame.clips(), place, time, gun: gun(player) })
        }
    }

    pub fn place(&self) -> Place {
        self.place
    }

    pub fn time(&self) -> GameTime {
        self.time
    }

    pub fn gun(&self) -> Option<DictId> {
        self.gun
    }

    /// The pair of `clip` in place of the picked one.
    pub fn take(self, list: List<'_>, clip: DownedClip) {
        // SAFETY: the pick's pair, on his thread, and a loaded list.
        unsafe { replace(self.pair, list, 0, entry(clip)) };
    }
}

/// The request of a standing man's picked clips, before the tree reads it.
pub struct StandRequest {
    parameters: raw::LexemeParameters,
    /// Its clip, by address.
    clip: u32,
    /// Whose it is.
    player: raw::Player,
}

impl StandRequest {
    /// At `calm_walk.stand_request`.
    pub fn at(ctx: &Context<'_>) -> Option<StandRequest> {
        use raw::site::calm_walk_stand_request as site;
        // SAFETY: the site's EDI, the filled request, a clip having a piece at least; and its frame's state with
        // its live player.
        unsafe {
            let parameters = site::parameters(ctx)?;
            let clip = parameters.intervals()?.at(0).clip()?.address();
            let player = site::frame(ctx)?.state()?.player()?;
            Some(StandRequest { parameters, clip, player })
        }
    }

    pub fn gun(&self) -> Option<DictId> {
        // SAFETY: the picking player, alive, on his thread.
        unsafe { gun(self.player) }
    }

    pub fn is_of(&self, list: List<'_>) -> bool {
        DownedClip::ALL.iter().any(|&clip| list.clip(entry(clip)) == Some(self.clip))
    }

    /// Whether he plays a clip that gets him up until this request.
    pub fn follows_a_rise(&self, list: List<'_>) -> bool {
        // SAFETY: the picking player's own tree, on his thread, not yet given the new clips.
        matches!(unsafe { playing(self.player, list) }, Some(DownedClip::Pulled | DownedClip::Alone))
    }

    pub fn play_from_the_start_and_move(&self) {
        // SAFETY: the live request, which nothing has read yet.
        unsafe {
            self.parameters.start_interval().write(0);
            self.parameters.start_seconds().write(0.0);
            self.parameters.moves_object().write(1);
        }
    }

    /// No fade between what he plays and this.
    pub fn cut(&self) {
        // SAFETY: the same; its interpolator is the pick's own, on the stack of the site's function.
        unsafe {
            if let Some(transition) = self.parameters.weight_transition() {
                transition.seconds().write(AT_ONCE_S);
            }
        }
    }
}

/// The clip of `list` that stays in `player`'s tree.
///
/// # Safety
/// As [`staying`].
unsafe fn playing(player: raw::Player, list: List<'_>) -> Option<DownedClip> {
    // SAFETY: the caller's.
    unsafe {
        staying(player).find_map(|(.., plays)| DownedClip::ALL.into_iter().find(|&clip| list.clip(entry(clip)) == Some(plays)))
    }
}

/// A living man at a whole tick of the world, before his animations.
pub struct Body {
    player: raw::Player,
    place: Place,
    time: GameTime,
}

impl Body {
    /// At `battery.carrier_tick`.
    pub fn at(ctx: &Context<'_>) -> Option<Body> {
        // SAFETY: base_player::tick's live player.
        unsafe {
            let player = raw::site::battery_carrier_tick::player(ctx)?;
            let time = GameTime(read(player.time()));
            if time.tick().start() != time || read(player.alive()) == 0 {
                return None;
            }
            Some(Body { player, place: Place::new(read(player.place()))?, time })
        }
    }

    pub fn place(&self) -> Place {
        self.place
    }

    pub fn time(&self) -> GameTime {
        self.time
    }

    pub fn gun(&self) -> Option<DictId> {
        // SAFETY: the live player, on his thread.
        unsafe { gun(self.player) }
    }

    pub fn plays(&self, list: List<'_>) -> Option<DownedClip> {
        // SAFETY: the live player's tree, on his thread.
        unsafe { playing(self.player, list) }
    }

    /// The game picks his clips again in this tick, as it does after a new input.
    pub fn pick_again(&self) {
        // SAFETY: the live player's simulation byte, as set_input sets it (0x2D899D).
        unsafe { self.player.need_to_select_animations().write(1) };
    }
}
