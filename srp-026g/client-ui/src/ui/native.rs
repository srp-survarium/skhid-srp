//! Which movies have a screen of their own, and the view's side of one.
//! The others still run the panels converted from their scripts.
use super::*;
pub use display::scene::NodeView;
pub(crate) use display::scene::{
    Area, Canvas, Clip, Cutout, Glow, Grain, Item, Label, Moment, Pen, Point, Scene, Section,
    Shadow, Shadows, Sheet, SheetCell, Stop, Symbol, Then, Tint, TweenStart,
};
pub(crate) use input::{Act, Input, Stroke, Touch};
pub(crate) use text::{Edited, Face, Height, Letters, Lines, Selection};

/// What the game does to a movie, by a path under its root. An array the
/// game only gave members to is the object it is read as.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Told<'a> {
    Call(&'a str, &'a [crate::Value]),
    Set(&'a str, &'a crate::Value),
}

impl Told<'_> {
    /// `None` for a request that tells the movie nothing.
    pub(super) fn hear<T>(
        request: &Request<'_>,
        hear: impl FnOnce(Told<'_>) -> Reply<T>,
    ) -> Option<Reply<T>> {
        let (Request::Invoke(path, payload) | Request::Set(path, payload)) = request else {
            return None;
        };
        let Some(values) = payload.records() else {
            return Some(Err(Fault::Argument));
        };
        Some(match (request, &*values) {
            (Request::Invoke(..), args) => hear(Told::Call(path.name(), args)),
            (_, [value]) => hear(Told::Set(path.name(), value)),
            _ => Err(Fault::Argument),
        })
    }
}

/// A movie's screen. It owns its state, and the view calls it for each
/// thing that can change that state. It never calls into the view's
/// dispatch, so no call of the game can reach it while it runs: what it
/// asks of the game returns as an `Answer` it applies itself.
pub(crate) trait Screen {
    /// A call of the game by its path under the root. A call the screen
    /// does not have is refused, as the movie refused a missing function.
    fn call(&mut self, scene: &Scene<'_>, path: &str, args: &[crate::Value])
    -> Reply<crate::Value>;
    /// A value the game writes into the movie.
    fn set(&mut self, _: &Scene<'_>, _path: &str, _: &crate::Value) -> Reply<()> {
        Err(Fault::Target)
    }
    /// A value the game reads from the movie.
    fn get(&self, _path: &str) -> Reply<crate::Value> {
        Err(Fault::Target)
    }
    /// The player did something. Whether the movie had a use for it.
    fn input(&mut self, _: &Scene<'_>, _: Input<'_>) -> Reply<bool> {
        Ok(false)
    }
    /// The window has another size.
    fn resize(&mut self, _: &Scene<'_>) -> Reply<()> {
        Ok(())
    }
    /// A frame of the movie is due, before its authored clips step.
    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()>;
    /// The view's clock moved.
    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()>;
    /// A frame is over. What is under a resting pointer may have moved.
    fn settle(&mut self, _: &Scene<'_>) -> Reply<()> {
        Ok(())
    }
    /// The controls a test or a probe may point at now, by the names it
    /// knows them under.
    fn controls(&self) -> Vec<(crate::Control, Item)> {
        Vec::new()
    }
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
        Movie::LobbyMenu => Program::InWork(ui_panels::LOBBY_MENU, crate::native::lobby_menu::open),
        Movie::LoginMenu => Program::Screen(crate::native::login_menu::open),
        Movie::MainMenu => Panels(ui_panels::MAIN_MENU),
        Movie::ReplayPlayer => Panels(ui_panels::REPLAY_PLAYER),
    }
}

impl View {
    /// `None` for a movie that runs panels, and for what the view answers
    /// the same way for both.
    pub(super) fn screen_request(&self, request: &Request<'_>) -> Option<Reply<crate::Value>> {
        if matches!(request, Request::CanCopy | Request::CanPaste) {
            return None;
        }
        self.screen(|screen, scene| {
            if let Request::Get(path) = request {
                return screen.get(path.name());
            }
            Told::hear(request, |told| match told {
                Told::Call(path, args) => screen.call(scene, path, args),
                Told::Set(path, value) => screen
                    .set(scene, path, value)
                    .map(|()| crate::Value::Undefined),
            })
            .unwrap_or(Err(Fault::Target))
        })
    }

    /// Where a screen's controls are in the window. `None` for a movie
    /// that runs panels.
    pub(crate) fn screen_controls(&self) -> Option<Reply<Vec<crate::ControlPoint>>> {
        self.screen(|screen, scene| {
            Ok(screen
                .controls()
                .into_iter()
                .filter_map(|(control, item)| scene.control_point(control, item))
                .collect())
        })
    }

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
