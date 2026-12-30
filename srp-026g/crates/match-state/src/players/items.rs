//! STUB: to be written.

use srp_validate::world::{ItemsAndRest, PlayerState};
use srp_validate::writer::Writer;

use crate::column::Cell;
use crate::error::{DecodeFault, EncodeFault};
use crate::group;
use crate::id::Place;

group! {
    pub struct State {
        pub stub: Cell<u8> = Cell::EMPTY,
    }
}

pub(crate) fn decode(
    _place: Place,
    _state: &PlayerState<'_>,
    _rest: &ItemsAndRest<'_, '_>,
    _into: &mut State,
) -> Result<(), DecodeFault> {
    Ok(())
}

pub(crate) fn encode(_from: &State, _place: Place, _out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    Err(EncodeFault::Unsayable("not written yet"))
}
