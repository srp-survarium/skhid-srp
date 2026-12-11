//! An own input at the moment the game puts it on a grid tick
//! (`own_input.snap_tick`, `own_input.kit_snap_tick`; patch 351).
//!
//! The local player's input is made at its frame's time (change_input's
//! local path 0x1FB216). Off the 50 ms grid, and not precise, it is not
//! sent as it is (the senders 0x27EAB9, 0x27EC59): it waits (core+18FCCh,
//! +18FD0h a kit choice's) for the first frame whose time has reached the
//! next grid tick, where snap_input (0x2D4E40, 0x2D4F80; called by move's
//! snap_inputs 0x2D2E10 and by synchronize 0x27E6D0) takes its event out at
//! its time (erase_impl 0x2D1340), puts one in at the tick (insert_impl
//! 0x2D1100) and sets the node's time. The site is where that tick is made:
//! ESI the ticks from the grid's origin (ECX, core+18FBCh) to the first at
//! or after the input's time (EBP), EDI the node, [esp+1Ch] the frame's
//! time. Whatever tick ESI holds after the site is the one the game's own
//! code puts the input on, replays its world from, and sends.
use super::types::GameTime;
use super::{Context, Flow, NoExit, Reg};
use crate::raw;

/// A world's step, ms: the grid every tick is on, from the world's origin.
const STEP_MS: u32 = 50;

/// What else a node of the own list is, beside an own input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Sent with its ms inside the tick (0xDD), in the frame that made it.
    Precise,
    /// It holds a part that came from the network beside its own (a moved
    /// input put on its tick).
    Shared,
    /// A plain own input; `newer` the time of the list's next input, if any.
    Own { newer: Option<GameTime> },
}

/// A grid tick at which an input may be put: the last one before the
/// frame's time. Made by [`Snap::at`] alone, so [`Snap::put_on`] can only
/// be given a tick of the grid that the frame has reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Current(GameTime);

impl Current {
    pub fn time(self) -> GameTime {
        self.0
    }

    /// The last tick before `now` on the grid from `origin`
    /// (fixed_time_before 0x1FDCC0); none at or before the origin.
    pub fn before(now: GameTime, origin: GameTime) -> Option<Current> {
        let past = now.0.checked_sub(origin.0)?.checked_sub(1)?;
        Some(Current(GameTime(origin.0 + past / STEP_MS * STEP_MS)))
    }
}

/// An own input about to be put on a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snap {
    /// The time the world is moved to, or the frame's the inputs are sent at.
    pub now: GameTime,
    /// The input's time, as its frame made it.
    pub time: GameTime,
    /// The game's tick for it: the first at or after its time.
    pub tick: GameTime,
    /// The last tick before `now`; none in a world at its origin.
    pub current: Option<Current>,
    pub standing: Standing,
}

/// Which of the two snaps a site is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Player,
    Kit,
}

impl Snap {
    pub fn at(ctx: &Context<'_>, which: Which) -> Option<Snap> {
        // SAFETY: the context is the named site's, inside snap_input on the
        // game's thread: EDI the node of the local place's list the walk
        // stands on (0x2D4EC0, 0x2D5000), linked and alive while the
        // function runs, its newer link another node of that list or 0; ESP
        // the function's own, its second argument at +1Ch; EBP, ESI and ECX
        // plain numbers the function just made.
        let (node, now, time, ticks, origin) = unsafe {
            match which {
                Which::Player => {
                    use raw::site::own_input_snap_tick as site;
                    (site::node(ctx)?, site::frame(ctx)?.now().read_unaligned(), site::time(ctx), site::ticks(ctx),
                     site::origin(ctx))
                }
                Which::Kit => {
                    use raw::site::own_input_kit_snap_tick as site;
                    (site::node(ctx)?, site::frame(ctx)?.now().read_unaligned(), site::time(ctx), site::ticks(ctx),
                     site::origin(ctx))
                }
            }
        };
        // SAFETY: the node and its newer one, as above; each field a byte or
        // a word of the node's 28h bytes.
        let standing = unsafe {
            if node.precise().read() != 0 {
                Standing::Precise
            } else if node.network_part().read() != 0 {
                Standing::Shared
            } else {
                Standing::Own { newer: node.newer().map(|n| GameTime(n.time().read_unaligned())) }
            }
        };
        let (now, origin) = (GameTime(now), GameTime(origin));
        Some(Snap {
            now,
            time: GameTime(time),
            // imul esi,esi,32h / add esi,ecx, as the site's own bytes make it
            tick: GameTime(ticks.wrapping_mul(STEP_MS).wrapping_add(origin.0)),
            current: Current::before(now, origin),
            standing,
        })
    }

    /// The input goes on `tick` instead of the game's own: the site's bytes
    /// are not run, ESI is the tick. The game's code after the site then
    /// does with it what it does with its own.
    pub fn put_on(self, ctx: &mut Context<'_>, tick: Current) -> Flow<NoExit> {
        ctx.set_reg(Reg::Esi, tick.0.0);
        Flow::Skip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_tick_is_the_last_before_now() {
        let origin = GameTime(50);
        assert_eq!(Current::before(GameTime(58_492), origin).map(Current::time), Some(GameTime(58_450)));
        // a frame on a tick: the tick before it, as fixed_time_before gives
        assert_eq!(Current::before(GameTime(58_450), origin).map(Current::time), Some(GameTime(58_400)));
        assert_eq!(Current::before(GameTime(51), origin).map(Current::time), Some(GameTime(50)));
        assert_eq!(Current::before(GameTime(50), origin), None);
        assert_eq!(Current::before(GameTime(7), origin), None);
        // an origin off the multiples of 50 keeps its own grid
        assert_eq!(Current::before(GameTime(1_000), GameTime(20)).map(Current::time), Some(GameTime(970)));
    }
}
