use super::super::action::Call;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Players,
    ClanMatch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Choose(Mode),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Choose(mode) => Call::new(
                "checkbox_tournament_match_clicked",
                [(*mode == Mode::ClanMatch).into()],
            ),
        }
    }
}
