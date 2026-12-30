use super::super::action::Call;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Settings,
    Quit,
    KnowledgeBase,
    /// The link under the bar, and its cross.
    OpenReplayLink,
    HideReplayLink,
}

impl Action {
    pub fn call(&self) -> Call {
        Call::bare(match self {
            Self::Settings => "show_settings",
            Self::Quit => "power_off_button_click",
            Self::KnowledgeBase => "go_to_knowledge_base",
            Self::OpenReplayLink => "video_tutorial_link_clicked",
            Self::HideReplayLink => "video_tutorial_hide_clicked",
        })
    }
}
