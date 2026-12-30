//! Movie identity is local to the game. A closed view can be replaced at
//! the same address. An in-flight draw holds the previous allocation only.
#![forbid(unsafe_code)]

use crate::{CursorAtlas, Delivery, Frame, Movie, Update, Viewport, screen::Screen};
use std::{
    collections::HashMap,
    num::NonZeroU32,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ViewId(NonZeroU32);
impl ViewId {
    pub fn new(cookie: u32) -> Option<Self> {
        NonZeroU32::new(cookie).map(Self)
    }
}

#[derive(Default)]
pub struct Layers {
    views: Mutex<HashMap<ViewId, Arc<View>>>,
}

struct View {
    #[cfg(windows)]
    pipeline: crate::d3d11::Pipeline,
    source: Source,
}

enum Source {
    Cursor(Cursor),
    Screen(Screen),
}

struct Cursor {
    bytes: Box<[u8]>,
    state: Mutex<Pointer>,
    cache: Mutex<Tiles>,
}

#[derive(Clone, Copy)]
struct Pointer {
    x: f32,
    y: f32,
    selection: u32,
}

enum Tiles {
    Empty,
    Baked(Viewport, CursorAtlas),
    Failed(Viewport),
}

pub struct Layer {
    pub kind: Movie,
    owner: Arc<View>,
    pub frame: Frame,
    pub origin: (i32, i32),
}

impl Layer {
    /// Activate input only on the exact view whose first frame was
    /// displayed, even if its identity has already been reused.
    pub fn displayed(&self) -> crate::Result<()> {
        match &self.owner.source {
            Source::Cursor(_) => Ok(()),
            Source::Screen(screen) => screen.displayed(&self.frame),
        }
    }

    #[cfg(windows)]
    pub(crate) fn pipeline(&self) -> &crate::d3d11::Pipeline {
        &self.owner.pipeline
    }
}

impl Layers {
    /// Only take ownership of movies for which the entire native update
    /// path is connected. Other movies remain under the original renderer.
    pub fn open(&self, id: ViewId, path: &[u8], data: &[u8]) -> bool {
        self.close(id);
        if Movie::from_path(path) != Some(Movie::Cursor)
            || !(14..=1024 * 1024).contains(&data.len())
        {
            return false;
        }
        let cursor = Cursor {
            bytes: data.into(),
            state: Mutex::new(Pointer {
                x: 0.,
                y: 0.,
                selection: 1,
            }),
            cache: Mutex::new(Tiles::Empty),
        };
        self.insert(id, Source::Cursor(cursor))
    }

    /// Opt in one more movie for side-by-side operation with the legacy
    /// game. Its input, display and clock remain local to this instance.
    pub fn open_screen(&self, id: ViewId, kind: Movie, data: &[u8]) -> bool {
        self.close(id);
        if kind == Movie::Cursor || !(14..=crate::movie::MAX_BYTES).contains(&data.len()) {
            return false;
        }
        let Ok(screen) = Screen::spawn(kind, data) else {
            return false;
        };
        self.insert(id, Source::Screen(screen))
    }

    pub fn open_login(&self, id: ViewId, data: &[u8]) -> bool {
        self.interactive(id, data, Screen::login)
    }

    /// Mount the document and verify its first frame while refusal is
    /// still possible. An independent player is the sole input owner from
    /// the beginning. Subsequent viewport changes reuse the same stage.
    pub fn create_screen(&self, id: ViewId, kind: Movie, data: &[u8], size: Viewport) -> bool {
        self.close(id);
        if !(14..=crate::movie::MAX_BYTES).contains(&data.len()) {
            return false;
        }
        let Ok(screen) = Screen::create(kind, data, size) else {
            return false;
        };
        self.insert(id, Source::Screen(screen))
    }

    pub fn restart(&self, id: ViewId) {
        if let Some(view) = self.view(id)
            && let Source::Screen(screen) = &view.source
            && screen.restart().is_err()
        {
            self.retire(id, &view);
        }
    }

    pub fn save_selected(&self, id: ViewId) -> Option<bool> {
        match &self.view(id)?.source {
            Source::Screen(screen) => screen.save_selected(),
            Source::Cursor(_) => None,
        }
    }

    pub fn open_replay(&self, id: ViewId, data: &[u8]) -> bool {
        self.interactive(id, data, Screen::replay)
    }

    fn interactive(
        &self,
        id: ViewId,
        data: &[u8],
        start: fn(&[u8]) -> crate::Result<Screen>,
    ) -> bool {
        self.close(id);
        if !(14..=crate::movie::MAX_BYTES).contains(&data.len()) {
            return false;
        }
        let Ok(screen) = start(data) else {
            return false;
        };
        self.insert(id, Source::Screen(screen))
    }

    fn insert(&self, id: ViewId, source: Source) -> bool {
        let view = Arc::new(View {
            #[cfg(windows)]
            pipeline: Default::default(),
            source,
        });
        let Ok(mut views) = self.views.lock() else {
            return false;
        };
        let old = views.insert(id, view);
        drop(views);
        drop(old);
        true
    }

    pub fn close(&self, id: ViewId) -> bool {
        // Release the last graphics resources outside the registry lock.
        let removed = self
            .views
            .lock()
            .ok()
            .and_then(|mut views| views.remove(&id));
        removed.is_some()
    }

    fn view(&self, id: ViewId) -> Option<Arc<View>> {
        self.views.lock().ok()?.get(&id).cloned()
    }

    fn retire(&self, id: ViewId, view: &Arc<View>) {
        if let Ok(mut views) = self.views.lock()
            && views
                .get(&id)
                .is_some_and(|active| Arc::ptr_eq(active, view))
        {
            // The caller still holds this allocation outside the lock.
            views.remove(&id);
        }
    }

    pub fn update(&self, id: ViewId, update: Update) -> Option<Delivery> {
        let view = self.view(id)?;
        let Source::Screen(screen) = &view.source else {
            return None;
        };
        match screen.update(update) {
            Ok(delivery) => Some(delivery),
            Err(error) => {
                #[cfg(windows)]
                crate::trace::failed(screen.kind, &error);
                #[cfg(not(windows))]
                let _ = error;
                self.retire(id, &view);
                None
            }
        }
    }

    pub fn next_login(&self, id: ViewId) -> Option<ui_abi::LoginAction> {
        match &self.view(id)?.source {
            Source::Screen(screen) => screen.next_login(),
            Source::Cursor(_) => None,
        }
    }

    pub fn next_replay(&self, id: ViewId) -> Option<ui_abi::ReplayAction> {
        match &self.view(id)?.source {
            Source::Screen(screen) => screen.next_replay(),
            Source::Cursor(_) => None,
        }
    }

    pub fn next_game(&self, id: ViewId) -> Option<crate::game::Request> {
        match &self.view(id)?.source {
            Source::Screen(screen) => screen.next_game(),
            Source::Cursor(_) => None,
        }
    }

    pub fn query(
        &self,
        id: ViewId,
        query: crate::Query,
        dispatch: impl FnMut(crate::game::Request),
    ) -> Option<crate::Answer> {
        match &self.view(id)?.source {
            Source::Screen(screen) => screen.query(query, dispatch),
            Source::Cursor(_) => None,
        }
    }

    pub fn pointer(&self, id: ViewId, x: f32, y: f32) -> bool {
        if let Some(view) = self.view(id)
            && let Source::Cursor(cursor) = &view.source
            && let Ok(mut state) = cursor.state.lock()
        {
            state.x = x;
            state.y = y;
            true
        } else {
            false
        }
    }

    pub fn select(&self, id: ViewId, selection: u32) -> bool {
        if let Some(view) = self.view(id)
            && let Source::Cursor(cursor) = &view.source
            && let Ok(mut state) = cursor.state.lock()
        {
            state.selection = selection;
            true
        } else {
            false
        }
    }

    pub fn draw(&self, id: ViewId, viewport: Viewport) -> Option<Layer> {
        self.try_draw(id, viewport).ok().flatten()
    }

    /// A resized view can be waiting for its first correctly sized
    /// frame. That is different from losing the worker or the stream.
    pub(crate) fn try_draw(&self, id: ViewId, viewport: Viewport) -> crate::Result<Option<Layer>> {
        let view = self.view(id).ok_or(crate::Error::Unavailable)?;
        let (frame, origin) = match &view.source {
            Source::Cursor(cursor) => match cursor.draw(viewport) {
                Some(placed) => placed,
                None => return Ok(None),
            },
            Source::Screen(screen) => match screen.frame(viewport) {
                Ok(Some(frame)) => (frame, (0, 0)),
                Ok(None) => return Ok(None),
                Err(error) => {
                    self.retire(id, &view);
                    return Err(error);
                }
            },
        };
        Ok(Some(Layer {
            kind: match &view.source {
                Source::Cursor(_) => Movie::Cursor,
                Source::Screen(screen) => screen.kind,
            },
            owner: view,
            frame,
            origin,
        }))
    }
}

impl Cursor {
    fn draw(&self, viewport: Viewport) -> Option<(Frame, (i32, i32))> {
        // Neither the registry lock nor the pointer lock spans a movie
        // load, VM call or GPU submission. Only a render needs these tiles.
        let mut tiles = self.cache.try_lock().ok()?;
        match &*tiles {
            Tiles::Baked(size, _) if *size == viewport => (),
            Tiles::Failed(size) if *size == viewport => return None,
            _ => {
                *tiles = match CursorAtlas::bake(&self.bytes, viewport) {
                    Ok(atlas) => Tiles::Baked(viewport, atlas),
                    Err(_) => Tiles::Failed(viewport),
                };
            }
        }
        let Tiles::Baked(_, atlas) = &*tiles else {
            return None;
        };
        let pointer = *self.state.lock().ok()?;
        let (frame, origin) = atlas.place(pointer.selection, pointer.x, pointer.y)?;
        Some((frame.clone(), origin))
    }
}
