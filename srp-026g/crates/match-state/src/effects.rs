//! STUB: to be written.

use srp_validate::world::{Context, Frame};
use srp_validate::writer::Writer;

use crate::column::Cell;
use crate::error::{DecodeFault, EncodeFault};
use crate::group;

group! {
    pub struct State {
        pub stub: Cell<u8> = Cell::EMPTY,
    }
}

pub(crate) fn decode(_frame: &Frame<'_>, _context: &Context<'_>, _into: &mut State) -> Result<(), DecodeFault> {
    Ok(())
}

pub(crate) fn encode(_from: &State, _out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    Err(EncodeFault::Unsayable("not written yet"))
}
