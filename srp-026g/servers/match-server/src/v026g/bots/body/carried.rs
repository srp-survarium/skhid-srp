//! What a body has taken up of the match's things ([`Carried`]). The view shows it (`view::PlaceView::carried`) and the reckoned body
//! moves by it ([`super::BodyTrack`]).

/// What a body has taken up, by the tracker's word: a world's on the body (`m_carried_item`), or the bots' belief on who carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Carried {
    /// Nothing. Catch the Artifact's carrier too: he has his gun in the hands and moves as he did (`Standing::artefact_carrier`).
    #[default]
    Nothing,
    /// A battery in its hands, by its number: in a team mode its place in `MatchView::batteries`; in Arms Race the place's own
    /// number, for every place has a battery there and no list holds them.
    Battery(usize),
}

impl Carried {
    /// The number of the battery in its hands.
    pub(crate) fn battery(self) -> Option<usize> {
        match self {
            Self::Nothing => None,
            Self::Battery(number) => Some(number),
        }
    }
}

/// The battery of this number, if there is one.
impl From<Option<usize>> for Carried {
    fn from(battery: Option<usize>) -> Self {
        battery.map_or(Self::Nothing, Self::Battery)
    }
}
