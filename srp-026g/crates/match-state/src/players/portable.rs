//! STUB: the portable object a weapon in the hands and a carried battery end with
//! (`srp_validate::world::Portable`). To be written with the items; the head's carried battery
//! holds one in a column of its own.

use srp_validate::world as wire;
use srp_validate::writer::Writer;

use crate::error::{DecodeFault, EncodeFault};
use crate::{row, state_row};

row! {
    pub struct Portable[size 1, align 1] {
        pub stub: u8 = 0,
    }
}

state_row! {
    Option<Portable>[size 2, align 1] = None;
}

pub(crate) fn decode(_view: &wire::Portable) -> Result<Portable, DecodeFault> {
    Ok(Portable { stub: 0 })
}

pub(crate) fn encode(_portable: &Portable, _out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    Err(EncodeFault::Unsayable("not written yet"))
}
