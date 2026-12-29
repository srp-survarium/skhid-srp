//! Which movies have a screen of their own, and the view's side of one.
//! The others still run the panels converted from their scripts.
use super::*;
pub use display::scene::NodeView;
pub(crate) use display::scene::{
    Canvas, Clip, Item, Label, Moment, Pen, Scene, Symbol, Tint, TweenStart,
};
#[allow(unused_imports, reason = "for the screens in work")]
pub(crate) use display::scene::{Section, Then};

/// A movie's screen. It owns its state, and the view calls it for each
/// thing that can change that state. It never calls into the view's
/// dispatch, so no call of the game can reach it while it runs.
pub(crate) trait Screen {
    /// A call of the game by its path under the root. A call the screen
    /// does not have is refused, as the movie refused a missing function.
    fn call(&mut self, scene: &Scene<'_>, path: &str, args: &[crate::Value])
    -> Reply<crate::Value>;
    /// A value the game writes into the movie, by its path under the root.
    fn set(&mut self, _: &Scene<'_>, _path: &str, _: &crate::Value) -> Reply<()> {
        Err(Fault::Target)
    }
    /// The window has another size.
    fn resize(&mut self, _: &Scene<'_>) -> Reply<()> {
        Ok(())
    }
    /// A frame of the movie is due, before its authored clips step.
    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()>;
    /// The view's clock moved.
    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()>;
}

pub(crate) type Open = fn(&Scene<'_>) -> Reply<Box<dyn Screen>>;

/// What a movie runs.
pub(super) enum Program {
    Panels(&'static [Panel]),
    /// A screen being written. Players still get the panels, and tests
    /// open both to compare them. Its last change deletes the panels.
    InWork(&'static [Panel], Open),
    Screen(Open),
}

/// Which of a movie's programs a view opens.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Run {
    Shipped,
    InWork,
    /// A test's own screen over the movie's art.
    #[cfg(test)]
    Trial(Open),
}

pub(super) enum Chosen {
    Panels(&'static [Panel]),
    Screen(Open),
}

impl Program {
    /// `None` when the movie has no screen to open yet.
    pub(super) fn choose(self, run: Run) -> Option<Chosen> {
        match (self, run) {
            (Self::Panels(panels) | Self::InWork(panels, _), Run::Shipped) => {
                Some(Chosen::Panels(panels))
            }
            #[cfg(test)]
            (_, Run::Trial(open)) => Some(Chosen::Screen(open)),
            (Self::InWork(_, open), Run::InWork) | (Self::Screen(open), _) => {
                Some(Chosen::Screen(open))
            }
            (Self::Panels(_), Run::InWork) => None,
        }
    }
}

pub(super) fn program(movie: Movie) -> Program {
    use Program::Panels;
    match movie {
        Movie::PlayerIcons => Program::Screen(crate::native::player_icons::open),
        Movie::Cursor => Panels(ui_panels::CURSOR),
        Movie::Hud => Program::InWork(ui_panels::HUD, crate::native::hud::open),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_keep_the_huds_panels_while_a_part_is_missing() {
        let shipped = program(Movie::Hud).choose(Run::Shipped);
        let panels = matches!(shipped, Some(Chosen::Panels(_)));
        assert!(panels || crate::native::hud::MISSING == 0);
    }
}
