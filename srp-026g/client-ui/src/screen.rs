//! A view belongs to one thread for its entire life. Native calls only
//! enqueue owned commands. A renderer sees the last complete immutable
//! image, never a partially executed movie or a borrowed display object.
#![forbid(unsafe_code)]

use crate::{
    Error, Frame, Movie, ReplayRequest, Result, Stage, Value, Viewport,
    arguments::{Argument, Arguments, Payload, Write},
    callbacks::Driver,
    desktop::{Copied, SystemText, TextExchange},
    input::{Input, Keyboard},
    movie::Artwork,
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
    mpsc::{self, Receiver, SyncSender, TryRecvError},
};
use std::time::Duration;
use ui_abi::{LoginAction, ReplayAction};
#[cfg(any(windows, test))]
pub(crate) mod metrics;
#[cfg(any(windows, test))]
pub(crate) mod response;

pub enum Update {
    Replay(ReplayRequest),
    Element(crate::ElementAction, crate::ElementTarget),
    Connect(crate::Connection),
    Write(Write),
    Set(String, Argument),
    Invoke(String, Vec<Argument>),
    Resize(Viewport),
    Advance(Duration),
    Input(Input),
}

enum Command {
    Prepare(SyncSender<()>),
    Present,
    Query(Query, mpsc::Sender<Pulse>),
    RestartIcons,
    Element(crate::ElementAction, crate::ElementTarget),
    Connect(crate::Connection),
    ActivateLogin(SyncSender<LoginAction>),
    ActivateReplay(SyncSender<ReplayAction>),
    ActivateGame(crate::game::Game),
    ReadSave(SyncSender<Option<bool>>),
    Replay(ReplayRequest),
    Set(String, Payload),
    Invoke(String, Payload),
    Resize(Viewport),
    Advance(Duration),
    Input(Input),
}

// A limit on the number of messages alone would allow thousands of
// large equipment tables to build up while the lobby is loading. Keep
// the allowance with a command through the pre-viewport queue as well.
const IN_FLIGHT: usize = 32 * 1024 * 1024;

impl Command {
    fn weight(&self) -> usize {
        fn weight(value: &Value) -> usize {
            // Charge for each slot, including object map overhead.
            64 + match value {
                Value::String(s) => s.len(),
                Value::List(items) => items.iter().map(weight).sum(),
                Value::Object(props) => props
                    .iter()
                    .map(|(key, value)| key.len() + weight(value))
                    .sum(),
                _ => 0,
            }
        }
        match self {
            Self::Replay(ReplayRequest::Key(key)) => key.len(),
            Self::Set(name, values) | Self::Invoke(name, values) => {
                name.len() + values.values().iter().map(weight).sum::<usize>()
            }
            Self::Element(_, crate::ElementTarget::Path { path, .. }) => path.len(),
            Self::Element(_, crate::ElementTarget::Indexed { method, .. }) => method.len(),
            _ => 0,
        }
    }
}

struct Queued {
    #[cfg(windows)]
    sample: Option<crate::trace::timing::Sample>,
    command: Command,
    _charge: Charge,
}

/// Keep the queue charge alive during nested delivery. The handler may
/// only reply by setting a value or invoking a method on this view.
pub struct Reply {
    update: Response,
    _charge: Charge,
}

enum Response {
    Invoke(String, Payload),
    Set(String, Payload),
}

impl Reply {
    pub(crate) fn request(&self) -> Result<crate::ui::Request<'_>> {
        use crate::ui::{ControlPath, Request};
        Ok(match &self.update {
            Response::Invoke(path, args) => Request::Invoke(ControlPath::parse(path)?, args),
            Response::Set(path, args) => Request::Set(ControlPath::parse(path)?, args),
        })
    }
}

struct Batch {
    owner: std::thread::ThreadId,
    private_tab: Option<crate::game::TabId>,
    items: Vec<Reply>,
}

/// The lobby and HUD methods return scalars. has_active_window also
/// clears the movie's Escape latch, so each request must run once.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Query {
    Finish,
    Hidden,
    MouseOver,
    ActiveWindow,
    Typing,
    ActiveTab,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Finished,
    Boolean(bool),
    Tab(crate::game::TabId),
}

impl Query {
    fn run(self, stage: &mut Stage) -> Result<Answer> {
        let method = match self {
            Self::Finish => {
                stage.layout()?;
                return Ok(Answer::Finished);
            }
            Self::Hidden => "root.interface_hidden",
            Self::MouseOver => "root.get_mouse_over",
            Self::ActiveWindow => "root.has_active_window",
            Self::Typing => "root.is_typing",
            Self::ActiveTab => {
                if let Value::Number(n) = stage.invoke("root.active_tab_id", Vec::new())?
                    && let Some(id) = crate::game::TabId::parse(n)
                {
                    return Ok(Answer::Tab(id));
                }
                return Err(Error::Rejected);
            }
        };
        match stage.invoke(method, Vec::new())? {
            Value::Bool(v) => Ok(Answer::Boolean(v)),
            _ => Err(Error::Rejected),
        }
    }
}

enum Pulse {
    Request,
    // Render errors may own renderer bitmap handles. Drop them on
    // that thread, only the scalar result crosses the channel.
    Answer(Option<Answer>),
}

#[derive(Clone, Default)]
pub(crate) struct Capture {
    batch: Arc<Mutex<Option<Batch>>>,
    waiter: Arc<Mutex<Option<mpsc::Sender<Pulse>>>>,
}

struct Listening(Capture);

impl Drop for Listening {
    fn drop(&mut self) {
        self.0
            .waiter
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
    }
}

struct Capturing<'a>(&'a Capture);

impl Drop for Capturing<'_> {
    fn drop(&mut self) {
        self.0
            .batch
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
    }
}

impl Capture {
    fn listen(&self, tx: mpsc::Sender<Pulse>) -> Option<Listening> {
        if self.batch.lock().ok()?.is_some() {
            return None;
        }
        let mut current = self.waiter.lock().ok()?;
        if current.is_some() {
            return None;
        }
        *current = Some(tx);
        Some(Listening(self.clone()))
    }

    pub(crate) fn notify(&self) {
        if let Ok(guard) = self.waiter.lock()
            && let Some(sender) = &*guard
        {
            let _ = sender.send(Pulse::Request);
        }
    }

    fn private_tab(&self) -> Option<crate::game::TabId> {
        let current = self.batch.lock().ok()?;
        let batch = current.as_ref()?;
        if batch.owner != std::thread::current().id() {
            return None;
        }
        batch.private_tab
    }

    pub(crate) fn during(
        &self,
        private_tab: Option<crate::game::TabId>,
        call: impl FnOnce() -> Value,
    ) -> (Value, Vec<Reply>) {
        let owner = std::thread::current().id();
        *self.batch.lock().unwrap_or_else(|e| e.into_inner()) = Some(Batch {
            owner,
            private_tab,
            items: Vec::new(),
        });
        let _guard = Capturing(self);
        let result = call();
        let replies = self
            .batch
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .map(|batch| batch.items)
            .unwrap_or_default();
        (result, replies)
    }

    fn intercept(&self, message: Queued) -> Result<Option<Queued>> {
        if !matches!(&message.command, Command::Invoke(..) | Command::Set(..)) {
            return Ok(Some(message));
        }
        let mut active = self.batch.lock().map_err(|_| Error::Unavailable)?;
        let Some(batch) = active
            .as_mut()
            .filter(|b| b.owner == std::thread::current().id())
        else {
            return Ok(Some(message));
        };
        if batch.items.len() >= 4096 {
            return Err(Error::Unavailable);
        }
        batch.items.push(message.reply()?);
        Ok(None)
    }
}

struct Charge {
    used: Arc<AtomicUsize>,
    bytes: usize,
}

impl Drop for Charge {
    fn drop(&mut self) {
        self.used.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}

impl Queued {
    fn reply(self) -> Result<Reply> {
        let update = match self.command {
            Command::Invoke(path, args) => Response::Invoke(path, args),
            Command::Set(path, args) => Response::Set(path, args),
            _ => return Err(Error::Unavailable),
        };
        Ok(Reply {
            update,
            _charge: self._charge,
        })
    }

    fn new(command: Command, used: &Arc<AtomicUsize>) -> Result<Self> {
        let bytes = command.weight();
        used.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
            n.checked_add(bytes).filter(|n| *n <= IN_FLIGHT)
        })
        .map_err(|_| Error::Memory)?;
        Ok(Self {
            #[cfg(windows)]
            sample: None,
            command,
            _charge: Charge {
                used: used.clone(),
                bytes,
            },
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Observed,
    Consumed,
}

enum Image {
    Loading,
    Ready(Frame),
    Failed,
}

struct Publisher(Arc<Mutex<Image>>);

impl Drop for Publisher {
    fn drop(&mut self) {
        // Also runs when a movie panics or its command stream closes.
        if let Ok(mut image) = self.0.lock() {
            *image = Image::Failed;
        }
    }
}

// A comparison view is created asynchronously, so the pinned bytes
// must be copied before the cook returns. The independent factory
// already waits for the first paint. Read the tags directly from its
// borrow and send only owned data across the thread boundary.
enum Mount {
    Ready(Artwork),
    Deferred { kind: Movie, bytes: Box<[u8]> },
}

impl Mount {
    fn copy(kind: Movie, bytes: &[u8]) -> Result<Self> {
        let mut owned = Vec::new();
        owned
            .try_reserve_exact(bytes.len())
            .map_err(|_| Error::Memory)?;
        owned.extend_from_slice(bytes);
        Ok(Self::Deferred {
            kind,
            bytes: owned.into_boxed_slice(),
        })
    }

    fn kind(&self) -> Movie {
        match self {
            Self::Ready(art) => art.kind,
            Self::Deferred { kind, .. } => *kind,
        }
    }

    fn resolve(self) -> Result<(Artwork, Lifetime)> {
        match self {
            Self::Ready(art) => Ok((art, Lifetime::Once)),
            Self::Deferred { kind, bytes } => {
                let artwork = kind.load(&bytes)?;
                let lifetime = if kind == Movie::PlayerIcons {
                    Lifetime::Icons(bytes)
                } else {
                    Lifetime::Once
                };
                Ok((artwork, lifetime))
            }
        }
    }
}

struct Player {
    stage: Stage,
    lifetime: Lifetime,
    driver: Driver,
    keyboard: Keyboard,
    size: Viewport,
}

/// GFx answers a call the movie cannot take (no such member, an error
/// thrown inside it) with a failure the game ignores, and the movie
/// plays on. Revision 111's game calls `add_chat_recent` at each chat
/// line, which no lobby movie of ours has. The stage has traced the
/// call. A movie that cannot run at all still ends its worker.
fn refused<T>(result: Result<T>) -> Result<()> {
    match result {
        Ok(_) | Err(Error::Rejected) => Ok(()),
        Err(error) => Err(error),
    }
}

// Only player_icons is restarted by initialize_match. Other movies
// can discard their original bytes after building the document.
enum Lifetime {
    Once,
    Icons(Box<[u8]>),
}

impl Player {
    fn apply(
        &mut self,
        queued: Queued,
        output: &Publisher,
        exchange: Option<&dyn TextExchange>,
    ) -> Result<()> {
        let Self {
            stage,
            lifetime,
            driver,
            keyboard,
            size,
        } = self;
        match queued.command {
            Command::Present => (),
            Command::Query(query, reply) => {
                let _ = reply.send(Pulse::Answer(query.run(stage).ok()));
            }
            Command::Prepare(reply) => {
                // Keep the original loader available until the
                // first full frame has rendered successfully.
                let frame = stage.render()?;
                *output.0.lock().map_err(|_| Error::Unavailable)? = Image::Ready(frame);
                let _ = reply.try_send(());
            }
            Command::RestartIcons => {
                let Lifetime::Icons(bytes) = lifetime else {
                    return Err(Error::Unavailable);
                };
                *output.0.lock().map_err(|_| Error::Unavailable)? = Image::Loading;
                *keyboard = Keyboard::default();
                *stage = Stage::attach(Movie::PlayerIcons.load(bytes)?, *size, driver.clone())?;
            }
            Command::ActivateLogin(sender) => driver.activate_login(sender),
            Command::ActivateReplay(sender) => driver.activate_replay(sender),
            Command::ActivateGame(game) => driver.activate_game(game),
            Command::ReadSave(reply) => {
                let selected = match stage.get("root.save_checkbox.selected") {
                    Ok(Value::Bool(value)) => Some(value),
                    _ => None,
                };
                let _ = reply.try_send(selected);
            }
            Command::Replay(request) => {
                let (name, args) = match request {
                    ReplayRequest::Key(key) => ("root.srp_key", vec![Value::String(key)]),
                    ReplayRequest::Places(places) => (
                        "root.srp_places",
                        places.into_iter().map(Value::Bool).collect(),
                    ),
                };
                refused(stage.invoke(name, args))?;
            }
            Command::Connect(binding) => refused(if driver.independent() {
                stage.connect_game(binding)
            } else {
                stage.connect(binding)
            })?,
            Command::Element(action, target) => refused(stage.element(action, target))?,
            Command::Input(input) => {
                let mut status = Ok(());
                keyboard.translate(input, |event| {
                    if status.is_ok() {
                        status = if let Some(text) = exchange.filter(|_| driver.owns_text()) {
                            stage.owned_input(event, text)
                        } else {
                            stage.input(event)
                        }
                        .map(drop);
                    }
                });
                status?;
            }
            Command::Set(path, value) => {
                refused(driver.mirror(|| stage.set_payload(&path, value)))?
            }
            Command::Invoke(method, args) => {
                refused(driver.mirror(|| stage.invoke_payload(&method, args)))?;
            }
            Command::Resize(next) => {
                if *size != next {
                    stage.resize(next)?;
                    *size = next;
                }
            }
            Command::Advance(time) => stage.advance(time)?,
        }
        driver.flush(stage)
    }

    fn run(
        mount: Mount,
        receiver: Receiver<Queued>,
        output: Publisher,
        copied: Copied,
    ) -> Result<()> {
        let text = SystemText(&copied);
        #[cfg(windows)]
        let kind = mount.kind();
        #[cfg(windows)]
        let mut meter = crate::trace::Meter::new(kind);
        #[cfg(windows)]
        let mut requests = crate::trace::timing::Requests::default();

        // No tree exists before the first viewport. Hold earlier commands
        // in order, and keep the accounting charge of every owned value.
        let mut pending = Vec::new();
        let (size, first) = loop {
            let Ok(command) = receiver.recv() else {
                return Ok(());
            };
            if let Command::Resize(size) = command.command {
                break (size, command);
            }
            if pending.len() >= 4096 {
                return Err(Error::Unavailable);
            }
            #[cfg(windows)]
            requests.receive(&command.sample, kind);
            pending.push(command);
        };
        let (artwork, lifetime) = mount.resolve()?;
        let driver = Driver::default();
        let mut player = Self {
            stage: Stage::attach(artwork, size, driver.clone())?,
            lifetime,
            driver,
            keyboard: Keyboard::default(),
            size,
        };
        for command in pending {
            // Earlier events cannot access a later batch's clipboard.
            player.apply(command, &output, None)?;
        }
        for command in std::iter::once(first).chain(receiver.iter()) {
            #[cfg(windows)]
            requests.receive(&command.sample, kind);
            let mut present = matches!(command.command, Command::Present);
            player.apply(command, &output, Some(&text))?;
            // Coalesce render work only. Every input, tick and movie call
            // still runs in game order, even during a slow first frame.
            for _ in 0..4096 {
                match receiver.try_recv() {
                    Ok(next) => {
                        #[cfg(windows)]
                        requests.receive(&next.sample, kind);
                        present |= matches!(next.command, Command::Present);
                        player.apply(next, &output, Some(&text))?;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return Ok(()),
                }
            }
            player.paint(
                present,
                &output,
                #[cfg(windows)]
                requests.through(),
                #[cfg(windows)]
                &mut meter,
            )?;
            #[cfg(windows)]
            requests.finish(kind);
        }
        Ok(())
    }

    fn paint(
        &mut self,
        present: bool,
        output: &Publisher,
        #[cfg(windows)] through: response::Through,
        #[cfg(windows)] meter: &mut Option<crate::trace::Meter>,
    ) -> Result<()> {
        let Self { stage, driver, .. } = self;
        // A hidden menu can receive hundreds of settings and
        // queries before its first draw. Keep servicing those
        // immediately without rasterizing between game calls.
        if driver.independent() && !present {
            return Ok(());
        }
        #[cfg(windows)]
        let begin = meter.as_ref().map(|_| std::time::Instant::now());
        let frame = stage.render()?;
        #[cfg(windows)]
        if let (Some(meter), Some(start)) = (meter, begin) {
            meter.frame(stage, start);
        }
        driver.flush(stage)?;
        #[cfg(windows)]
        let frame = frame.with_inputs(through);
        *output.0.lock().map_err(|_| Error::Unavailable)? = Image::Ready(frame);
        #[cfg(windows)]
        crate::trace::RASTER.record();
        Ok(())
    }
}

struct Sender {
    channel: SyncSender<Queued>,
    used: Arc<AtomicUsize>,
    args: Arguments,
    requested: Option<Viewport>,
    control: Control,
}

enum Control {
    Observe,
    Game {
        requests: Receiver<crate::game::Request>,
        capture: Capture,
        demand: Demand,
        #[cfg(windows)]
        freshness: crate::trace::timing::Freshness,
    },
    AwaitingLogin,
    AwaitingReplay,
    Login(Receiver<LoginAction>),
    Replay(Receiver<ReplayAction>),
}

/// A draw permits one early paint. The HUD needs the new timeline
/// state. Menus can receive many calls after an Advance with almost
/// no time to paint. Start early only for actual player input there.
/// If the game changes the movie again, the next draw still asks for
/// those changes. Hidden movies never accumulate work or continuously
/// render just because they still receive updates from the game.
#[derive(Clone, Copy)]
enum Demand {
    WaitForDraw(Trigger),
    Eligible(Trigger),
    PaintQueued(Trigger),
}

#[derive(Clone, Copy)]
enum Trigger {
    Timeline,
    Player,
}

enum Moment {
    Changed,
    Advanced,
    Input,
    Draw,
}

impl Demand {
    fn request(&mut self, when: Moment) -> bool {
        use Demand::*;
        use Moment::*;
        let (next, paint) = match (*self, when) {
            (PaintQueued(trigger), Draw) => (Eligible(trigger), false),
            (WaitForDraw(trigger) | Eligible(trigger), Draw) => (Eligible(trigger), true),
            (Eligible(Trigger::Timeline), Advanced) => (PaintQueued(Trigger::Timeline), true),
            (Eligible(Trigger::Player), Input) => (PaintQueued(Trigger::Player), true),
            (PaintQueued(trigger), _) => (WaitForDraw(trigger), false),
            (Eligible(_) | WaitForDraw(_), _) => (*self, false),
        };
        *self = next;
        paint
    }
}

impl Sender {
    fn paint(&mut self, when: Moment) -> Result<()> {
        if let Control::Game { demand, .. } = &mut self.control
            && demand.request(when)
        {
            self.enqueue(Command::Present)?;
        }
        Ok(())
    }

    fn enqueue(&mut self, command: Command) -> Result<()> {
        let mut message = Queued::new(command, &self.used)?;
        #[cfg(windows)]
        if let Control::Game { freshness, .. } = &mut self.control {
            message.sample = match message.command {
                Command::Input(ref event) => freshness.input(event),
                Command::Advance(_) => freshness.advance(),
                Command::Present => crate::trace::timing::Freshness::draw(),
                _ => None,
            };
        }
        if let Control::Game { capture, .. } = &self.control {
            let Some(ordinary) = capture.intercept(message)? else {
                return Ok(());
            };
            message = ordinary;
        }
        self.channel
            .try_send(message)
            .map_err(|_| Error::Unavailable)
    }

    fn displayed(&mut self) -> Result<()> {
        match self.control {
            Control::AwaitingLogin => {
                let (sender, receiver) = mpsc::sync_channel(64);
                self.enqueue(Command::ActivateLogin(sender))?;
                self.control = Control::Login(receiver);
            }
            Control::AwaitingReplay => {
                let (sender, receiver) = mpsc::sync_channel(64);
                self.enqueue(Command::ActivateReplay(sender))?;
                self.control = Control::Replay(receiver);
            }
            _ => (),
        }
        Ok(())
    }

    fn send(&mut self, update: Update) -> Result<Delivery> {
        let mut delivery = Delivery::Observed;
        let command = match update {
            Update::Replay(request) => {
                // Until the first successful frame the original handler
                // runs. Its ensuing Invoke already mirrors the request.
                if !matches!(self.control, Control::Replay(_)) {
                    return Ok(Delivery::Observed);
                }
                delivery = Delivery::Consumed;
                Command::Replay(request)
            }
            Update::Connect(binding) => Command::Connect(binding),
            Update::Element(action, target) => Command::Element(action, target),
            Update::Write(op) => return self.args.write(op).map(|_| delivery),
            Update::Set(path, value) => Command::Set(path, self.args.resolve(&[value])?),
            Update::Invoke(method, values) => Command::Invoke(method, self.args.resolve(&values)?),
            Update::Advance(time) => Command::Advance(time),
            Update::Input(event) => {
                match self.control {
                    Control::Observe => (),
                    Control::Login(_) | Control::Replay(_) | Control::Game { .. } => {
                        delivery = Delivery::Consumed
                    }
                    Control::AwaitingLogin | Control::AwaitingReplay => {
                        // Keep the entire interaction in the original UI
                        // if it starts before our first successful display.
                        // Pointer motion alone never commits a choice.
                        if !event.is_movement() {
                            return Err(Error::Unavailable);
                        }
                    }
                }
                Command::Input(event)
            }
            Update::Resize(size) => {
                if self.requested == Some(size) {
                    return Ok(delivery);
                }
                self.requested = Some(size);
                Command::Resize(size)
            }
        };
        // Full or closed means the legacy movie must take over. Dropping
        // a single input would leave a key held or an old window open.
        let when = match command {
            Command::Advance(_) => Moment::Advanced,
            Command::Input(_) => Moment::Input,
            _ => Moment::Changed,
        };
        self.enqueue(command)?;
        self.paint(when)?;
        Ok(delivery)
    }
}

pub struct Screen {
    pub kind: Movie,
    sender: Mutex<Sender>,
    output: Arc<Mutex<Image>>,
    copied: Copied,
}

impl Screen {
    pub fn spawn(kind: Movie, bytes: &[u8]) -> Result<Self> {
        Self::start(Mount::copy(kind, bytes)?, Control::Observe)
    }

    pub fn login(bytes: &[u8]) -> Result<Self> {
        Self::start(
            Mount::copy(Movie::LoginMenu, bytes)?,
            Control::AwaitingLogin,
        )
    }

    pub fn replay(bytes: &[u8]) -> Result<Self> {
        Self::start(
            Mount::copy(Movie::ReplayPlayer, bytes)?,
            Control::AwaitingReplay,
        )
    }

    pub fn create(kind: Movie, bytes: &[u8], size: Viewport) -> Result<Self> {
        let control = match kind {
            Movie::LoginMenu => Control::AwaitingLogin,
            Movie::ReplayPlayer => Control::AwaitingReplay,
            Movie::Cursor => return Err(Error::Unavailable),
            Movie::PlayerIcons
            | Movie::DebugAnimations
            | Movie::Hud
            | Movie::MainMenu
            | Movie::LobbyMenu => Control::Observe,
        };
        let mount = if kind == Movie::PlayerIcons {
            Mount::copy(kind, bytes)?
        } else {
            Mount::Ready(kind.load(bytes)?)
        };
        let screen = Self::start(mount, control)?;
        screen.update(Update::Resize(size))?;
        let (reply, result) = mpsc::sync_channel(1);
        screen
            .sender
            .lock()
            .map_err(|_| Error::Unavailable)?
            .enqueue(Command::Prepare(reply))?;
        result
            .recv_timeout(if kind == Movie::LobbyMenu {
                Duration::from_secs(120)
            } else {
                Duration::from_secs(10)
            })
            .map_err(|_| Error::Startup)?;
        if kind == Movie::LoginMenu && screen.save_selected().is_none() {
            return Err(Error::Startup);
        }
        if matches!(kind, Movie::Hud | Movie::MainMenu | Movie::LobbyMenu) {
            let mut sender = screen.sender.lock().map_err(|_| Error::Unavailable)?;
            let (tx, rx) = mpsc::sync_channel(256);
            let capture = Capture::default();
            sender.enqueue(Command::ActivateGame(crate::game::Game::new(
                kind,
                tx,
                capture.clone(),
            )))?;
            sender.control = Control::Game {
                requests: rx,
                capture,
                demand: if kind == Movie::Hud {
                    Demand::WaitForDraw(Trigger::Timeline)
                } else {
                    Demand::WaitForDraw(Trigger::Player)
                },
                #[cfg(windows)]
                freshness: Default::default(),
            };
        }
        // Independent instances own all future inputs. The factory has
        // no other display or input handler to fall back to once accepted.
        screen
            .sender
            .lock()
            .map_err(|_| Error::Unavailable)?
            .displayed()?;
        Ok(screen)
    }

    pub fn restart(&self) -> Result<()> {
        if self.kind != Movie::PlayerIcons {
            return Err(Error::Unavailable);
        }
        let mut sender = self.sender.lock().map_err(|_| Error::Unavailable)?;
        sender.enqueue(Command::RestartIcons)?;
        sender.args = Arguments::default();
        Ok(())
    }

    fn start(mount: Mount, control: Control) -> Result<Self> {
        let kind = mount.kind();
        let (channel, receiver) = mpsc::sync_channel(4096);
        let output = Arc::new(Mutex::new(Image::Loading));
        let publisher = Publisher(output.clone());
        let copied = Copied::default();
        let worker_copied = copied.clone();
        // Construct, use and retire the entire live tree on this thread.
        std::thread::Builder::new()
            .name(format!("ui-{}", kind.name()))
            .stack_size(if cfg!(debug_assertions) {
                16 << 20
            } else {
                4 << 20
            })
            .spawn(move || {
                let result = Player::run(mount, receiver, publisher, worker_copied);
                if let Err(error) = result {
                    #[cfg(windows)]
                    crate::trace::failed(kind, &error);
                    #[cfg(not(windows))]
                    let _ = error;
                }
                #[cfg(windows)]
                crate::trace::worker_finished(kind);
            })?;
        Ok(Self {
            kind,
            sender: Mutex::new(Sender {
                channel,
                used: Arc::default(),
                args: Arguments::default(),
                requested: None,
                control,
            }),
            output,
            copied,
        })
    }

    pub fn update(&self, update: Update) -> Result<Delivery> {
        self.copied.publish();
        self.sender
            .lock()
            .map_err(|_| Error::Unavailable)?
            .send(update)
    }

    pub fn displayed(&self, _frame: &Frame) -> Result<()> {
        let mut sender = self.sender.lock().map_err(|_| Error::Unavailable)?;
        #[cfg(windows)]
        if let Control::Game { freshness, .. } = &mut sender.control {
            freshness.submitted(self.kind, _frame.inputs);
        }
        sender.displayed()
    }

    // The game reads this field inside its synchronous sign-in handler.
    // Queue the read behind prior writes and release the sender before
    // waiting. The movie thread never calls the game or waits for it.
    pub fn save_selected(&self) -> Option<bool> {
        if self.kind != Movie::LoginMenu {
            return None;
        }
        let (reply, result) = mpsc::sync_channel(1);
        {
            let mut sender = self.sender.lock().ok()?;
            sender.requested?;
            sender.enqueue(Command::ReadSave(reply)).ok()?;
        }
        result.recv_timeout(Duration::from_secs(5)).ok()?
    }

    pub fn next_login(&self) -> Option<LoginAction> {
        match &self.sender.lock().ok()?.control {
            Control::Login(queue) => queue.try_recv().ok(),
            _ => None,
        }
    }

    pub fn next_replay(&self) -> Option<ReplayAction> {
        match &self.sender.lock().ok()?.control {
            Control::Replay(queue) => queue.try_recv().ok(),
            _ => None,
        }
    }

    pub fn next_game(&self) -> Option<crate::game::Request> {
        match &self.sender.lock().ok()?.control {
            Control::Game { requests, .. } => requests.try_recv().ok(),
            _ => None,
        }
    }

    /// Settings populate while the menu is still hidden. A request
    /// made then cannot wait for the first visible Advance. Drain
    /// requests until the worker reaches the query, waking on either
    /// a callback or the answer. Never wait with the sender locked.
    pub fn query(
        &self,
        query: Query,
        mut dispatch: impl FnMut(crate::game::Request),
    ) -> Option<Answer> {
        if self.kind != Movie::LobbyMenu
            && query != Query::Finish
            && !(self.kind == Movie::Hud && matches!(query, Query::Hidden | Query::ActiveTab))
        {
            return None;
        }
        let (reply, response) = mpsc::channel();
        let _listening = {
            let mut sender = self.sender.lock().ok()?;
            let Control::Game { capture, .. } = &sender.control else {
                return None;
            };
            // on_message_typed calls back into this same movie. It
            // cannot service another command until the send returns.
            if query == Query::ActiveTab
                && let Some(id) = capture.private_tab()
            {
                return Some(Answer::Tab(id));
            }
            let listening = capture.listen(reply.clone())?;
            sender.enqueue(Command::Query(query, reply)).ok()?;
            listening
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            while let Some(request) = self.next_game() {
                dispatch(request);
            }
            let remaining = deadline.checked_duration_since(std::time::Instant::now())?;
            match response.recv_timeout(remaining).ok()? {
                Pulse::Request => (),
                Pulse::Answer(answer) => {
                    // The worker has handled every input sent before
                    // the query, a copy among them.
                    self.copied.publish();
                    return answer;
                }
            }
        }
    }

    pub fn frame(&self, size: Viewport) -> Result<Option<Frame>> {
        {
            let mut sender = self.sender.lock().map_err(|_| Error::Unavailable)?;
            sender.send(Update::Resize(size))?;
            #[cfg(windows)]
            if let Control::Game { freshness, .. } = &mut sender.control {
                freshness.display(self.kind);
            }
            sender.paint(Moment::Draw)?;
        }
        let image = self.output.lock().map_err(|_| Error::Unavailable)?;
        Ok(match &*image {
            Image::Loading => None,
            Image::Ready(frame) if frame.dimensions() == size.dimensions() => Some(frame.clone()),
            Image::Ready(_) => None,
            Image::Failed => return Err(Error::Unavailable),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_early_paint_per_draw_and_no_lost_changes() {
        use Moment::*;
        let mut demand = Demand::WaitForDraw(Trigger::Timeline);
        // The game can populate the settings page while it is hidden.
        for _ in 0..8 {
            assert!(!demand.request(Changed));
            assert!(!demand.request(Advanced));
        }
        assert!(demand.request(Draw));
        for _ in 0..3 {
            assert!(!demand.request(Changed));
            assert!(demand.request(Advanced));
            assert!(!demand.request(Draw));
        }
        // A late mouse event or resize still needs a frame, including
        // when there is no Advance while the game is paused.
        assert!(demand.request(Advanced));
        assert!(!demand.request(Changed));
        assert!(demand.request(Draw));
        assert!(!demand.request(Changed));
        assert!(demand.request(Draw));
        // After the menu closes there is at most one early paint.
        assert!(demand.request(Advanced));
        assert!(!demand.request(Advanced));
        assert!(!demand.request(Advanced));
        assert!(demand.request(Draw));
    }

    #[test]
    fn menus_only_start_early_for_input_and_keep_later_changes() {
        use Moment::*;
        let mut demand = Demand::WaitForDraw(Trigger::Player);
        assert!(!demand.request(Input));
        for _ in 0..3 {
            assert!(!demand.request(Advanced));
            assert!(!demand.request(Changed));
            assert!(demand.request(Draw));
        }
        assert!(!demand.request(Advanced));
        assert!(demand.request(Input));
        assert!(!demand.request(Draw));
        assert!(demand.request(Input));
        assert!(!demand.request(Changed));
        assert!(!demand.request(Input));
        assert!(demand.request(Draw));
        assert!(demand.request(Input));
        assert!(!demand.request(Advanced));
        assert!(demand.request(Draw));
    }

    #[test]
    fn tab_snapshot_only_answers_on_the_sending_thread_during_the_callback() {
        let capture = Capture::default();
        let tab = crate::game::TabId(31);
        capture.during(Some(tab), || {
            assert_eq!(capture.private_tab(), Some(tab));
            std::thread::scope(|s| {
                s.spawn(|| assert_eq!(capture.private_tab(), None))
                    .join()
                    .unwrap();
            });
            Value::Undefined
        });
        assert_eq!(capture.private_tab(), None);
        capture.during(None, || {
            assert_eq!(capture.private_tab(), None);
            Value::Undefined
        });
    }

    #[test]
    fn synchronous_replies_keep_order_and_exclude_other_threads_and_views() {
        let capture = Capture::default();
        let used = Arc::default();
        let command = |name: &str| {
            Queued::new(
                Command::Invoke(name.into(), Payload::Plain(Vec::new())),
                &used,
            )
            .unwrap()
        };
        let (value, replies) = capture.during(None, || {
            assert!(capture.intercept(command("root.first")).unwrap().is_none());
            assert!(
                Capture::default()
                    .intercept(command("other"))
                    .unwrap()
                    .is_some()
            );
            std::thread::scope(|s| {
                s.spawn(|| assert!(capture.intercept(command("parallel")).unwrap().is_some()))
                    .join()
                    .unwrap();
            });
            assert!(capture.intercept(command("root.second")).unwrap().is_none());
            Value::Bool(true)
        });
        assert_eq!(value, Value::Bool(true));
        assert_eq!(
            replies
                .iter()
                .map(|r| {
                    let Response::Invoke(path, _) = &r.update else {
                        panic!("expected a method reply")
                    };
                    assert!(matches!(r.request(), Ok(crate::ui::Request::Invoke(..))));
                    path.as_str()
                })
                .collect::<Vec<_>>(),
            ["root.first", "root.second"]
        );
        assert!(capture.intercept(command("after")).unwrap().is_some());
        assert_eq!(used.load(Ordering::Relaxed), "root.firstroot.second".len());
        drop(replies);
        assert_eq!(used.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn each_callback_owns_its_reply_batch_even_while_an_earlier_one_is_live() {
        let capture = Capture::default();
        let used = Arc::default();
        let (tx, rx) = mpsc::sync_channel(4);
        let driver = Driver::default();
        driver.activate_game(crate::game::Game::new(Movie::Hud, tx, capture.clone()));

        std::thread::scope(|s| {
            let used = Arc::clone(&used);
            s.spawn(move || {
                for (path, accepted) in [("root.first", false), ("root.second", true)] {
                    rx.recv().unwrap().dispatch(|_| {
                        let command = Command::Invoke(path.into(), Payload::Plain(Vec::new()));
                        let queued = Queued::new(command, &used).unwrap();
                        assert!(capture.intercept(queued).unwrap().is_none());
                        Value::Bool(accepted)
                    });
                }
            });
            let send = || driver.call("skhidChat", &[Value::from("hello"), Value::Number(6.)]);
            let (first, outer) = send();
            let (second, inner) = send();
            assert_eq!(first, Value::Bool(false));
            assert_eq!(second, Value::Bool(true));
            for (batch, expected) in [(inner, "root.second"), (outer, "root.first")] {
                let [reply] = batch.as_slice() else {
                    panic!("expected exactly one reply")
                };
                assert!(matches!(&reply.update, Response::Invoke(path, _) if path == expected));
            }
        });
        assert_eq!(used.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn outstanding_values_keep_their_allowance_until_consumed() {
        let command = || {
            Command::Invoke(
                "root.call".into(),
                Payload::Plain(vec![Value::List(vec![Value::Object(
                    [("a".into(), Value::String("п".into()))].into(),
                )])]),
            )
        };
        let size = 9 + 3 * 64 + 1 + 2;
        let used = Arc::new(AtomicUsize::new(IN_FLIGHT - size));
        let packet = Queued::new(command(), &used).unwrap();
        assert_eq!(used.load(Ordering::Relaxed), IN_FLIGHT);
        assert!(Queued::new(command(), &used).is_err());
        drop(packet);
        assert!(Queued::new(command(), &used).is_ok());
        assert_eq!(used.load(Ordering::Relaxed), IN_FLIGHT - size);
    }
}
