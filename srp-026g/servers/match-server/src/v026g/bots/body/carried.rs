//! What a body has taken up of the match's things ([`Carried`]). The view shows it (`view::PlaceView::carried`) and the reckoned body
//! moves by it ([`super::BodyTrack`]).

/// What a body has taken up, by the tracker's word: a world's on the body (`m_carried_item`), or the bots' belief on who carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Carried {
    /// Nothing. Catch the Artifact's carrier too: he has his gun in the hands and moves as he did (`MatchView::artefact_carrier`).
    #[default]
    Nothing,
    /// A battery in its hands, by its number: in a team mode its place in `MatchView::batteries`; in Arms Race the place's own
    /// number, for every place has a battery there and no list holds them. A world says it as the carried id, an entry of the
    /// 255-entry active-objects table, which the battery rule fills first and in its own order, so the id is the rule's battery
    /// number (the exe read of `inventory::serialize` 0x2FE360, the rule's push 0x313F80..0x313F9D, attached before any player
    /// 0x2D3B40; checked on every world, `Tracker::carriers_named`).
    Battery(usize),
    /// Artifact Hunt's artefact. His gun stays in his hands, and he fights as before; he cannot sprint, and the artefact's term slows
    /// him (`docs/notes/artefact_hunt.md`, "The carrier").
    Artefact,
}

impl Carried {
    /// The battery it has, by its number.
    pub(crate) fn battery(self) -> Option<usize> {
        match self {
            Self::Nothing | Self::Artefact => None,
            Self::Battery(number) => Some(number),
        }
    }

    /// Whether what it carries fills its hands: it cannot fire, throw, raise its sights, use an item or take anything more.
    pub(crate) fn hands_full(self) -> bool {
        match self {
            Self::Nothing | Self::Artefact => false,
            Self::Battery(_) => true,
        }
    }

    /// Whether it slows the body so much that some links are too much for it, which the grid tried at everyone's walk
    /// (`path::strenuous_links`): the artefact takes a fifth of the walk, a battery a twentieth.
    pub(crate) fn slows_much(self) -> bool {
        match self {
            Self::Nothing | Self::Battery(_) => false,
            Self::Artefact => true,
        }
    }

    /// Whether the client lets it sprint with what it carries (`can_sprint` 0x2DBF40; the artefact's patch hooks it).
    pub(crate) fn sprints(self) -> bool {
        match self {
            Self::Nothing => true,
            Self::Battery(_) | Self::Artefact => false,
        }
    }
}

/// The battery of this number, if there is one.
impl From<Option<usize>> for Carried {
    fn from(battery: Option<usize>) -> Self {
        battery.map_or(Self::Nothing, Self::Battery)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battery_fills_the_hands_both_take_the_sprint_and_the_artefact_slows_much() {
        let answers = |carried: Carried| (carried.battery(), carried.hands_full(), carried.sprints(), carried.slows_much());
        assert_eq!(answers(Carried::Nothing), (None, false, true, false));
        assert_eq!(answers(Carried::Battery(3)), (Some(3), true, false, false));
        assert_eq!(answers(Carried::Artefact), (None, false, false, true));
    }
}
