//! Which movies have a screen of their own, and the view's side of one.
//! The others still run the panels converted from their scripts.
use super::*;
pub use display::scene::NodeView;
pub(crate) use display::scene::{Canvas, Clip, Item, Label, Pen, Scene, Symbol, Tint};

/// A movie's screen. It owns its state, and the view calls it for each
/// thing that can change that state. It never calls into the view's
/// dispatch, so no call of the game can reach it while it runs.
pub(crate) trait Screen {
    /// A call of the game by its path under the root. A call the screen
    /// does not have is refused, as the movie refused a missing function.
    fn call(&mut self, scene: &Scene<'_>, path: &str, args: &[crate::Value])
    -> Reply<crate::Value>;
    /// A frame of the movie is due, before its authored clips step.
    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()>;
    /// The view's clock moved.
    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()>;
}

pub(super) enum Program {
    Panels(&'static [Panel]),
    Screen(fn(&Scene<'_>) -> Reply<Box<dyn Screen>>),
}

pub(super) fn program(movie: Movie) -> Program {
    use Program::Panels;
    match movie {
        Movie::PlayerIcons => Program::Screen(crate::native::player_icons::open),
        Movie::Cursor => Panels(ui_panels::CURSOR),
        Movie::Hud => Panels(ui_panels::HUD),
        Movie::LobbyMenu => Panels(ui_panels::LOBBY_MENU),
        Movie::LoginMenu => Panels(ui_panels::LOGIN_MENU),
        Movie::MainMenu => Panels(ui_panels::MAIN_MENU),
        Movie::DebugAnimations => Panels(ui_panels::DEBUG_ANIMATIONS),
        Movie::ReplayPlayer => Panels(ui_panels::REPLAY_PLAYER),
    }
}

impl View {
    /// `None` for a movie that runs panels.
    pub(super) fn screen<T>(
        &self,
        run: impl FnOnce(&mut dyn Screen, &Scene<'_>) -> Reply<T>,
    ) -> Option<Reply<T>> {
        let mut screen = self.screen.borrow_mut();
        Some(run(screen.as_deref_mut()?, &Scene(self)))
    }
}
