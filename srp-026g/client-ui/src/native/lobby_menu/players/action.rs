use super::super::action::Call;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// A page, from an index on: 0 is the first place.
    Ask { from: u32, count: u8 },
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Ask { from, count } => Call::rows(*from, *count),
        }
    }
}
