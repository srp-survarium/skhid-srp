//! The game's side of a movie instance.
#![forbid(unsafe_code)]

mod timeline;

use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use ruffle_core::{
    FloatDuration, LoadBehavior, Player, PlayerBuilder, PlayerEvent, StageAlign, StageScaleMode,
    ViewportDimensions, backend::navigator::NullExecutor, config::Letterbox,
    context::UpdateContext, external::ExternalInterfaceProvider,
};

use crate::{
    Error, Frame, Movie, Result, Value,
    desktop::{self, Clipboard, Desktop},
    render::{Output, Raster},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Viewport {
    width: u32,
    height: u32,
}

impl Viewport {
    // Limit both the longest side and the area of a single surface.
    pub fn new(width: u32, height: u32) -> Option<Self> {
        ((1..=16384).contains(&width)
            && (1..=16384).contains(&height)
            && width * height <= 8192 * 4320)
            .then_some(Self { width, height })
    }

    pub fn dimensions(self) -> (u32, u32) {
        (self.width, self.height)
    }
}

/// A synchronous ExternalInterface call. Keep calls within the owner of the
/// active view. Arguments can include sign-in data and must not be logged.
pub trait Callbacks {
    fn call(&self, name: &str, args: &[Value]) -> Value;

    fn take_replies(&self) -> Vec<crate::Reply> {
        Vec::new()
    }
    fn reply_failed(&self) {}
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    Chat,
    Relocate,
}

pub enum ElementTarget {
    Path { path: String, enabled: bool },
    Indexed { method: String, index: u32 },
}

// Use the same fixed names as SkhidMoviePort.controls. Each name is
// independent of display order, translation and the SWF's child labels.
macro_rules! controls {
    ($($name:ident,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Control { $($name,)* }

        impl Control {
            fn parse(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($name) => Some(Self::$name),)*
                    _ => None,
                }
            }
        }
    };
}

controls! {
    Settings,
    Power,
    Inventory,
    Shop,
    Weapon,
    RangeEntry,
    RangeGo,
    Back,
    Options,
    Quit,
    SignIn,
    TermsText,
    ReadToEnd,
    Leave,
    Equipped,
    Confirm,
    Cancel,
    CloseSettings,
    MatchSettings,
    VersusBots,
    PlayBots,
    CloseResults,
    DragIcon,
    GameplayTab,
    ControlsTab,
    VideoTab,
    AudioTab,
    HideChat,
    CancelSettings,
    ApplySettings,
    FirstPerson,
    ThirdPerson,
    FreeView,
    SmoothCamera,
    PlayPause,
    NextFrame,
    PreviousFrame,
    Language,
    FirstLanguage,
    SecondLanguage,
    PreviousResolution,
    NextResolution,
    Bindings,
    CloseBindings,
    JumpBinding,
    BindPrompt,
    Character,
    Clan,
    Players,
    Rooms,
    Missions,
    FirstKit,
    SecondKit,
    ThirdKit,
    SelectedKit,
    FirstSkill,
    SecondSkill,
    ThirdSkill,
    FourthSkill,
    FifthSkill,
    SelectedSkill,
    RoomsWindow,
    RoomNew,
    RoomBack,
    RoomInput,
    RoomAll,
    RoomClear,
    RoomCreate,
    RoomJoin,
    RoomLeave,
    RoomStart,
    RoomJoinMatch,
    Friends,
    Notifications,
    PlayersWindow,
    ClanWindow,
    MissionsWindow,
    AttachmentsEntry,
    AppearanceEntry,
    ModificationsEntry,
    CraftEntry,
    WorkshopCancel,
    PageArrow,
    AttachmentSlot,
    AppearanceSlot,
    RangeReset,
    NextRound,
    PreviousRound,
    DeskPrompt,
    DeskList,
    DeskTake,
    Scoreboard,
    AllyRow,
    EnemyRow,
    AddFriend,
    MuteChat,
    MaskChat,
    UnmuteChat,
    MuteVoice,
    UnmuteVoice,
    RowReply,
    ChatInput,
    ChatTab,
    ChatField,
    ChatName,
    ContextMenu,
    ChatLatest,
    ChatHistory,
    KitSelector,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ControlPoint {
    pub control: Control,
    pub centre: (u32, u32),
    pub contains_pointer: bool,
}

struct External(Movie, Rc<dyn Callbacks>);

impl ExternalInterfaceProvider for External {
    fn call_method(&self, context: &mut UpdateContext<'_>, name: &str, args: &[Value]) -> Value {
        if self.0 == Movie::ReplayPlayer && name == "skhidRosterOrder" {
            return crate::replay::roster::order(args).unwrap_or(Value::Undefined);
        }
        let result = self.1.call(name, args);
        // Settings builds controls and reads their labels before
        // ExternalInterface.call returns. Use the already active AVM
        // context just as Player::call_internal_interface does. Holding
        // a driver borrow or trying to lock the player would deadlock.
        for reply in self.1.take_replies() {
            let applied =
                Stage::dispatch_on(self.0, reply.operation, &reply.path, reply.args, |values| {
                    let callback = context
                        .external_interface
                        .get_callback("skhid")
                        .ok_or(Error::Unavailable)?;
                    Ok(callback.call(context, "skhid", values))
                });
            if applied.is_err() {
                self.1.reply_failed();
                return Value::Undefined;
            }
        }
        result
    }

    fn on_callback_available(&self, _: &str) {}

    fn get_id(&self) -> Option<String> {
        None
    }
}

pub struct Stage {
    kind: Movie,
    timeline: timeline::Timeline,
    player: Arc<Mutex<Player>>,
    jobs: NullExecutor,
    clipboard: Clipboard,
    // Where the pointer rests, in stage pixels. None outside the movie.
    pointer: Option<(f64, f64)>,
}

impl Stage {
    /// Load one of the trusted game assets. The game positions the stage at
    /// the top left in physical pixels. Each movie owns its own UI scaling.
    pub fn open(
        kind: Movie,
        bytes: &[u8],
        viewport: Viewport,
        callbacks: impl Callbacks + 'static,
    ) -> Result<Self> {
        Self::with_output(kind, bytes, viewport, callbacks, Output::Stage(kind))
    }

    pub(crate) fn with_output(
        kind: Movie,
        bytes: &[u8],
        viewport: Viewport,
        callbacks: impl Callbacks + 'static,
        output: Output,
    ) -> Result<Self> {
        let callbacks = Rc::new(callbacks);
        let clipboard = Clipboard::default();
        let jobs = NullExecutor::new();
        let (movie, guides, faces) = kind.load(bytes)?;
        let fonts = Rc::new(desktop::OwnFonts {
            faces,
            movie: Default::default(),
        });
        let player = PlayerBuilder::new()
            .with_movie(movie)
            .with_navigator(crate::embedded::Embedded(jobs.spawner()))
            .with_ui(Desktop {
                kind,
                callbacks: callbacks.clone(),
                clipboard: clipboard.clone(),
                fonts: fonts.clone(),
            })
            .with_renderer(Raster::new(viewport, output, guides))
            .with_viewport_dimensions(viewport.width, viewport.height, 1.0)
            .with_align(StageAlign::TOP | StageAlign::LEFT, true)
            .with_scale_mode(StageScaleMode::NoScale, true)
            .with_letterbox(Letterbox::Off)
            .with_load_behavior(LoadBehavior::Blocking)
            .with_autoplay(true)
            .with_external_interface(Box::new(External(kind, callbacks)))
            .build();

        let mut stage = Self {
            kind,
            timeline: timeline::Timeline::default(),
            player,
            jobs,
            clipboard,
            pointer: None,
        };
        {
            let mut active = stage.active()?;
            // Before the first frame lays out any text.
            let root = active.mutate_with_update_context(|ctx| ctx.root_swf.clone());
            let _ = fonts.movie.set(root);
            active.set_window_mode("transparent");
            active.run_frame();
            if !active.mutate_with_update_context(|ctx| {
                ctx.external_interface.get_callback("skhid").is_some()
            }) {
                return Err(Error::Startup);
            }
        }
        stage.dispatch("mount", "root.stage", vec![])?;
        stage.layout()?;
        stage.read_scale()?;
        Ok(stage)
    }

    // Settings.endRender re-enables user edits after the baseline is
    // installed. This is script work even if the menu is still hidden.
    pub(crate) fn layout(&mut self) -> Result<()> {
        self.active()?.mutate_with_update_context(|ctx| {
            if ctx.stage.invalidated() {
                ctx.stage.broadcast_render(ctx);
            }
        });
        Ok(())
    }

    fn active(&self) -> Result<MutexGuard<'_, Player>> {
        self.player.try_lock().map_err(|_| Error::Unavailable)
    }

    pub fn resize(&mut self, viewport: Viewport) -> Result<()> {
        self.active()?.set_viewport_dimensions(ViewportDimensions {
            width: viewport.width,
            height: viewport.height,
            scale_factor: 1.0,
        });
        self.read_scale()
    }

    // Let each movie choose its own stage scale, including the minimum
    // scale on the replay controls and the rounding on the login screen.
    fn read_scale(&mut self) -> Result<()> {
        if let Value::Number(scale) = self.get("root.scaleX")? {
            Raster::set_scale(self.active()?.renderer_mut(), scale)?;
        }
        Ok(())
    }

    pub fn advance(&mut self, elapsed: Duration) -> Result<()> {
        // Run deferred work only on the owning thread, with the player
        // unlocked. Loader.loadBytes uses the movie's own embedded data.
        self.jobs.run();
        let rate = self.active()?.frame_rate();
        let due = self.timeline.advance(elapsed, rate);
        let mut player = self.active()?;
        if due {
            player.run_frame();
        }
        player.update_timers(FloatDuration::from_std(elapsed));
        drop(player);
        if due {
            self.test_pointer()?;
        }
        Ok(())
    }

    /// Flash and GFx test what is under the pointer on every frame. The
    /// pinned player tests only when the pointer moves or a button
    /// changes. A window drawn anew under a resting pointer kept its
    /// removed target: the lobby told the game the pointer was off the
    /// interface, and the wheel turned what had been there. Move the
    /// pointer one twip and back. The player tests again and sends its
    /// usual roll out and roll over if the target differs. The port
    /// keeps these two moves from the movie's own listeners.
    fn test_pointer(&mut self) -> Result<()> {
        const TWIP: f64 = 1. / 20.;
        // The cursor follows the pointer and has nothing under it.
        let (Some((x, y)), false) = (self.pointer, self.kind == Movie::Cursor) else {
            return Ok(());
        };
        self.dispatch("probe", "root.stage", vec![true.into()])?;
        if let Ok(mut player) = self.active() {
            player.handle_event(PlayerEvent::MouseMove { x: x + TWIP, y });
            player.handle_event(PlayerEvent::MouseMove { x, y });
        }
        self.dispatch("probe", "root.stage", vec![false.into()])
            .map(drop)
    }

    pub fn input(&mut self, event: PlayerEvent) -> Result<bool> {
        self.prepare_input(&event)?;
        self.handle_input(event)
    }

    fn prepare_input(&mut self, event: &PlayerEvent) -> Result<()> {
        if matches!(self.kind, Movie::LobbyMenu | Movie::Hud)
            && matches!(
                event,
                PlayerEvent::TextInput { .. } | PlayerEvent::TextControl { .. }
            )
        {
            self.finish_input()?;
        }
        Ok(())
    }

    fn handle_input(&mut self, event: PlayerEvent) -> Result<bool> {
        use crate::events::PhysicalKey;
        let tab =
            matches!(&event, PlayerEvent::KeyDown { key } if key.physical_key == PhysicalKey::Tab);
        match event {
            PlayerEvent::MouseMove { x, y }
            | PlayerEvent::MouseDown { x, y, .. }
            | PlayerEvent::MouseUp { x, y, .. } => self.pointer = Some((x, y)),
            PlayerEvent::MouseLeave => self.pointer = None,
            // The wheel turns what is under the pointer now.
            PlayerEvent::MouseWheel { .. } => self.test_pointer()?,
            _ => (),
        }
        let handled = self.active()?.handle_event(event);
        if tab {
            // CLIK transfers focus from TextInput to its editable child
            // during layout. A paste or keystroke can follow Tab in the
            // same batch, before the next timeline update or paint.
            self.layout()?;
        }
        Ok(handled)
    }

    fn finish_input(&mut self) -> Result<()> {
        self.layout()?;
        self.dispatch("focus", "root.stage", vec![]).map(drop)
    }

    /// Only the owner of the input may use the system clipboard. Script
    /// callbacks and observers always run with the clipboard closed.
    pub(crate) fn owned_input(
        &mut self,
        event: PlayerEvent,
        exchange: &dyn desktop::TextExchange,
    ) -> Result<bool> {
        use crate::events::TextControlCode as Edit;
        self.prepare_input(&event)?;
        match event {
            PlayerEvent::TextControl { code: Edit::Paste } => {
                if self.dispatch("canPaste", "root.stage", vec![])? != Value::Bool(true) {
                    return Ok(false);
                }
                let Some(text) = exchange.paste()? else {
                    return Ok(false);
                };
                self.clipboard
                    .clone()
                    .paste(text, || self.handle_input(event))
            }
            PlayerEvent::TextControl {
                code: Edit::Copy | Edit::Cut,
            } => {
                if self.dispatch("canCopy", "root.stage", vec![])? != Value::Bool(true) {
                    return Ok(false);
                }
                let (result, text) = self.clipboard.clone().copy(|| self.handle_input(event));
                if let Some(text) = text {
                    exchange.copy(&text)?;
                }
                result
            }
            _ => self.handle_input(event),
        }
    }

    pub fn inventory_tab(&mut self) -> Result<Option<bool>> {
        match self.dispatch("enabled", "root.topMenu.inventoryTab", vec![])? {
            Value::Null => Ok(None),
            Value::Bool(open) => Ok(Some(open)),
            _ => Err(Error::Rejected),
        }
    }

    pub fn controls(&mut self) -> Result<Vec<ControlPoint>> {
        if !matches!(
            self.kind,
            Movie::LobbyMenu
                | Movie::MainMenu
                | Movie::ReplayPlayer
                | Movie::Hud
                | Movie::LoginMenu
        ) {
            return Ok(vec![]);
        }
        let Value::List(items) = self.dispatch("controls", "root.stage", vec![])? else {
            return Err(Error::Rejected);
        };
        let number = |n: f64| {
            let value = n as u32;
            (f64::from(value) == n)
                .then_some(value)
                .ok_or(Error::Rejected)
        };
        items
            .iter()
            .map(|row| {
                let Value::List(row) = row else {
                    return Err(Error::Rejected);
                };
                let [
                    Value::String(slot),
                    Value::Number(x),
                    Value::Number(y),
                    Value::Bool(inside),
                ] = row.as_slice()
                else {
                    return Err(Error::Rejected);
                };
                let control = Control::parse(slot).ok_or(Error::Rejected)?;
                Ok(ControlPoint {
                    control,
                    centre: (number(*x)?, number(*y)?),
                    contains_pointer: *inside,
                })
            })
            .collect()
    }

    pub fn render(&mut self) -> Result<Frame> {
        self.jobs.run();
        let mut player = self.active()?;
        if matches!(
            self.kind,
            Movie::LobbyMenu | Movie::MainMenu | Movie::ReplayPlayer
        ) {
            // As in Player::render, finish invalidated layout first.
            // Get the current clip and line measurements without
            // touching text selection, focus or the field transform.
            if player.mutate_with_update_context(|ctx| ctx.stage.invalidated()) {
                player.update(|ctx| ctx.stage.broadcast_render(ctx));
            }
            let boxes = Self::dispatch_on(
                self.kind,
                "textBoxes",
                "root.stage",
                crate::arguments::Payload::Plain(Vec::new()),
                |values| Ok(player.call_internal_interface("skhid", values)),
            )?;
            Raster::text_boxes(player.renderer_mut(), boxes)?;
        }
        player.render();
        Raster::take(player.renderer_mut())
    }

    pub fn invoke(&mut self, method: &str, args: Vec<Value>) -> Result<Value> {
        self.invoke_payload(method, crate::arguments::Payload::Plain(args))
    }

    pub(crate) fn invoke_payload(
        &mut self,
        method: &str,
        args: crate::arguments::Payload,
    ) -> Result<Value> {
        // fill_items_dictionary_impl sends both spellings to the same
        // movie (0x287C39, 0x287C59) and discards both return values.
        // Each document defines exactly one of these two receivers.
        if matches!(
            (self.kind, method),
            (Movie::Hud, "root._itemDescriptor.setItemsDictionary")
                | (Movie::LobbyMenu, "root.itemDescriptor.setItemsDictionary")
        ) {
            return Ok(Value::Undefined);
        }
        #[cfg(windows)]
        if self.kind == Movie::LobbyMenu {
            match method {
                "root._itemDescriptor.setItemsDictionary" => crate::trace::ITEMS.record(),
                "root.setup_inventory_data" if crate::trace::enabled() => {
                    crate::trace::INVENTORY.record();
                    if let Ok(Value::Number(n)) =
                        self.get("root.inventory_list.sellersTabPage.selectedIndex")
                        && n < 0.
                    {
                        crate::trace::NO_SELLER.record();
                    }
                    if let [Value::List(items)] = args.values()
                        && items.contains(&Value::Undefined)
                    {
                        crate::trace::MISSING_ROW.record();
                    }
                }
                "root.set_localization_data" => crate::trace::LABELS.record(),
                _ => (),
            }
        }
        if self.kind == Movie::LobbyMenu {
            match method {
                "root.is_typing" => self.finish_input()?,
                "root.get_mouse_over" => self.test_pointer()?,
                _ => (),
            }
        }
        self.dispatch_payload("invoke", method, args)
    }

    pub fn get(&mut self, path: &str) -> Result<Value> {
        self.dispatch("get", path, vec![])
    }

    pub fn set(&mut self, path: &str, value: Value) -> Result<()> {
        self.set_payload(path, crate::arguments::Payload::Plain(vec![value]))
    }

    pub(crate) fn set_payload(
        &mut self,
        path: &str,
        args: crate::arguments::Payload,
    ) -> Result<()> {
        self.dispatch_payload("set", path, args).map(drop)
    }

    pub fn connect(&mut self, connection: Connection) -> Result<()> {
        self.bind("bind", connection)
    }

    pub(crate) fn connect_game(&mut self, connection: Connection) -> Result<()> {
        self.bind("connect", connection)
    }

    fn bind(&mut self, op: &'static str, connection: Connection) -> Result<()> {
        let path = match connection {
            Connection::Chat => "root.chat.send_function",
            Connection::Relocate => "root.player_profile._relocateFunction",
        };
        self.dispatch(op, path, vec![]).map(drop)
    }

    pub fn element(&mut self, action: crate::ElementAction, target: ElementTarget) -> Result<()> {
        let operation = match action {
            crate::ElementAction::Enable => "enable",
            crate::ElementAction::Highlight => "highlight",
        };
        let (path, arg) = match target {
            ElementTarget::Path { path, enabled } => (path, Value::Bool(enabled)),
            ElementTarget::Indexed { method, index } => (method, Value::from(index)),
        };
        self.dispatch(operation, &path, vec![arg]).map(drop)
    }

    fn dispatch(&mut self, operation: &'static str, path: &str, args: Vec<Value>) -> Result<Value> {
        self.dispatch_payload(operation, path, crate::arguments::Payload::Plain(args))
    }

    fn dispatch_payload(
        &mut self,
        operation: &'static str,
        path: &str,
        args: crate::arguments::Payload,
    ) -> Result<Value> {
        Self::dispatch_on(self.kind, operation, path, args, |values| {
            Ok(self.active()?.call_internal_interface("skhid", values))
        })
    }

    fn dispatch_on(
        _kind: Movie,
        operation: &'static str,
        path: &str,
        args: crate::arguments::Payload,
        invoke: impl FnOnce([Value; 4]) -> Result<Value>,
    ) -> Result<Value> {
        let (args, packed) = match args {
            crate::arguments::Payload::Plain(values) => (values, false),
            crate::arguments::Payload::WithMembers(values) => (values, true),
        };
        let path = path
            .strip_prefix("root.")
            .or_else(|| path.strip_prefix("_root."))
            .ok_or(Error::Path)?;
        if path.len() > 512
            || path
                .split('.')
                .any(|name| name.is_empty() || name.contains('\0'))
        {
            return Err(Error::Path);
        }
        let result = invoke([
            operation.into(),
            Value::String(path.to_owned()),
            Value::List(args),
            Value::Bool(packed),
        ])?;
        match result {
            Value::List(mut values) if values.len() == 1 => Ok(values.remove(0)),
            _ => {
                #[cfg(windows)]
                crate::trace::script(_kind, operation, path, &result);
                Err(Error::Rejected)
            }
        }
    }
}
