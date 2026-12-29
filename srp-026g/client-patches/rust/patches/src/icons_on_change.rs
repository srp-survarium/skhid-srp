//! Patch 321: the players' icons, a frame's moves set on the movie's markers
//! (docs/notes/hud-icons-on-change.md).
//!
//! update_player_icons keeps a row an icon (the hud's table) with a dirty byte and sends every
//! changed row each frame: an array of objects, one a row with its changed fields, to the
//! ActionScript function `root.set_player_icons_props`, which applies each in a loop. A player
//! on the screen moves there every frame the camera or he moves, so that is a row and an
//! ActionScript call a frame for every icon shown.
//!
//! A row whose only changes are its place (x, y, scale) and its alpha is set here on its marker
//! instead, the movie's own display object (`HUDIconLayer.markersById[id]`), with the members the
//! movie's code sets for those fields, in its order: `x`, `y`, `scaleY` and `scaleX` (the row's
//! scale times the marker's `baseScale`), `alpha` (a / 255). The row is then sent, as the game's
//! flush marks it. Every other change (visible, colour, name, carry mark) goes the game's way, and
//! the movie is invoked only when one is left. With a movie that has no `markersById` every row
//! goes the game's way. The same applies while the Rust UI is attached:
//! the display object in one movie cannot identify a marker in the other.
//!
//! The same as the movie's own code: for such a row `set_player_icon_props` sets those members
//! when the icon may show, and otherwise hides the marker, which is then hidden already (a marker
//! is made hidden and shown only by a row that may show it; whether it may is fixed for a game
//! world: a place's team, the replay's enemies shown, and the objects hidden, which hides them at
//! once). A replay's enemy is given its red again by every row there, the same red each time.
#![forbid(unsafe_code)]

use crate::vostok::{
    Context, DisplayObject, Element, Flow, GameWorldUi, IconChanges, IconRowState,
    IconsOnChangeOnFlushExit,
};

/// The movie's markers by icon id (HUDIconLayer.markersById).
const MARKERS: &core::ffi::CStr = c"root.iconControl.markersById";

/// The changes a marker takes here.
const DIRECT: IconChanges = IconChanges::PLACE.union(IconChanges::ALPHA);

/// A row's place on the screen as the movie gets it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    x: f64,
    y: f64,
    /// The row's `z`, which the movie multiplies by the marker's baseScale.
    scale: f64,
}

/// What a row's changes set on its marker.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Direct {
    Place(Place),
    Alpha(u8),
    Both(Place, u8),
}

/// Where a row's changes go this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Send {
    /// Nothing to send (no icon, or no change).
    Nothing,
    Marker(Direct),
    /// The game's way: a change the movie's code makes more of.
    Movie,
}

fn send(row: IconRowState) -> Send {
    if !row.in_use || row.changes.is_empty() {
        return Send::Nothing;
    }
    if !row.changes.within(DIRECT) {
        return Send::Movie;
    }
    // the Numbers the game would send: its f32s widened (cvtss2sd, 0x23ADAB)
    let place = Place { x: f64::from(row.x), y: f64::from(row.y), scale: f64::from(row.scale) };
    match (row.changes.contains(IconChanges::PLACE), row.changes.contains(IconChanges::ALPHA)) {
        (true, true) => Send::Marker(Direct::Both(place, row.alpha)),
        (true, false) => Send::Marker(Direct::Place(place)),
        _ => Send::Marker(Direct::Alpha(row.alpha)),
    }
}

/// Sets `direct` on the marker as HUDIconLayer.set_player_icon_props does; false when the marker
/// has no baseScale to scale by (nothing set then).
fn apply(marker: &mut DisplayObject<'_>, direct: Direct) -> bool {
    let (place, alpha) = match direct {
        Direct::Place(place) => (Some(place), None),
        Direct::Alpha(alpha) => (None, Some(alpha)),
        Direct::Both(place, alpha) => (Some(place), Some(alpha)),
    };
    if let Some(place) = place {
        let Some(base) = marker.number(c"baseScale") else { return false };
        let scale = place.scale * base;
        marker.set_number(c"x", place.x);
        marker.set_number(c"y", place.y);
        // `renderer.scaleX = renderer.scaleY = props.z * renderer.baseScale`: scaleY first
        marker.set_number(c"scaleY", scale);
        marker.set_number(c"scaleX", scale);
    }
    if let Some(alpha) = alpha {
        marker.set_number(c"alpha", f64::from(alpha) / 255.0);
    }
    true
}

/// update_player_icons about to send its changed rows: those of a place and an alpha are set on
/// their markers; the movie is invoked for the rest, or not at all.
pub fn on_flush(ctx: &mut Context<'_>) -> Flow<IconsOnChangeOnFlushExit> {
    let Some(ui) = GameWorldUi::at_icons_flush(ctx) else { return Flow::Continue };
    let sends = || ui.icon_rows().map(|row| (send(row.read()), row));
    // the movie is asked for its markers only on a frame with a row for them
    if !sends().any(|(send, _)| matches!(send, Send::Marker(_))) {
        return if sends().any(|(send, _)| send == Send::Movie) {
            Flow::Continue
        } else {
            Flow::Exit(IconsOnChangeOnFlushExit::Sent)
        };
    }
    let Some(movie) = ui.icons_movie() else { return Flow::Continue };
    let Some(mut markers) = movie.direct_array(ctx.thread(), MARKERS) else { return Flow::Continue };
    let mut left = false;
    for (send, mut row) in sends() {
        let direct = match send {
            Send::Nothing => continue,
            Send::Movie => {
                left = true;
                continue;
            }
            Send::Marker(direct) => direct,
        };
        let done = match markers.element(u32::from(row.id())) {
            // no marker of the id: the movie's code ignores its rows too (`if(!renderer) return`)
            Element::Missing => true,
            Element::DisplayObject(mut marker) => apply(&mut marker, direct),
            Element::Other => false,
        };
        if done {
            row.sent();
        } else {
            left = true;
        }
    }
    if left { Flow::Continue } else { Flow::Exit(IconsOnChangeOnFlushExit::Sent) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(bits: u8) -> IconRowState {
        IconRowState { in_use: true, changes: IconChanges::new(bits), x: 1.5, y: 2.25, scale: 0.75, alpha: 200 }
    }

    #[test]
    fn a_place_and_an_alpha_go_to_the_marker() {
        let place = Place { x: 1.5, y: 2.25, scale: 0.75 };
        assert_eq!(send(row(0x01)), Send::Marker(Direct::Place(place)));
        assert_eq!(send(row(0x08)), Send::Marker(Direct::Alpha(200)));
        assert_eq!(send(row(0x09)), Send::Marker(Direct::Both(place, 200)));
    }

    #[test]
    fn any_other_change_goes_the_games_way_with_the_rest_of_its_row() {
        for bits in [0x04, 0x10, 0x20, 0x40, 0x11, 0x19, 0x41, 0x02] {
            assert_eq!(send(row(bits)), Send::Movie, "{bits:#x}");
        }
    }

    #[test]
    fn no_change_or_no_icon_sends_nothing() {
        assert_eq!(send(row(0)), Send::Nothing);
        assert_eq!(send(IconRowState { in_use: false, ..row(0x01) }), Send::Nothing);
    }
}
