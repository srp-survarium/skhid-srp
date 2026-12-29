use super::super::action::Call;
use super::super::ids::{DictId, ItemId};
use super::super::inventory::message::Side;
use ui_model::range::{PAGE, Request};

/// The gun to try. `ui_model::range::Request::parse` takes its text.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Gun {
    pub gun: DictId,
    /// The account's own, with its camouflage and modifications.
    pub own: Option<ItemId>,
    pub scope: Option<DictId>,
    pub muzzle: Option<DictId>,
    pub grip: Option<DictId>,
    pub second_sight: Option<(DictId, Side)>,
    /// `None` for the gun's usual round.
    pub round: Option<DictId>,
    pub parts: Vec<DictId>,
}

impl Gun {
    /// `SR1;<gun>;<item>;<scope>;<muzzle>;<grip>;<second>;<side>;<round>;<parts>`,
    /// 0 for none, `,` between parts.
    pub fn text(&self) -> String {
        let dict = |dict: Option<DictId>| dict.map_or(0, DictId::get);
        let (second, side) = match self.second_sight {
            None => (0, 0),
            Some((sight, side)) => (sight.get(), side.code()),
        };
        let parts: Vec<_> = self
            .parts
            .iter()
            .map(|part| part.get().to_string())
            .collect();
        format!(
            "SR1;{};{};{};{};{};{second};{side};{};{}",
            self.gun.get(),
            self.own.map_or(0, |item| item.0.get()),
            dict(self.scope),
            dict(self.muzzle),
            dict(self.grip),
            dict(self.round),
            parts.join(",")
        )
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// The build asked for, `SR1;...`.
    Start(String),
    Poll,
    /// The range is played on the player's own machine: its host starts.
    StartHost,
}

impl Action {
    /// The launch's own actions that ask something of the game.
    pub fn step(step: ui_model::range::Action<'_>) -> Option<Self> {
        match step {
            ui_model::range::Action::Ask(request) => Some(request.into()),
            ui_model::range::Action::Poll => Some(Self::Poll),
            ui_model::range::Action::OpenLink => Some(Self::StartHost),
            _ => None,
        }
    }

    pub fn call(&self) -> Call {
        match self {
            Self::Start(request) => Call::new("find_players", [request.as_str().into()]),
            Self::Poll => Call::ask(PAGE),
            Self::StartHost => Call::bare("video_tutorial_link_clicked"),
        }
    }
}

impl From<Request<'_>> for Action {
    fn from(request: Request<'_>) -> Self {
        Self::Start(request.text().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::{dict, item};
    use super::*;

    /// The text `shooting_range` expects, and one with everything.
    #[test]
    fn a_gun_is_a_request_the_launch_takes() {
        let plain = Gun {
            gun: dict(363),
            own: Some(item(13)),
            scope: None,
            muzzle: None,
            grip: None,
            second_sight: None,
            round: Some(dict(369)),
            parts: vec![],
        };
        assert_eq!(plain.text(), "SR1;363;13;0;0;0;0;0;369;");
        let full = Gun {
            own: None,
            scope: Some(dict(69)),
            second_sight: Some((dict(2206), Side::Right)),
            parts: vec![dict(801), dict(805)],
            ..plain
        };
        let text = full.text();
        assert_eq!(text, "SR1;363;0;69;0;0;2206;1;369;801,805");
        let request = Request::parse(&text).unwrap();
        assert_eq!(Action::from(request), Action::Start(text));
    }
}
