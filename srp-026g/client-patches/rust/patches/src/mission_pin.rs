//! Patch 602: a mission's pins stand in the world, each with its metres (`docs/notes/mission_panel.md`):
//! the goal's, and those that the story has set beside it. The hud movie reads the match server's
//! lines, so it says where each stands: `ExternalInterface.call("srp_mission_pin", slot, label, ...)`, and then
//! nothing more (nowhere), a point's x, y and z in metres, or a person's place in the match. It also says where its
//! own words stand on the screen (`srp_mission_keep`: the screen's width and height, then x, y, width and height of
//! each box), so that the icons movie keeps the markers' words off them (`root.mission_keep_clear`).
//! Each frame the places are found on the screen and told to the player icons movie, which draws the
//! pins (`root.mission_pin`): it draws at the game's own rate, the hud movie at a few frames a second.
//! Presentation only.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::this_match::{ThisMatch, Told};
use crate::vostok::types::Place;
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, HudCall, MissionPinOnHudCallExit, NoExit, Thread};

/// The hud movie's call that says where a pin stands.
const PLACE_PIN: &[u8] = b"srp_mission_pin";
/// The hud movie's call that says where its words stand.
const SAY_KEEP: &[u8] = b"srp_mission_keep";
const KEEP_CLEAR: &CStr = c"root.mission_keep_clear";
/// The most boxes of words that the hud says (MissionKeepClear.MOST).
const BOXES: usize = 8;
const KEPT: usize = 2 + 4 * BOXES;
/// The icons movie's functions: a pin (its slot, its place in pixels, its metres, whether the player
/// aims; the slot alone: none on the screen), a pin's label (its slot, the text), and the word for metres.
const SHOW: &CStr = c"root.mission_pin";
const NAME_PIN: &CStr = c"root.mission_pin_label";
const NAME_UNIT: &CStr = c"root.mission_pin_unit";
const UNIT: &CStr = c"st_srp_hud_metres";
/// A pin's foot stands so far over the thing, over a person's head (metres).
const ABOVE: f32 = 2.0;
/// The goal's pin and the eight that a mission can set beside it (`mission::story::MOST_PINS`).
const SLOTS: usize = 9;
/// A label has at most 18 letters (the mission language's limit), each of at most four bytes, and its end.
const LABEL_ROOM: usize = 18 * 4 + 1;

/// The place of a pin among the nine: 0 is the goal's.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot(usize);

impl Slot {
    fn of(number: f64) -> Option<Slot> {
        let slot = number as usize;
        (slot < SLOTS && slot as f64 == number).then_some(Slot(slot))
    }

    /// As the icons movie reads it in a call of texts.
    fn written(self) -> [u8; 2] {
        [b'0' + self.0 as u8, 0]
    }
}

/// What a pin is called; empty for the goal's, which has no label.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Label([u8; LABEL_ROOM]);

impl Label {
    const NONE: Label = Label([0; LABEL_ROOM]);

    /// None for a text that is longer than a label can be.
    fn of(text: &CStr) -> Option<Label> {
        let bytes = text.to_bytes_with_nul();
        let mut label = Label::NONE;
        label.0.get_mut(..bytes.len())?.copy_from_slice(bytes);
        Some(label)
    }

    fn text(&self) -> &CStr {
        CStr::from_bytes_until_nul(&self.0).unwrap_or(c"")
    }
}

/// Where a pin stands.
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

/// Where the hud has words: the screen's width and height, then each box; zeros where there is none.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Keep([f64; KEPT]);

impl Keep {
    /// From the values of the hud movie's call: none for other than a screen and whole boxes.
    fn of(mut value: impl FnMut(u32) -> Option<f64>) -> Option<Keep> {
        let mut kept = [0.0; KEPT];
        let mut count = 0;
        while let Some(said) = value(count as u32) {
            *kept.get_mut(count)? = said;
            count += 1;
        }
        (count >= 2 && (count - 2) % 4 == 0).then_some(Keep(kept))
    }
}

/// One of the pins, as the hud movie said it last.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Said {
    pin: Pin,
    label: Label,
}

impl Said {
    const NOTHING: Said = Said { pin: Pin::Nowhere, label: Label::NONE };
}

/// One of the pins, as the icons movie has it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Had {
    shown: Option<Shown>,
    label: Label,
}

impl Had {
    /// What a movie that was told nothing has.
    const NOTHING: Had = Had { shown: None, label: Label::NONE };
}

/// A pin on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    pixel: [i32; 2],
    metres: u32,
    aims: bool,
}

impl Shown {
    /// `None` while there is no pin, or it is not on the screen.
    fn now(said: Said, ui: &GameWorldUi<'_>, thread: &Thread) -> Option<Shown> {
        let foot = said.pin.foot(ui, thread)?;
        let viewer = ui.game_world(thread)?.network_client()?.player(u32::from(ui.viewed_place()?.get()))?;
        let eye = viewer.camera_eye()?;
        let [x, y] = ui.on_screen(foot)?;
        let aims = viewer.aims_through_the_eyes();
        Some(Shown { pixel: [nearest(x), nearest(y)], metres: distance(eye, foot), aims })
    }

    fn values(self, slot: Slot) -> [f64; 5] {
        let [x, y] = self.pixel;
        [slot.0 as f64, f64::from(x), f64::from(y), f64::from(self.metres), f64::from(u32::from(self.aims))]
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
    /// The pins as the hud movie said them.
    said: ThisMatch<[Said; SLOTS]>,
    /// What the icons movie was told last.
    told: Told<[Had; SLOTS]>,
    /// Where the hud's words stand, and what the icons movie has of it.
    keep: ThisMatch<Keep>,
    kept: Told<Keep>,
}

static STATE: GameCell<State> =
    GameCell::new(State { said: ThisMatch::NONE, told: ThisMatch::NONE, keep: ThisMatch::NONE, kept: ThisMatch::NONE });

/// The hud movie's call of a pin: `slot, label` and then nothing, a place, or x, y and z.
fn said_by(call: &HudCall<'_>) -> Option<(Slot, Said)> {
    let slot = Slot::of(call.number_argument(0)?)?;
    let label = Label::of(call.string_argument(1)?)?;
    let values: [Option<f64>; 4] = core::array::from_fn(|index| call.number_argument(index as u32 + 2));
    let count = values.iter().take_while(|value| value.is_some()).count();
    let pin = Pin::of(&values.map(Option::unwrap_or_default)[..count])?;
    Some((slot, Said { pin, label }))
}

/// Every call of the hud movie: a pin's, and where its words stand.
pub fn on_hud_call(ctx: &mut Context<'_>) -> Flow<MissionPinOnHudCallExit> {
    let Some(call) = HudCall::at(ctx) else { return Flow::Continue };
    let method = call.method().to_bytes();
    if method != PLACE_PIN && method != SAY_KEEP {
        return Flow::Continue;
    }
    if method == SAY_KEEP {
        if let Some(keep) = Keep::of(|index| call.number_argument(index)) {
            let keep = ThisMatch::now(call.thread(), keep);
            STATE.update(call.thread(), |state| State { keep, ..state });
        }
    } else if let Some((slot, said)) = said_by(&call) {
        let thread = call.thread();
        let state = STATE.get(thread);
        let mut all = state.said.of(thread).unwrap_or([Said::NOTHING; SLOTS]);
        all[slot.0] = said;
        STATE.set(thread, State { said: ThisMatch::now(thread, all), ..state });
    }
    Flow::Exit(MissionPinOnHudCallExit::Done)
}

/// Every frame: the icons movie is told what has changed.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let state = STATE.get(thread);
    let said = state.said.of(thread).unwrap_or([Said::NOTHING; SLOTS]);
    let shows_one = state.told.of(thread).is_some_and(|(_, had)| had.iter().any(|had| had.shown.is_some()));
    let keep = state.keep.of(thread);
    if !shows_one && keep.is_none() && said.iter().all(|said| said.pin == Pin::Nowhere) {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.icons_movie() else { return Flow::Continue };
    let told = state.told.to(thread, movie.id());
    if told.is_none() {
        movie.invoke_text(NAME_UNIT, ui.translate(UNIT, &mut [0; 0x200]));
    }
    let mut had = told.unwrap_or([Had::NOTHING; SLOTS]);
    for (index, (had, said)) in had.iter_mut().zip(&said).enumerate() {
        let slot = Slot(index);
        if had.label != said.label {
            let number = slot.written();
            let number = CStr::from_bytes_until_nul(&number).unwrap_or(c"");
            if movie.invoke_strings(NAME_PIN, &[number, said.label.text()]) {
                had.label = said.label;
            }
        }
        let shown = Shown::now(*said, &ui, thread);
        if had.shown != shown {
            let taken = match shown {
                Some(shown) => movie.invoke_numbers(SHOW, &shown.values(slot)),
                None => movie.invoke_numbers(SHOW, &[slot.0 as f64]),
            };
            if taken {
                had.shown = shown;
            }
        }
    }
    let mut kept = state.kept;
    if let Some(keep) = keep.filter(|&keep| state.kept.to(thread, movie.id()) != Some(keep)) {
        if movie.invoke_numbers(KEEP_CLEAR, &keep.0) {
            kept = Told::now(thread, (movie.id(), keep));
        }
    }
    STATE.set(thread, State { told: Told::now(thread, (movie.id(), had)), kept, ..state });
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
    fn a_pin_is_one_of_nine() {
        assert_eq!(Slot::of(0.0), Some(Slot(0)));
        assert_eq!(Slot::of(8.0), Some(Slot(8)));
        assert_eq!([9.0, -1.0, 1.5].map(Slot::of), [None; 3]);
        assert_eq!(Slot(7).written(), *b"7\0");
    }

    #[test]
    fn the_kept_clear_is_a_screen_and_whole_boxes() {
        let of = |values: &[f64]| Keep::of(|index| values.get(index as usize).copied()).map(|keep| keep.0);
        let mut one = [0.0; KEPT];
        one[..6].copy_from_slice(&[1280.0, 720.0, 10.0, 20.0, 30.0, 40.0]);
        assert_eq!(of(&one[..6]), Some(one));
        assert_eq!(of(&one[..2]).map(|kept| kept[2]), Some(0.0));
        assert_eq!(of(&one[..5]), None, "a part of a box");
        assert_eq!(of(&[]), None);
        assert_eq!(of(&[1.0; KEPT + 4]), None, "more boxes than are kept");
    }

    #[test]
    fn a_label_holds_eighteen_letters_and_no_longer_text() {
        let longest = c"\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}\u{1F9ED}";
        assert_eq!(Label::of(longest).map(|label| label.text() == longest), Some(true));
        assert_eq!(Label::of(c"0123456789012345678901234567890123456789012345678901234567890123456789012"), None);
        assert_eq!(Label::NONE.text(), c"");
    }

    #[test]
    fn the_metres_are_the_nearest_whole_ones() {
        assert_eq!(distance([0.0; 3], [3.0, 0.0, 4.0]), 5);
        assert_eq!(distance([0.0; 3], [0.0, 46.6, 0.0]), 47);
    }
}
