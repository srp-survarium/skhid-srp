//! Patch 602: the goal of a mission has its pin in the world, always with its metres
//! (`docs/notes/mission_panel.md`). The hud movie reads the match server's lines, so it says where
//! the pin stands: `ExternalInterface.call("srp_mission_pin", ...)`, with no value (nowhere), a
//! point's x, y and z in metres, or a person's place in the match. Each frame that place is found on
//! the screen and told to the player icons movie, which draws the pin (`root.mission_pin`): it draws
//! at the game's own rate, the hud movie at a few frames a second. Presentation only.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::this_match::{ThisMatch, Told};
use crate::vostok::types::Place;
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, HudCall, MissionPinOnHudCallExit, NoExit, Thread};

/// The hud movie's call that says where the pin stands.
const PLACE_PIN: &[u8] = b"srp_mission_pin";
/// The icons movie's functions: the pin (its place in pixels, its metres, whether the player aims; no
/// value: none on the screen), and the word for metres.
const SHOW: &CStr = c"root.mission_pin";
const NAME_UNIT: &CStr = c"root.mission_pin_unit";
const UNIT: &CStr = c"st_srp_hud_metres";
/// The pin's foot stands so far over the thing, over a person's head (metres).
const ABOVE: f32 = 2.0;

/// Where the pin stands.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pin {
    Nowhere,
    At([f32; 3]),
    On(Place),
}

impl Pin {
    /// From the values of the hud movie's call.
    fn of(values: &[f64]) -> Option<Pin> {
        match *values {
            [] => Some(Pin::Nowhere),
            [place] => Place::new(place as u32).map(Pin::On),
            [x, y, z] => Some(Pin::At([x as f32, y as f32, z as f32])),
            _ => None,
        }
    }

    /// The point its foot stands at now; `None` for a person who is not in the match.
    fn foot(self, ui: &GameWorldUi<'_>, thread: &Thread) -> Option<[f32; 3]> {
        let [x, y, z] = match self {
            Pin::Nowhere => return None,
            Pin::At(point) => point,
            Pin::On(place) => {
                let player = ui.game_world(thread)?.network_client()?.player(u32::from(place.get()))?;
                if !player.inserted() {
                    return None;
                }
                player.feet()
            }
        };
        Some([x, y + ABOVE, z])
    }
}

/// The pin as the icons movie has it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    pixel: [i32; 2],
    metres: u32,
    aims: bool,
}

impl Shown {
    /// `None` while there is no pin, or it is not on the screen.
    fn now(pin: Pin, ui: &GameWorldUi<'_>, thread: &Thread) -> Option<Shown> {
        let foot = pin.foot(ui, thread)?;
        let viewer = ui.game_world(thread)?.network_client()?.player(u32::from(ui.viewed_place()?.get()))?;
        let eye = viewer.camera_eye()?;
        let [x, y] = ui.on_screen(foot)?;
        Some(Shown { pixel: [nearest(x), nearest(y)], metres: distance(eye, foot), aims: viewer.aims_through_the_eyes() })
    }

    fn values(self) -> [f64; 4] {
        let [x, y] = self.pixel;
        [f64::from(x), f64::from(y), f64::from(self.metres), f64::from(u8::from(self.aims))]
    }
}

fn nearest(pixel: f32) -> i32 {
    (pixel + 0.5) as i32
}

/// Whole metres, the nearest.
fn distance(from: [f32; 3], to: [f32; 3]) -> u32 {
    let square: f32 = from.iter().zip(to).map(|(a, b)| (a - b) * (a - b)).sum();
    (core::f32::math::sqrt(square) + 0.5) as u32
}

/// Kept for one match: the next one's movies say and are told everything anew.
#[derive(Clone, Copy)]
struct State {
    /// Where the hud movie said the pin stands.
    pin: ThisMatch<Pin>,
    /// What the icons movie was told last.
    told: Told<Option<Shown>>,
}

static STATE: GameCell<State> = GameCell::new(State { pin: ThisMatch::NONE, told: ThisMatch::NONE });

/// Every call of the hud movie: the pin's.
pub fn on_hud_call(ctx: &mut Context<'_>) -> Flow<MissionPinOnHudCallExit> {
    let Some(call) = HudCall::at(ctx) else { return Flow::Continue };
    if call.method().to_bytes() != PLACE_PIN {
        return Flow::Continue;
    }
    let values: [Option<f64>; 4] = core::array::from_fn(|index| call.number_argument(index as u32));
    let count = values.iter().take_while(|value| value.is_some()).count();
    let values = values.map(Option::unwrap_or_default);
    if let Some(pin) = Pin::of(&values[..count]) {
        let pin = ThisMatch::now(call.thread(), pin);
        STATE.update(call.thread(), |state| State { pin, ..state });
    }
    Flow::Exit(MissionPinOnHudCallExit::Done)
}

/// Every frame: the icons movie is told a change.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let state = STATE.get(thread);
    let pin = state.pin.of(thread).unwrap_or(Pin::Nowhere);
    if pin == Pin::Nowhere && !matches!(state.told.of(thread), Some((_, Some(_)))) {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.icons_movie() else { return Flow::Continue };
    let shown = Shown::now(pin, &ui, thread);
    let told = state.told.to(thread, movie.id());
    if told == Some(shown) {
        return Flow::Continue;
    }
    if told.is_none() {
        movie.invoke_text(NAME_UNIT, ui.translate(UNIT, &mut [0; 0x200]));
    }
    let taken = match shown {
        Some(shown) => movie.invoke_numbers(SHOW, &shown.values()),
        None => movie.invoke_numbers(SHOW, &[]),
    };
    if taken {
        STATE.set(thread, State { told: Told::now(thread, (movie.id(), shown)), ..state });
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pin_is_nowhere_at_a_point_or_on_a_person() {
        assert_eq!(Pin::of(&[]), Some(Pin::Nowhere));
        assert_eq!(Pin::of(&[53.4, 1.2, -49.4]), Some(Pin::At([53.4, 1.2, -49.4])));
        assert_eq!(Pin::of(&[3.0]), Place::new(3).map(Pin::On));
        assert_eq!(Pin::of(&[20.0]), None, "no such place");
        assert_eq!(Pin::of(&[1.0, 2.0]), None);
    }

    #[test]
    fn the_metres_are_the_nearest_whole_ones() {
        assert_eq!(distance([0.0; 3], [3.0, 0.0, 4.0]), 5);
        assert_eq!(distance([0.0; 3], [0.0, 46.6, 0.0]), 47);
    }
}
