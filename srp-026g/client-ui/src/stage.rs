//! The game's side of a movie instance.
#![forbid(unsafe_code)]

mod timeline;

use std::time::Duration;

use crate::{
    Error, Frame, Movie, Result, Value,
    callbacks::Driver,
    desktop::{self, Clipboard},
    events::PlayerEvent,
    ui::{ControlPath, Element, Request, View},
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

/// A synchronous call from the view. Keep calls within the owner of the
/// active view. Arguments can include sign-in data and must not be logged.
pub trait Callbacks {
    fn call(&self, name: &str, args: &[Value]) -> Value;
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

// Each name used by the compiled control inspector is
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
    ExtraEffects,
    ToneMapping,
    HdrOutput,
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
    RoomOfferAsIs,
    RoomOfferExit,
    RoomOfferSwitch,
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

pub struct Stage {
    kind: Movie,
    timeline: timeline::Timeline,
    view: View,
    clipboard: Clipboard,
}

impl Stage {
    /// Each view has its own focus, input state, timers, root and static
    /// control storage. The game positions it at the top left in pixels.
    pub fn open(
        kind: Movie,
        bytes: &[u8],
        viewport: Viewport,
        callbacks: impl Callbacks + 'static,
    ) -> Result<Self> {
        Self::attach(kind.load(bytes)?, viewport, Driver::local(callbacks))
    }

    /// The screen being written for a movie that still ships its
    /// converted panels, to compare the two. An error without one.
    #[doc(hidden)]
    pub fn open_in_work(
        kind: Movie,
        bytes: &[u8],
        viewport: Viewport,
        callbacks: impl Callbacks + 'static,
    ) -> Result<Self> {
        Self::run(
            kind.load(bytes)?,
            viewport,
            Driver::local(callbacks),
            crate::ui::Run::InWork,
        )
    }

    /// A test's own screen over a movie's art, whatever the movie runs.
    #[cfg(test)]
    pub(crate) fn open_trial(
        kind: Movie,
        bytes: &[u8],
        viewport: Viewport,
        open: crate::ui::Open,
    ) -> Result<Self> {
        struct Silent;
        impl Callbacks for Silent {
            fn call(&self, _: &str, _: &[Value]) -> Value {
                Value::Undefined
            }
        }
        Self::run(
            kind.load(bytes)?,
            viewport,
            Driver::local(Silent),
            crate::ui::Run::Trial(open),
        )
    }

    pub(crate) fn attach(
        artwork: crate::movie::Artwork,
        viewport: Viewport,
        callbacks: Driver,
    ) -> Result<Self> {
        Self::run(artwork, viewport, callbacks, crate::ui::Run::Shipped)
    }

    fn run(
        artwork: crate::movie::Artwork,
        viewport: Viewport,
        callbacks: Driver,
        run: crate::ui::Run,
    ) -> Result<Self> {
        let kind = artwork.kind;
        let view = View::open(artwork, viewport, callbacks, run)?;
        Ok(Self {
            kind,
            timeline: timeline::Timeline::default(),
            view,
            clipboard: Clipboard::default(),
        })
    }

    // Settings.endRender re-enables user edits after the baseline is
    // installed. This still runs while the menu is hidden.
    pub(crate) fn layout(&mut self) -> Result<()> {
        self.view.begin();
        self.view.layout()?;
        Ok(())
    }

    pub fn resize(&mut self, viewport: Viewport) -> Result<()> {
        self.view.begin();
        self.view.resize(viewport)
    }

    pub fn advance(&mut self, elapsed: Duration) -> Result<()> {
        self.view.begin();
        let due = self.timeline.advance(elapsed, self.view.rate());
        self.view.advance(elapsed, due)?;
        Ok(())
    }

    fn test_pointer(&mut self) -> Result<()> {
        self.view.begin();
        self.view.retarget()?;
        Ok(())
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
        self.view.begin();
        let handled = self.view.handle(event, &self.clipboard)?;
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
        self.dispatch(Request::FinishInput).map(drop)
    }

    /// Only the owner of the input may use the system clipboard. View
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
                if self.dispatch(Request::CanPaste)? != Value::Bool(true) {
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
                if self.dispatch(Request::CanCopy)? != Value::Bool(true) {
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

    /// An editing command with a clipboard of the test's own: what it
    /// holds, and what the movie copied into it.
    #[doc(hidden)]
    pub fn edit(
        &mut self,
        code: crate::events::TextControlCode,
        clipboard: &str,
    ) -> Result<(bool, Option<String>)> {
        struct Own<'a>(&'a str, std::cell::Cell<Option<String>>);
        impl desktop::TextExchange for Own<'_> {
            fn paste(&self) -> Result<Option<String>> {
                Ok(Some(self.0.to_owned()))
            }
            fn copy(&self, value: &str) -> Result<()> {
                self.1.set(Some(value.to_owned()));
                Ok(())
            }
        }
        let own = Own(clipboard, Default::default());
        let taken = self.owned_input(PlayerEvent::TextControl { code }, &own)?;
        Ok((taken, own.1.into_inner()))
    }

    pub fn inventory_tab(&mut self) -> Result<Option<bool>> {
        match self.dispatch(Request::InventoryTab)? {
            Value::Null => Ok(None),
            Value::Bool(open) => Ok(Some(open)),
            _ => Err(Error::Rejected),
        }
    }

    pub fn controls(&mut self) -> Result<Vec<ControlPoint>> {
        if let Some(points) = self.view.screen_controls() {
            return Ok(points?);
        }
        if !matches!(
            self.kind,
            Movie::LobbyMenu | Movie::MainMenu | Movie::ReplayPlayer | Movie::Hud
        ) {
            return Ok(vec![]);
        }
        let Value::List(items) = self.dispatch(Request::Controls)? else {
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
        self.view.begin();
        self.view.paint()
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
        self.dispatch(Request::Invoke(ControlPath::parse(method)?, &args))
    }

    /// Hides the converted panels and shows some of their icons instead, each
    /// at a place in the lobby's units, for a test to compare a screen with.
    #[doc(hidden)]
    pub fn show_icons(&mut self, icons: &[(crate::PanelIcon, [f64; 2])]) -> Result<()> {
        self.view.begin();
        Ok(self.view.show_icons(icons)?)
    }

    /// A node of a native screen by its names from the root, as drawn.
    pub fn node(&self, path: &str) -> Option<crate::NodeView> {
        self.view.node_view(path)
    }

    pub fn get(&mut self, path: &str) -> Result<Value> {
        self.dispatch(Request::Get(ControlPath::parse(path)?))
    }

    pub fn set(&mut self, path: &str, value: Value) -> Result<()> {
        self.set_payload(path, crate::arguments::Payload::Plain(vec![value]))
    }

    pub(crate) fn set_payload(
        &mut self,
        path: &str,
        args: crate::arguments::Payload,
    ) -> Result<()> {
        self.dispatch(Request::Set(ControlPath::parse(path)?, &args))
            .map(drop)
    }

    pub fn connect(&mut self, connection: Connection) -> Result<()> {
        self.dispatch(Request::Observe(connection)).map(drop)
    }

    pub(crate) fn connect_game(&mut self, connection: Connection) -> Result<()> {
        self.dispatch(Request::Connect(connection)).map(drop)
    }

    pub fn element(&mut self, action: crate::ElementAction, target: ElementTarget) -> Result<()> {
        let target = match &target {
            ElementTarget::Path { path, enabled } => {
                Element::Named(ControlPath::parse(path)?, *enabled)
            }
            ElementTarget::Indexed { method, index } => {
                Element::Indexed(ControlPath::parse(method)?, *index)
            }
        };
        self.dispatch(Request::Element(action, target)).map(drop)
    }

    fn dispatch(&mut self, request: Request<'_>) -> Result<Value> {
        self.view.begin();
        self.view.dispatch(request)
    }
}
