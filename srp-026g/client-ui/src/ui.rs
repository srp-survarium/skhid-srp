//! Native screens. The mounted files supply artwork, fonts and authored
//! placements. Each view binds those names to compiled Rust controls and
//! owns their state until it is closed or restarted.
#![forbid(unsafe_code)]

mod arrays;
pub(crate) mod art;
mod builtins;
mod data;
mod dispatch;
mod display;
mod events;
mod exchange;
mod geometry;
mod graphics;
mod input;
mod labels;
mod library;
mod native;
mod store;
mod strings;
mod text;
mod timers;
mod values;

use rustc_hash::FxHashMap;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui_model::{
    Builtin, Comparison, Fault, Handler, Id, Kind, Member, Name, Panel, Reply, Text, Ui,
    Value as V,
    Value::{Flag, Null, Number, Object, Undefined},
};

use crate::{Connection, Movie, Viewport, callbacks::Driver, render::Raster};
pub(crate) use arrays::order;
use display::Display;
use events::Listener;
pub use events::unhandled_errors;
pub use exchange::PanelIcon;
pub(crate) use exchange::{ControlPath, Element, Request};
pub(crate) use geometry::PointerPixel;
use graphics::Image;
use library::{Library, Scope};
pub use native::NodeView;
#[cfg(test)]
pub(crate) use native::Open;
pub(crate) use native::{
    Act, Area, Canvas, Clip, Cutout, Edited, Face, Glow, Grain, Height, Input, Item, Label,
    Letters, Lines, Moment, Pen, Point, Run, Scene, Screen, Section, Selection, Shadow, Shadows,
    Sheet, SheetCell, Stop, Stroke, Symbol, Then, Tint, Told, Touch, TweenStart,
};
use store::{Body, Callback, Node, Replace, Store};

pub(crate) const HAS_GAME_DATA: bool = data::MOUNTED;

const MAX_STRING: usize = 4 * 1024 * 1024;
const MAX_LIST: usize = 1 << 20;
const MAX_CALLS: u32 = 4_000_000;
const MAX_DEPTH: u32 = 256;

fn arg(args: &[V], index: usize) -> V {
    V::arg(args, index)
}

/// The movie thread exclusively owns the view. Nested synchronous replies
/// share its call budget. Only the outer frame may collect dead controls.
pub(crate) struct View {
    movie: Movie,
    library: Library,
    lobby: Option<ui_model::Lobby>,
    screen: RefCell<Option<Box<dyn Screen>>>,
    store: RefCell<Store>,
    art: art::Art,
    renderer: RefCell<Raster>,
    viewport: Cell<Viewport>,
    stage: Id,
    root: Id,
    /// The node whose scale is the size of the art's unit on the screen.
    art_space: Cell<Id>,
    callbacks: Driver,
    timers: RefCell<timers::Clock>,
    broadcasts: events::Broadcasts,
    input: input::State,
    timeline: display::Timeline,
    invalidation: Cell<Invalidation>,
    depth: Cell<u32>,
    random: Cell<u32>,
    left: Cell<u32>,
    diagnostics: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Invalidation {
    #[default]
    Clean,
    Pending,
}

impl View {
    /// At this point nothing in the calling engine owns a control handle.
    /// The public interface uses owned data, including for synchronous
    /// replies. An outstanding borrow would prevent this exclusive access.
    pub fn begin(&mut self) {
        self.left.set(MAX_CALLS);
        debug_assert_eq!(self.depth.get(), 0);
        if let Some(pass) = self.store.get_mut().due() {
            self.collect(pass);
        }
    }

    fn collect(&mut self, pass: store::Pass) {
        let mut roots = [self.stage, self.root, self.art_space.get()]
            .map(Object)
            .to_vec();
        self.timers.get_mut().trace(&mut roots);
        self.timeline.trace(&mut roots);
        self.input.trace(&mut roots);
        self.store.get_mut().collect(pass, roots);
        self.timeline.retain(|id| self.store.borrow().live(id));
        self.broadcasts.retain(|id| self.store.borrow().live(id));
    }

    #[cfg_attr(debug_assertions, track_caller)]
    fn checked(&self, receiver: V, key: Name, result: Reply) -> Reply {
        if self.diagnostics
            && let Err(fault) = result
        {
            let at = std::panic::Location::caller();
            eprintln!(
                "ui {:?} {}.{key} {fault:?} {at}",
                self.movie,
                self.class_of(receiver)
            );
        }
        result
    }

    fn exhaust(&self) {
        self.left.set(0);
    }

    fn nested(&self, name: Name, scope: Scope, f: impl FnOnce() -> Reply) -> Reply {
        self.iteration()?;
        let depth = self.depth.get();
        if depth >= MAX_DEPTH {
            return Err(Fault::Limit);
        }
        self.depth.set(depth + 1);
        let outcome = f();
        self.depth.set(depth);
        if self.diagnostics
            && let Err(fault) = outcome
        {
            // Only compile-time names. Values, dynamic keys and input may
            // contain credentials or private chat.
            eprintln!(
                "ui {:?} {depth} {}.{name} {fault:?}",
                self.movie,
                scope.name()
            );
        }
        outcome
    }
}

impl Ui for View {
    fn controller(&self, owner: V) -> Reply<Rc<ui_model::Controller>> {
        self.store
            .borrow_mut()
            .controller(owner.id().ok_or(Fault::Target)?, &self.library)
    }

    fn install_translations(&self, dictionary: V) -> Reply {
        self.set_language(dictionary)
    }

    fn watch_caption(&self, target: V, key: V, destination: ui_model::Caption) -> Reply {
        self.watch(target, key, destination)
    }

    fn translated(&self, key: V) -> V {
        self.translation(key)
    }

    fn formatted(&self, args: &[V]) -> Reply {
        self.translate_args(args)
    }

    fn lobby(&self) -> Reply<&ui_model::Lobby> {
        self.lobby.as_ref().ok_or(Fault::Target)
    }

    fn elapsed(&self) -> std::time::Duration {
        View::elapsed(self)
    }

    fn label(&self, value: V) -> Rc<str> {
        self.describe(value)
    }

    fn text(&self, s: &str) -> V {
        V::Text(self.store.borrow_mut().intern(s))
    }

    fn string(&self, value: V) -> V {
        if let V::Text(_) = value {
            return value;
        }
        self.text(&self.describe(value))
    }

    fn number(&self, value: V) -> f64 {
        self.to_number(value)
    }
    fn truth(&self, value: V) -> bool {
        self.to_bool(value)
    }
    fn coerce(&self, value: V, kind: Kind) -> V {
        self.typed(value, kind)
    }
    fn plus(&self, left: V, right: V) -> V {
        self.sum(left, right)
    }
    fn equals(&self, left: V, right: V) -> bool {
        self.equal(left, right)
    }
    fn compare(&self, left: V, right: V, op: Comparison) -> bool {
        self.ordering(left, right, op)
    }
    fn class(&self, name: Name) -> Reply {
        self.shared(name)
    }
    fn is(&self, value: V, class: V) -> bool {
        self.class_name(class)
            .is_some_and(|name| self.is_class(value, name))
    }
    fn type_of(&self, value: V) -> V {
        self.category(value)
    }

    fn list(&self, items: &[V]) -> V {
        self.array(items.to_vec())
    }

    fn elements(&self, list: V) -> Reply<Vec<V>> {
        self.items(list).ok_or(Fault::Argument)
    }

    fn record(&self, fields: &[(Name, V)]) -> V {
        self.row("Object", fields)
    }

    fn picture(&self, class: V) -> Reply {
        let name = self.class_name(class).ok_or(Fault::Argument)?;
        self.show_picture(data::picture(name).ok_or(Fault::Artwork)?)
    }

    fn pattern(&self, expression: Name, flags: Name) -> Reply {
        if let Some(&re) = self.store.borrow().patterns.get(&(expression, flags)) {
            return Ok(re);
        }
        let pattern = regex::RegexBuilder::new(expression)
            .case_insensitive(flags.contains('i'))
            .multi_line(flags.contains('m'))
            .build()
            .map_err(|_| Fault::Argument)?;
        let mode = if flags.contains('g') {
            Replace::All
        } else {
            Replace::First
        };
        let re = self.allocate("RegExp", Body::Pattern(pattern, mode));
        self.store
            .borrow_mut()
            .patterns
            .insert((expression, flags), re);
        Ok(re)
    }

    fn keys(&self, target: V) -> Reply<Vec<V>> {
        self.enumerate(target)
    }
    fn has(&self, key: V, target: V) -> bool {
        self.contains(target, key)
    }
    fn remove(&self, target: V, key: V) -> Reply {
        self.delete(target, key)
    }
    fn get(&self, target: V, name: Name) -> Reply {
        self.checked(target, name, self.read_key(target, name))
    }
    fn set(&self, target: V, name: Name, value: V) -> Reply {
        self.checked(target, name, self.write_key(target, name, value))
    }
    fn at(&self, target: V, index: V) -> Reply {
        self.checked(target, "<index>", self.keyed(target, index))
    }
    fn put(&self, target: V, index: V, value: V) -> Reply {
        self.checked(target, "<assign>", self.assign(target, index, value))
    }
    fn base_get(&self, target: V, parent: Name, name: Name) -> Reply {
        self.read(target, Scope::Instance(parent), name)
    }
    fn base_set(&self, target: V, parent: Name, name: Name, value: V) -> Reply {
        self.write(target, Scope::Instance(parent), name, value)
    }

    fn bind(&self, scope: V, callback: Handler) -> V {
        self.allocate(
            "Function",
            Body::Function(Callback::Compiled(scope, callback)),
        )
    }

    fn call(&self, callback: V, args: &[V]) -> Reply {
        self.checked(callback, "<call>", self.run_callback(callback, args))
    }
    fn send(&self, target: V, name: Name, args: &[V]) -> Reply {
        self.checked(target, name, self.send_key(target, name, args))
    }
    fn base_send(&self, target: V, parent: Name, name: Name, args: &[V]) -> Reply {
        self.invoke(target, Scope::Instance(parent), name, args)
    }

    fn construct(&self, class: V, args: &[V]) -> Reply {
        let name = self.class_name(class).ok_or(Fault::UnknownClass)?;
        self.nested("<new>", Scope::Shared(name), || {
            self.instantiate(name, args)
        })
    }

    fn base_init(&self, target: V, parent: Name, args: &[V]) -> Reply {
        self.create(target, parent, args)
    }

    fn builtin(&self, op: Builtin, args: &[V]) -> Reply {
        self.global(op, args)
    }

    fn iteration(&self) -> Reply<()> {
        self.left
            .set(self.left.get().checked_sub(1).ok_or(Fault::Limit)?);
        Ok(())
    }
}
