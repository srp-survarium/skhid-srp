//! What the game asks the lobby and waits for. The host asks each at
//! once, `Query`, after the calls that came before it.
use super::wire::none;
use crate::Value;
use crate::game::TabId;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Question {
    /// A text box has the keys: they are not the game's.
    Typing,
    /// The pointer is on the interface, not on the 3D scene.
    PointerOver,
    /// Esc is the lobby's. Asked once a press, before `shell::Escape`.
    ActiveWindow,
    /// The interface is hidden. Asked at every key.
    Hidden,
    /// The conversation a private line is for, also while one is sent.
    ActiveTab,
}

/// Who answers them, each with its own type.
pub(crate) trait Answers {
    fn typing(&self) -> bool;
    fn pointer_over(&self) -> bool;
    /// The Esc that was handled is forgotten by asking.
    fn active_window(&mut self) -> bool;
    fn hidden(&self) -> bool;
    /// `None` before the first tab is there.
    fn active_tab(&self) -> Option<TabId>;
}

impl Question {
    pub const ALL: [Self; 5] = [
        Self::Typing,
        Self::PointerOver,
        Self::ActiveWindow,
        Self::Hidden,
        Self::ActiveTab,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Typing => "is_typing",
            Self::PointerOver => "get_mouse_over",
            Self::ActiveWindow => "has_active_window",
            Self::Hidden => "interface_hidden",
            Self::ActiveTab => "active_tab_id",
        }
    }

    /// `None` for a call that asks nothing.
    pub fn parse(path: &str, args: &[Value]) -> Option<Reply<Self>> {
        Self::ALL
            .into_iter()
            .find(|question| question.name() == path)
            .map(|question| none(args, question))
    }

    /// Refused, as the movie failed, when there is nothing to answer.
    pub fn ask(self, lobby: &mut impl Answers) -> Reply<Value> {
        Ok(match self {
            Self::Typing => lobby.typing().into(),
            Self::PointerOver => lobby.pointer_over().into(),
            Self::ActiveWindow => lobby.active_window().into(),
            Self::Hidden => lobby.hidden().into(),
            Self::ActiveTab => lobby.active_tab().ok_or(Fault::Target)?.get().into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lobby {
        escapes: u32,
    }

    impl Answers for Lobby {
        fn typing(&self) -> bool {
            true
        }
        fn pointer_over(&self) -> bool {
            false
        }
        fn active_window(&mut self) -> bool {
            self.escapes += 1;
            self.escapes == 1
        }
        fn hidden(&self) -> bool {
            false
        }
        fn active_tab(&self) -> Option<TabId> {
            (self.escapes < 3).then_some(TabId(37))
        }
    }

    /// The names are those `Query::run` asks by, and the types those it takes.
    #[test]
    fn each_question_has_one_answer_of_its_type() {
        let mut lobby = Lobby { escapes: 0 };
        let mut ask = |path| Question::parse(path, &[]).unwrap().unwrap().ask(&mut lobby);
        assert_eq!(ask("is_typing"), Ok(true.into()));
        assert_eq!(ask("get_mouse_over"), Ok(false.into()));
        assert_eq!(ask("interface_hidden"), Ok(false.into()));
        assert_eq!(ask("has_active_window"), Ok(true.into()));
        assert_eq!(ask("has_active_window"), Ok(false.into()));
        assert_eq!(ask("active_tab_id"), Ok(37u32.into()));
        assert_eq!(ask("has_active_window"), Ok(false.into()));
        assert_eq!(ask("active_tab_id"), Err(Fault::Target));
        assert_eq!(Question::parse("close_active_window", &[]), None);
        assert_eq!(
            Question::parse("is_typing", &[true.into()]),
            Some(Err(Fault::Argument))
        );
    }
}
