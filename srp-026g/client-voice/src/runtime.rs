//! Session lifecycle and the Windows voice worker. The game never shares
//! codec or WinMM memory with the worker; its controls and status are atomic,
//! how each place is heard one value under a lock.
use voice_abi::Channel;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TalkState {
    Idle,
    Talking { since: u32, channel: Channel },
    WaitingForRelease,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TalkAction {
    None,
    Start(Channel),
    Stop,
    Cap,
}
impl TalkState {
    /// `held`: the push-to-talk key held now. An utterance is of the key it
    /// began with: another key held in its place ends it, and starts its own.
    fn update(&mut self, now: u32, held: Option<Channel>, mic_on: bool) -> TalkAction {
        match (*self, held) {
            (Self::Idle, Some(channel)) if mic_on => {
                *self = Self::Talking { since: now, channel };
                TalkAction::Start(channel)
            }
            (Self::Talking { channel, .. }, held) if held != Some(channel) || !mic_on => {
                *self = Self::Idle;
                TalkAction::Stop
            }
            (Self::Talking { since, .. }, _) if now.wrapping_sub(since) >= 30_000 => {
                *self = Self::WaitingForRelease;
                TalkAction::Cap
            }
            (Self::WaitingForRelease, None) => {
                *self = Self::Idle;
                TalkAction::None
            }
            _ => TalkAction::None,
        }
    }
}

/// A WinMM ring is consumed in submission order, including after a pause
/// completes all buffers across the physical array's wrap boundary.
pub(crate) struct BufferOrder {
    next: usize,
}
impl BufferOrder {
    pub(crate) const fn new(next: usize) -> Self {
        Self { next }
    }
    pub(crate) fn next_ready(
        &mut self,
        count: usize,
        ready: impl FnOnce(usize) -> bool,
    ) -> Option<usize> {
        if !ready(self.next) {
            return None;
        }
        let index = self.next;
        self.next = (self.next + 1) % count;
        Some(index)
    }
}

/// The HELLO's period: every 250 ms until the relay's WELCOME (it knows the
/// seat's IP only once the match connection that `sv_start` begins is made),
/// then every 2 s.
pub(crate) const fn hello_every(welcomed: bool) -> u32 {
    if welcomed { 2_000 } else { 250 }
}

/// The longest the worker waits while it is busy (the playback open, a
/// microphone open, the microphone test under way) should no buffer come
/// back first: longer than a frame, so that the buffers' own return (every
/// 20 ms) is what wakes it, and well within the playback's queue (80 ms) and
/// the capture's (320 ms), so that a driver that never signalled would lose
/// nothing. It also keeps the microphone test's own times (its 10 s, a
/// notice's 2 s, the seconds its button shows).
pub(crate) const BUSY_MS: u32 = 30;

/// While a speaker's utterance waits for its frames (`Core::waiting`), the
/// worker takes the playback's frames on this clock, as it did all along,
/// and not as each buffer comes back: a datagram that comes just after a
/// buffer came back then still goes into it. (Taken at each buffer's return,
/// the first sound of an utterance came 4 ms later on average under Wine.)
pub(crate) const WAITING_MS: u32 = 5;

/// How long the worker waits after a pass at `now`, at most: until the first
/// of `due` (times of its clock; one already past, not at all), and no longer
/// than [`BUSY_MS`] while `busy`; None: until something wakes it. The game's
/// calls, a datagram and the devices' buffers wake it sooner.
pub(crate) fn wait_ms(now: u32, due: impl IntoIterator<Item = u32>, busy: bool) -> Option<u32> {
    due.into_iter()
        .map(|at| (at.wrapping_sub(now) as i32).max(0) as u32)
        .chain(busy.then_some(BUSY_MS))
        .min()
}

/// How often the drop log writes at most.
pub(crate) const DROP_LOG_MS: u32 = 10_000;

/// What the worker dropped since the log last said so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dropped {
    datagrams: u32,
    /// The first dropped datagram's reason; `None` for a receive error.
    first: Option<crate::wire::Malformed>,
}

/// The datagrams the worker drops (malformed, or a receive error) and the
/// frames its decoder refuses, for the log: the first at once, then a line
/// at most every [`DROP_LOG_MS`] with the counts, so a flood is one line.
#[derive(Default)]
pub(crate) struct DropLog {
    dropped: Option<Dropped>,
    /// The decoder's refusals ([`crate::Stats::undecodable`]) last logged.
    undecodable: u32,
    last_line: Option<u32>,
}
impl DropLog {
    pub(crate) fn drop(&mut self, reason: Option<crate::wire::Malformed>) {
        self.dropped = Some(match self.dropped {
            Some(dropped) => Dropped {
                datagrams: dropped.datagrams.saturating_add(1),
                ..dropped
            },
            None => Dropped {
                datagrams: 1,
                first: reason,
            },
        });
    }
    /// The line to log at `now`, if one is due; `undecodable` is the
    /// receiver's count so far.
    pub(crate) fn line(&mut self, now: u32, undecodable: u32) -> Option<String> {
        if self
            .last_line
            .is_some_and(|last| now.wrapping_sub(last) < DROP_LOG_MS)
        {
            return None;
        }
        let frames = undecodable.wrapping_sub(self.undecodable);
        if self.dropped.is_none() && frames == 0 {
            return None;
        }
        self.undecodable = undecodable;
        self.last_line = Some(now);
        let mut line = match self.dropped.take() {
            Some(Dropped {
                datagrams,
                first: Some(reason),
            }) => format!("dropped {datagrams} datagrams (the first: {reason})"),
            Some(Dropped {
                datagrams,
                first: None,
            }) => format!("dropped {datagrams} datagrams (the first: a receive error)"),
            None => String::new(),
        };
        if frames > 0 {
            if !line.is_empty() {
                line.push_str("; ");
            }
            line.push_str(&format!("{frames} frames the decoder refused"));
        }
        Some(line)
    }
}

/// The longest host `sv_start` takes, its NUL not counted.
pub(crate) const MAX_HOST: usize = 255;

/// `sv_start`'s host: UTF-8 of 1 to [`MAX_HOST`] bytes before its NUL. A
/// string with no NUL in its first `MAX_HOST + 1` bytes is refused without
/// reading further.
///
/// # Safety
/// `host` is null, or readable up to its NUL or `MAX_HOST + 1` bytes,
/// whichever comes first.
pub(crate) unsafe fn host_arg<'a>(host: *const std::ffi::c_char) -> Option<&'a str> {
    if host.is_null() {
        return None;
    }
    let mut len = 0;
    // SAFETY: each byte read is at most the NUL or MAX_HOST + 1 bytes in.
    while unsafe { *host.add(len) } != 0 {
        len += 1;
        if len > MAX_HOST {
            return None;
        }
    }
    if len == 0 {
        return None;
    }
    // SAFETY: the `len` bytes before the NUL were just read.
    let bytes = unsafe { std::slice::from_raw_parts(host.cast::<u8>(), len) };
    std::str::from_utf8(bytes).ok()
}

#[cfg(windows)]
mod platform {
    use super::{BUSY_MS, DropLog, TalkAction, TalkState, WAITING_MS, hello_every, host_arg, wait_ms};
    use crate::{
        Core, Encoder, FRAME, Heard, Hearing, Preprocessor, SLOTS, Sender,
        mic_test::{Ask, Devices, Door, Event, Shown, Test},
        microphone::{self, Device},
        radio::unit,
        receiver::Master,
        windows::{self, Datagrams, Input, Output, Signal},
        wire::{self, Message},
    };
    use voice_abi::{Channel, Microphone, MicrophoneId};
    use std::{
        ffi::c_char,
        io,
        net::{ToSocketAddrs, UdpSocket},
        sync::{
            Arc, Mutex, MutexGuard,
            atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::SeqCst},
        },
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };
    use windows_sys::Win32::System::{
        Diagnostics::Debug::OutputDebugStringA,
        Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST},
        LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN,
            GetModuleHandleExA,
        },
    };

    struct Controls {
        /// The push-to-talk key held: `sv_ptt`'s word.
        ptt: AtomicI32,
        mic: AtomicBool,
        volume: AtomicU32,
        /// How each slot is heard: a slot's whole state in one `sv_hear`.
        hearing: Mutex<Hearing>,
        muted: AtomicU32,
        hello: AtomicBool,
        /// The capture device the player chose (`sv_choose_microphone`);
        /// None: Windows' default.
        microphone: Mutex<Option<MicrophoneId>>,
    }
    static CONTROL: Controls = Controls {
        ptt: AtomicI32::new(0),
        mic: AtomicBool::new(true),
        volume: AtomicU32::new(1.0_f32.to_bits()),
        hearing: Mutex::new(Hearing::UNITY),
        muted: AtomicU32::new(0),
        hello: AtomicBool::new(false),
        microphone: Mutex::new(None),
    };
    fn volume() -> f32 {
        f32::from_bits(CONTROL.volume.load(SeqCst))
    }
    /// The capture device to open now: the chosen one where WinMM has it
    /// (found by its endpoint ID at each opening, so a device plugged in
    /// again is found whatever its number), else Windows' default.
    fn microphone_device() -> Device {
        let chosen = *CONTROL
            .microphone
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        chosen.map_or(Device::Default, |chosen| microphone::device(&chosen, &windows::endpoint_ids()))
    }

    struct Status {
        stop: AtomicBool,
        slot: AtomicI32,
        heard: AtomicU32,
        transmitting: AtomicBool,
        ids: [AtomicU32; SLOTS],
        /// The microphone test as the options' button shows it (a
        /// [`Shown`]'s word).
        test: AtomicU32,
        /// What the game asks of the microphone test, for this worker.
        door: Mutex<Door>,
        /// Set by the game's calls the worker acts on at once: the stop,
        /// push-to-talk, the settings, a mute, an ask of the test.
        wake: Signal,
    }
    impl Status {
        /// `asked`: what the worker finds asked at its first pass.
        fn new(asked: Option<Ask>) -> Option<Self> {
            Some(Self {
                stop: AtomicBool::new(false),
                slot: AtomicI32::new(-1),
                heard: AtomicU32::new(0),
                transmitting: AtomicBool::new(false),
                ids: std::array::from_fn(|_| AtomicU32::new(0)),
                test: AtomicU32::new(Shown::Idle.word()),
                door: Mutex::new(Door::Open(asked)),
                wake: Signal::new()?,
            })
        }
        /// The game's ask of the test, and the worker woken for it. False:
        /// the worker has left.
        fn ask(&self, ask: Ask) -> bool {
            let taken = self.door().ask(ask);
            self.wake.set();
            taken
        }
        fn door(&self) -> MutexGuard<'_, Door> {
            self.door.lock().unwrap_or_else(|error| error.into_inner())
        }
    }
    struct Session {
        host: String,
        port: u16,
        session: u32,
        status: Arc<Status>,
        worker: JoinHandle<()>,
    }
    enum Lifecycle {
        Stopped,
        Running(Session),
        /// No match: a worker for the microphone test alone ([`run_test`]).
        Testing {
            status: Arc<Status>,
            worker: JoinHandle<()>,
        },
        Broken,
    }
    static SESSION: Mutex<Lifecycle> = Mutex::new(Lifecycle::Stopped);
    // Reconnecting to the same match must not reuse an utterance id that
    // listeners already closed. Only the one active worker increments this.
    static NEXT_UTTERANCE: AtomicU32 = AtomicU32::new(1);
    /// The worker woken for a change of the game's controls that it acts on
    /// at once (push-to-talk, the microphone or hearing switched, a mute).
    fn wake() {
        let state = SESSION.lock().unwrap_or_else(|error| error.into_inner());
        if let Lifecycle::Running(Session { status, .. }) | Lifecycle::Testing { status, .. } = &*state {
            status.wake.set();
        }
    }

    /// The calling worker above the game's own threads: it captures and
    /// plays 20 ms at a time, and a game that takes every core must not hold
    /// it up past its devices' queues (a few ms of work each pass).
    fn raise_priority() {
        // SAFETY: the calling thread's own pseudo-handle.
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        }
    }
    fn say(message: &str) {
        let text = format!("skhid_voice: {message}\n\0");
        // SAFETY: text is NUL-terminated and lives for the synchronous call.
        unsafe {
            OutputDebugStringA(text.as_ptr());
        }
    }
    fn send(socket: &UdpSocket, bytes: &[u8]) {
        if !bytes.is_empty() {
            let _ = socket.send(bytes);
        }
    }
    fn stop_locked(state: &mut Lifecycle) {
        CONTROL.ptt.store(0, SeqCst);
        let previous = std::mem::replace(state, Lifecycle::Stopped);
        match previous {
            Lifecycle::Running(Session { status, worker, .. })
            | Lifecycle::Testing { status, worker } => {
                status.stop.store(true, SeqCst);
                status.wake.set();
                let deadline = Instant::now() + Duration::from_secs(3);
                while !worker.is_finished() && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(5));
                }
                if worker.is_finished() {
                    if worker.join().is_err() {
                        say("voice worker panicked");
                    }
                } else {
                    // The thread owns its buffers. Detaching preserves that
                    // ownership; a new session must not share its controls.
                    say("audio driver did not stop; voice stays off until restart");
                    *state = Lifecycle::Broken;
                }
            }
            Lifecycle::Broken => *state = Lifecycle::Broken,
            Lifecycle::Stopped => (),
        }
    }

    /// The worker's WinMM devices as the microphone test finds them: a
    /// microphone it opens signals the worker's `signal`.
    struct Winmm<'s> {
        playback: bool,
        signal: &'s Signal,
    }
    impl<'s> Devices for Winmm<'s> {
        type Microphone = Input<'s>;
        fn microphone(&mut self) -> Option<Input<'s>> {
            Input::open(microphone_device(), self.signal).ok()
        }
        fn playback(&self) -> bool {
            self.playback
        }
    }
    /// A pass of the microphone test: what the game asked of it since the
    /// last, then what its microphone captured and what is due.
    fn test_pass<'s>(
        test: &mut Test<Input<'s>>,
        status: &Status,
        signal: &'s Signal,
        now: u32,
        playback: bool,
        talking: bool,
    ) {
        let mut devices = Winmm { playback, signal };
        // The door is not held while the test opens or closes a device.
        let asked = status.door().take();
        match asked {
            Some(Ask::Press(volume)) => {
                test.apply(Event::Press { volume, talking }, now, &mut devices);
            }
            Some(Ask::Stop) => {
                test.apply(Event::Stop, now, &mut devices);
            }
            None => (),
        }
        test.apply(Event::Pass, now, &mut devices);
    }
    /// The worker of a microphone test with no match (the lobby): the two
    /// devices and the test, no socket and nothing of the relay. It leaves
    /// when the test is over, closing its devices on its own thread. Its
    /// devices' buffers (`devices`) and the game's asks wake it.
    fn run_test(status: Arc<Status>, devices: Signal) {
        raise_priority();
        let clock = Instant::now();
        let mut test = Test::Idle;
        let mut master = Master::new();
        // None: the press finds no playback device, and the button says so.
        let mut output = Output::open(&devices).ok();
        while !status.stop.load(SeqCst) {
            let now = clock.elapsed().as_millis() as u32;
            test_pass(&mut test, &status, &devices, now, output.is_some(), false);
            if let Some(device) = &mut output {
                let mut test_devices = Winmm { playback: true, signal: &devices };
                let play = || {
                    let own = test.apply(Event::Play, now, &mut test_devices);
                    master.centred(&own.unwrap_or([0.; FRAME]))
                };
                if device.pump(play).is_err() {
                    output = None;
                }
            }
            status.test.store(test.shown(now).word(), SeqCst);
            if test.is_idle() && status.door().shut() {
                // The device still holds the last frames it was handed.
                thread::sleep(Duration::from_millis(100));
                break;
            }
            windows::wait([&status.wake, &devices], Some(BUSY_MS));
        }
        status.test.store(Shown::Idle.word(), SeqCst);
    }

    /// A match's worker. Between passes it waits: for the game's calls it
    /// acts on at once (`status.wake`), a datagram, its devices' buffers
    /// (`devices`: the playback's every 20 ms, and the microphone's while
    /// it is open; while a speaker waits for its frames, the playback's
    /// 5 ms clock in their place: [`WAITING_MS`]) and the next thing due on
    /// its clock. The playback is fed
    /// all along, silence too: paused while nothing played, its restart put
    /// the next voice heard 20 ms later under Wine (voice-chat.md, "The
    /// worker's waits").
    fn run(
        datagrams: Datagrams,
        devices: Signal,
        session: u32,
        status: Arc<Status>,
        mut core: Core,
        mut encoder: Encoder,
        mut preprocessor: Preprocessor,
    ) {
        raise_priority();
        let clock = Instant::now();
        let socket = &datagrams.socket;
        let mut sender = Sender::new(session, NEXT_UTTERANCE.load(SeqCst) as u16);
        let mut talk = TalkState::Idle;
        let mut input: Option<Input> = None;
        let mut output: Option<Output> = None;
        let mut output_retry: Option<u32> = None;
        let mut next_mix = 0_u32;
        let mut last_hello = None;
        let mut ending: Option<(Vec<u8>, u8, u32)> = None;
        let mut applied_mute = u32::MAX;
        let mut receiving = true;
        let mut test = Test::Idle;
        let mut drops = DropLog::default();
        let mut bytes = [0_u8; 464];
        while !status.stop.load(SeqCst) {
            let now = clock.elapsed().as_millis() as u32;
            let hears = volume() > 0.0;
            let muted = CONTROL.muted.load(SeqCst);
            if muted != applied_mute || hears != receiving {
                core.mute(if hears { muted } else { u32::MAX });
                applied_mute = muted;
                receiving = hears;
            }
            // Bound each poll even if the peer floods the socket, so capture,
            // playback and stop cannot be starved by network traffic.
            // The socket is connected to the relay: the system passes on no
            // datagram from another address. What the relay sends is still
            // parsed once here; anything malformed is dropped and logged.
            for _ in 0..64 {
                let received = match socket.recv(&mut bytes) {
                    Ok(count) => bytes.get(..count).unwrap_or(&[]),
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    // A datagram larger than the buffer, or an ICMP answer:
                    // that one is gone, the next may be good.
                    Err(_) => {
                        drops.drop(None);
                        continue;
                    }
                };
                match wire::parse(received) {
                    Ok(Message::Welcome { slot }) => status.slot.store(i32::from(slot), SeqCst),
                    Ok(Message::Roster { entries }) => {
                        let mut roster = [0_u32; SLOTS];
                        for (slot, id) in entries {
                            if let Some(place) = roster.get_mut(usize::from(slot)) {
                                *place = id;
                            }
                        }
                        for ((slot, id), known) in roster.into_iter().enumerate().zip(&status.ids) {
                            let previous = known.swap(id, SeqCst);
                            if previous != 0 && previous != id {
                                // Decoder history and utterance tombstones belong
                                // to an account, not the place a late joiner reused.
                                core.reset_slot(slot as u8);
                            }
                        }
                    }
                    Ok(
                        message @ (Message::RelayStart { .. }
                        | Message::RelayAudio { .. }
                        | Message::RelayEnd { .. }),
                    ) => {
                        if hears {
                            core.receive(&message, now);
                        }
                    }
                    Ok(
                        Message::Hello { .. }
                        | Message::Start { .. }
                        | Message::Audio { .. }
                        | Message::End { .. },
                    ) => drops.drop(Some(wire::Malformed::FromClient)),
                    Err(reason) => drops.drop(Some(reason)),
                }
            }
            if let Some(line) = drops.line(now, core.stats().undecodable) {
                say(&line);
            }
            let every = hello_every(status.slot.load(SeqCst) >= 0);
            if CONTROL.hello.swap(false, SeqCst)
                || last_hello.is_none_or(|last| now.wrapping_sub(last) >= every)
            {
                send(socket, &wire::hello(session, hears, muted));
                last_hello = Some(now);
            }

            if output.is_none() && output_retry.is_none_or(|last| now.wrapping_sub(last) >= 5_000) {
                match Output::open(&devices) {
                    Ok(device) => output = Some(device),
                    Err(_) => {
                        output_retry = Some(now);
                        say("no output device; retry in 5 seconds");
                    }
                }
            }
            // How each place is heard is read here, at the playback's pace;
            // nothing wakes the worker for it (sv_hear, each frame of the game).
            let hearing = *CONTROL
                .hearing
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let level = volume();
            if let Some(device) = &mut output {
                // The microphone test's playback under the voices: nothing
                // of the test goes anywhere else from here.
                let mut test_devices = Winmm { playback: true, signal: &devices };
                let mix = || {
                    let own = test.apply(Event::Play, now, &mut test_devices);
                    core.mix_over(own.as_ref(), level, &hearing, now)
                };
                if device.pump(mix).is_err() {
                    output = None;
                    output_retry = Some(now);
                    say("output device failed; retry in 5 seconds");
                }
                next_mix = now;
            } else {
                // Keep timeout and speaker status current without an output
                // device. A long scheduling pause cannot cause a busy loop.
                // Signed: a next mix still ahead of now is not a pause (as
                // unsigned it was, and every 5 ms pass mixed a frame: the
                // jitter buffers drained 4 times too fast).
                if (now.wrapping_sub(next_mix) as i32) > 200 {
                    next_mix = now;
                }
                let mut count = 0;
                while (now.wrapping_sub(next_mix) as i32) >= 0 && count < 10 {
                    core.mix(level, &hearing, next_mix);
                    next_mix = next_mix.wrapping_add(20);
                    count += 1;
                }
            }
            status.heard.store(core.talking(&hearing, now), SeqCst);

            let held = Channel::of_ptt(CONTROL.ptt.load(SeqCst));
            test_pass(&mut test, &status, &devices, now, output.is_some(), held.is_some());
            let action = talk.update(now, held, CONTROL.mic.load(SeqCst));
            if matches!(action, TalkAction::Start(_)) {
                // Talking wins: the test ends, and its capture device is
                // closed before the transmission opens its own.
                let playback = output.is_some();
                test.apply(Event::Talk, now, &mut Winmm { playback, signal: &devices });
            }
            match action {
                TalkAction::Start(channel) => match Input::open(microphone_device(), &devices) {
                    Ok(device) => {
                        input = Some(device);
                        status.transmitting.store(true, SeqCst);
                        ending = None;
                        send(socket, &sender.start(now, channel));
                        NEXT_UTTERANCE.fetch_add(1, SeqCst);
                    }
                    Err(_) => {
                        talk = TalkState::WaitingForRelease;
                        say("no microphone; retry on the next push-to-talk press");
                    }
                },
                TalkAction::Stop | TalkAction::Cap => {
                    status.transmitting.store(false, SeqCst);
                    if let Some(bytes) = sender.flush() {
                        send(socket, &bytes);
                    }
                    if let Some(bytes) = sender.end() {
                        send(socket, &bytes);
                        ending = Some((bytes, 2, now.wrapping_add(30)));
                    }
                    // Close on release: no buffered microphone samples from
                    // this press can be sent at the start of the next one.
                    input = None;
                }
                TalkAction::None => (),
            }
            if let Some(device) = &mut input {
                let result = device.pump(|mut pcm| {
                    preprocessor.run(&mut pcm);
                    if let Ok(frame) = encoder.encode(&pcm)
                        && let Some(bytes) = sender.frame(&frame)
                    {
                        send(socket, &bytes);
                    }
                });
                if result.is_err() {
                    status.transmitting.store(false, SeqCst);
                    if let Some(bytes) = sender.flush() {
                        send(socket, &bytes);
                    }
                    if let Some(bytes) = sender.end() {
                        send(socket, &bytes);
                    }
                    input = None;
                    talk = TalkState::WaitingForRelease;
                    say("microphone failed; retry on the next press");
                }
            }
            if let Some((bytes, remaining, due)) = &mut ending
                && (now.wrapping_sub(*due) as i32) >= 0
            {
                send(socket, bytes);
                *remaining -= 1;
                *due = now.wrapping_add(30);
                if *remaining == 0 {
                    ending = None;
                }
            }
            status.test.store(test.shown(now).word(), SeqCst);
            // Busy while a device is open or the test is under way: their
            // buffers come back every frame. And the clock: the next HELLO,
            // an END's repeat, without an output device its retry and the
            // mix's clock, and while a speaker waits for its frames the
            // playback's (WAITING_MS) in place of its buffers' return.
            let waiting = output.is_some() && core.waiting();
            let due = [
                last_hello.map(|last: u32| last.wrapping_add(every)),
                ending.as_ref().map(|&(_, _, due)| due),
                output_retry.filter(|_| output.is_none()).map(|last| last.wrapping_add(5_000)),
                output.is_none().then_some(next_mix),
                waiting.then(|| now.wrapping_add(WAITING_MS)),
            ];
            let busy = output.is_some() || input.is_some() || !test.is_idle();
            let ms = wait_ms(now, due.into_iter().flatten(), busy);
            if waiting {
                windows::wait([&status.wake, &datagrams.signal], ms);
            } else {
                windows::wait([&status.wake, &datagrams.signal, &devices], ms);
            }
        }
        if let Some(bytes) = sender.flush() {
            send(socket, &bytes);
        }
        if let Some(bytes) = sender.end() {
            send(socket, &bytes);
        }
        status.transmitting.store(false, SeqCst);
        // Devices, codec and socket are dropped on their owning worker.
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn sv_version() -> i32 {
        i32::from(voice_abi::ABI_VERSION)
    }
    /// The host may FreeLibrary while a worker owns executable code.
    /// Pinning keeps code and static controls alive until process exit.
    fn pin() -> bool {
        let mut module = std::ptr::null_mut();
        // SAFETY: an address of this module and a valid output pointer.
        let pinned = unsafe {
            GetModuleHandleExA(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                sv_version as *const () as *const u8,
                &mut module,
            )
        };
        pinned != 0
    }

    /// Start voice for a match. Returns zero on success.
    ///
    /// # Safety
    /// `host` is either null or points to a readable NUL-terminated string
    /// for this call, as required by the shared voice ABI.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sv_start(host: *const c_char, port: u32, session: u32) -> i32 {
        if port == 0 || port > u32::from(u16::MAX) {
            return 1;
        }
        // SAFETY: the caller supplies null or a readable NUL-terminated
        // string; host_arg reads no further than its NUL or 256 bytes.
        let Some(host) = (unsafe { host_arg(host) }) else {
            return 1;
        };
        let mut state = SESSION.lock().unwrap_or_else(|error| error.into_inner());
        if matches!(*state, Lifecycle::Broken) {
            return 8;
        }
        if let Lifecycle::Running(current) = &*state
            && current.host == host
            && current.port == port as u16
            && current.session == session
        {
            return 0;
        }
        stop_locked(&mut state);
        if matches!(*state, Lifecycle::Broken) {
            return 8;
        }
        let Ok(mut addresses) = (host, port as u16).to_socket_addrs() else {
            return 4;
        };
        let Some(address) = addresses.find(|address| address.is_ipv4()) else {
            return 4;
        };
        let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
            return 5;
        };
        if socket.connect(address).is_err() || socket.set_nonblocking(true).is_err() {
            return 5;
        }
        let Some(datagrams) = Datagrams::new(socket) else {
            return 5;
        };
        let Ok(core) = Core::new() else {
            return 6;
        };
        let Ok(encoder) = Encoder::new() else {
            return 6;
        };
        let Ok(preprocessor) = Preprocessor::new() else {
            return 6;
        };
        if !pin() {
            return 7;
        }
        let (Some(status), Some(devices)) = (Status::new(None), Signal::new()) else {
            return 7;
        };
        let status = Arc::new(status);
        let worker_status = Arc::clone(&status);
        let Ok(worker) = thread::Builder::new().name("skhid-voice".into()).spawn(move || {
            run(datagrams, devices, session, worker_status, core, encoder, preprocessor)
        }) else {
            return 7;
        };
        *state = Lifecycle::Running(Session {
            host: host.into(),
            port: port as u16,
            session,
            status,
            worker,
        });
        0
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_stop() {
        stop_locked(&mut SESSION.lock().unwrap_or_else(|error| error.into_inner()));
    }
    /// The push-to-talk key held now (`voice_abi::Ptt`): 0 none, else a
    /// channel's word.
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_ptt(held: i32) {
        if CONTROL.ptt.swap(held, SeqCst) != held {
            wake();
        }
    }
    /// The "Voice chat" volume (0..1; 0 hears nothing) and "Use microphone".
    /// The worker is woken when either switch changes; the volume itself is
    /// read as it mixes.
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_settings(volume: f32, mic_on: i32) {
        let level = unit(volume);
        let previous = f32::from_bits(CONTROL.volume.swap(level.to_bits(), SeqCst));
        let mic = CONTROL.mic.swap(mic_on != 0, SeqCst) != (mic_on != 0);
        let hears = (previous > 0.0) != (level > 0.0);
        if hears {
            CONTROL.hello.store(true, SeqCst);
        }
        if hears || mic {
            wake();
        }
    }
    /// How the slot is heard from now on (`voice_abi::Hear`): its 10 m
    /// voice's gain in each ear, how muffled it is, and which of its radio
    /// calls are heard (`voice_abi::OnRadio`). A slot past the 20 changes
    /// nothing.
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_hear(slot: i32, left: f32, right: f32, muffle: f32, radio: i32) {
        if let Ok(slot) = usize::try_from(slot) {
            CONTROL
                .hearing
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .set(slot, Heard::of_call(left, right, muffle, radio));
        }
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_mute(mask: u32) {
        if CONTROL.muted.swap(mask, SeqCst) != mask {
            CONTROL.hello.store(true, SeqCst);
            wake();
        }
    }
    // Both sides compile against the same signature table; changing an export
    // without changing the shared ABI is a compile error.
    const _: voice_abi::Api = voice_abi::Api {
        version: sv_version,
        start: sv_start,
        stop: sv_stop,
        ptt: sv_ptt,
        settings: sv_settings,
        hear: sv_hear,
        mute: sv_mute,
        talking: sv_talking,
        slot: sv_slot,
        voice_id: sv_voice_id,
        test_press: sv_test_press,
        test_stop: sv_test_stop,
        test_state: sv_test_state,
        microphones: sv_microphones,
        choose_microphone: sv_choose_microphone,
    };
    /// The options' Microphone list (`voice_abi::Microphones`): the capture
    /// devices now into the game's room of `room` of them; how many. Windows
    /// is asked on a thread of the DLL's own, so COM (MMDevice's whole names)
    /// is started and ended there, never on the game's thread.
    ///
    /// # Safety
    /// `out` is null or writable for `room` devices, for the call.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sv_microphones(out: *mut Microphone, room: u32) -> u32 {
        if out.is_null() || room == 0 {
            return 0;
        }
        let found = thread::scope(|scope| {
            thread::Builder::new()
                .name("skhid-voice-devices".into())
                .spawn_scoped(scope, windows::microphones)
                .ok()
                .and_then(|lister| lister.join().ok())
        })
        .unwrap_or_default();
        // SAFETY: the caller's room of `room` devices.
        let room = unsafe { std::slice::from_raw_parts_mut(out, room as usize) };
        microphone::list(&found, room) as u32
    }
    /// The capture device push-to-talk and the test open from the next
    /// opening (`voice_abi::ChooseMicrophone`): an endpoint ID, or null (or
    /// not an ID) for Windows' default.
    ///
    /// # Safety
    /// `id` is null or a readable NUL-terminated string, for the call.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sv_choose_microphone(id: *const c_char) {
        let chosen = if id.is_null() {
            None
        } else {
            // SAFETY: the caller's NUL-terminated string. An ID is shorter
            // than its room: a longer string is read no further.
            let mut len = 0;
            while len < voice_abi::MICROPHONE_ID && unsafe { *id.add(len) } != 0 {
                len += 1;
            }
            // SAFETY: the `len` bytes before the NUL (or the room) just read.
            MicrophoneId::parse(unsafe { std::slice::from_raw_parts(id.cast::<u8>(), len) })
        };
        *CONTROL
            .microphone
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = chosen;
    }
    fn read_status<T>(default: T, read: impl FnOnce(&Status) -> T) -> T {
        let state = SESSION.lock().unwrap_or_else(|error| error.into_inner());
        if let Lifecycle::Running(session) = &*state {
            read(&session.status)
        } else {
            default
        }
    }
    /// The slots heard talking now, on whichever channel, and this game's
    /// own while its microphone is sent (bit 31 before the relay gave it one).
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_talking() -> u32 {
        read_status(0, |status| {
            let mut mask = if volume() > 0.0 {
                status.heard.load(SeqCst) & !CONTROL.muted.load(SeqCst)
            } else {
                0
            };
            if CONTROL.ptt.load(SeqCst) != 0
                && CONTROL.mic.load(SeqCst)
                && status.transmitting.load(SeqCst)
            {
                let slot = status.slot.load(SeqCst);
                mask |= if slot >= 0 && slot < SLOTS as i32 {
                    1 << slot
                } else {
                    1 << 31
                };
            }
            mask
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_slot() -> i32 {
        read_status(-1, |status| status.slot.load(SeqCst))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_voice_id(slot: i32) -> u32 {
        read_status(0, |status| {
            usize::try_from(slot)
                .ok()
                .and_then(|slot| status.ids.get(slot))
                .map_or(0, |id| id.load(SeqCst))
        })
    }
    /// The options' "Test microphone" button, with the "Voice chat" volume
    /// as its slider stands (0..1).
    /// The test is the worker's: a match's, or with no match one of its own.
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_test_press(volume: f32) {
        let ask = Ask::Press(unit(volume));
        let mut state = SESSION.lock().unwrap_or_else(|error| error.into_inner());
        let taken = match &*state {
            Lifecycle::Running(Session { status, .. }) | Lifecycle::Testing { status, .. } => {
                status.ask(ask)
            }
            Lifecycle::Stopped => false,
            Lifecycle::Broken => return,
        };
        if taken || !pin() {
            return;
        }
        // No worker, or one that has left as its test was over (it closes
        // its devices by itself; its handle goes here): a new one, which
        // finds the press at its first pass.
        let (Some(status), Some(devices)) = (Status::new(Some(ask)), Signal::new()) else {
            *state = Lifecycle::Stopped;
            return;
        };
        let status = Arc::new(status);
        let worker_status = Arc::clone(&status);
        *state = match thread::Builder::new()
            .name("skhid-voice-test".into())
            .spawn(move || run_test(worker_status, devices))
        {
            Ok(worker) => Lifecycle::Testing { status, worker },
            Err(_) => Lifecycle::Stopped,
        };
    }
    /// The test stopped, if one runs.
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_test_stop() {
        let state = SESSION.lock().unwrap_or_else(|error| error.into_inner());
        if let Lifecycle::Running(Session { status, .. }) | Lifecycle::Testing { status, .. } =
            &*state
        {
            status.ask(Ask::Stop);
        }
    }
    /// What the test does now, as its button shows it ([`Shown::word`]).
    #[unsafe(no_mangle)]
    pub extern "C" fn sv_test_state() -> u32 {
        let state = SESSION.lock().unwrap_or_else(|error| error.into_inner());
        match &*state {
            Lifecycle::Running(Session { status, .. }) | Lifecycle::Testing { status, .. } => {
                status.test.load(SeqCst)
            }
            Lifecycle::Stopped | Lifecycle::Broken => Shown::Idle.word(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completed_buffers_keep_capture_order_after_a_pause() {
        let mut order = BufferOrder::new(2);
        // Buffers 0/1 were requeued before the worker was descheduled. The
        // next four captured PCM frames occupy physical slots 2, 3, 0, 1.
        let frames = [30, 40, 10, 20];
        let mut ready = [true; 4];
        let mut sent = Vec::new();
        while let Some(index) = order.next_ready(4, |index| ready[index]) {
            sent.push(frames[index]);
            ready[index] = false;
        }
        assert_eq!(sent, [10, 20, 30, 40]);
        ready[3] = true;
        assert_eq!(order.next_ready(4, |index| ready[index]), None);
        ready[2] = true;
        assert_eq!(order.next_ready(4, |index| ready[index]), Some(2));
    }
    const RADIO: Option<Channel> = Some(Channel::Radio);
    const START: TalkAction = TalkAction::Start(Channel::Radio);
    #[test]
    fn thirty_seconds_requires_release_even_when_mic_is_toggled() {
        let mut state = TalkState::Idle;
        assert_eq!(state.update(7, RADIO, true), START);
        assert_eq!(state.update(30_006, RADIO, true), TalkAction::None);
        assert_eq!(state.update(30_007, RADIO, true), TalkAction::Cap);
        assert_eq!(state.update(30_008, RADIO, false), TalkAction::None);
        assert_eq!(state.update(30_009, RADIO, true), TalkAction::None);
        assert_eq!(state.update(30_010, None, true), TalkAction::None);
        assert_eq!(state.update(30_011, RADIO, true), START);
    }
    #[test]
    fn disabling_microphone_ends_current_utterance() {
        let mut state = TalkState::Idle;
        assert_eq!(state.update(0, RADIO, false), TalkAction::None);
        assert_eq!(state.update(1, RADIO, true), START);
        assert_eq!(state.update(2, RADIO, false), TalkAction::Stop);
        assert_eq!(state.update(3, None, true), TalkAction::None);
    }
    #[test]
    fn an_utterance_is_of_the_key_it_began_with() {
        let mut state = TalkState::Idle;
        assert_eq!(state.update(0, Some(Channel::Near), true), TalkAction::Start(Channel::Near));
        assert_eq!(state.update(1, RADIO, true), TalkAction::Stop);
        assert_eq!(state.update(2, RADIO, true), START);
        assert_eq!(state.update(3, Some(Channel::All), true), TalkAction::Stop);
        assert_eq!(state.update(4, Some(Channel::All), true), TalkAction::Start(Channel::All));
        assert_eq!(state.update(5, None, true), TalkAction::Stop);
    }
    #[test]
    fn talk_limit_survives_millisecond_wrap() {
        let mut state = TalkState::Idle;
        assert_eq!(state.update(u32::MAX - 5, RADIO, true), START);
        assert_eq!(state.update(29_993, RADIO, true), TalkAction::None);
        assert_eq!(state.update(29_994, RADIO, true), TalkAction::Cap);
    }

    use crate::{Core, Encoder, FRAME, Hearing, Stereo, tests::voiced, wire::Message};
    use std::collections::VecDeque;

    #[test]
    fn the_wait_is_until_the_first_thing_due() {
        // Nothing busy: the next HELLO, wherever the clock is (also across
        // its wrap).
        assert_eq!(wait_ms(1_000, [3_000], false), Some(2_000));
        assert_eq!(wait_ms(u32::MAX - 100, [1_899], false), Some(2_000));
        assert_eq!(wait_ms(1_000, [3_000, 1_030], false), Some(30));
        // Something past due: at once.
        assert_eq!(wait_ms(1_000, [3_000, 990], false), Some(0));
        // Busy: a frame and a half at most, sooner when something is due.
        assert_eq!(wait_ms(1_000, [3_000], true), Some(BUSY_MS));
        assert_eq!(wait_ms(1_000, [1_010], true), Some(10));
        // Nothing at all (the microphone test's own worker is always busy).
        assert_eq!(wait_ms(1_000, [], false), None);
        assert_eq!(hello_every(false), 250);
        assert_eq!(hello_every(true), 2_000);
    }

    /// What a scripted match brings the worker, each at its time: the
    /// relay's datagrams (its answer to each HELLO apart) and the game's calls.
    #[derive(Clone)]
    enum Scripted {
        Datagram(Message),
        Key(Option<Channel>),
        Stop,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Woke {
        Start,
        /// A call of the game (`status.wake`).
        Game,
        /// A datagram (the socket's signal).
        Datagram,
        /// A buffer of the playback (or the microphone) back.
        Device,
        /// The wait's limit.
        Clock,
    }
    #[derive(Default)]
    struct Paced {
        passes: Vec<(u32, Woke)>,
        hellos: Vec<u32>,
        /// When a speaker came into the talking list.
        heard: Vec<u32>,
        /// When a push-to-talk's microphone was opened.
        talked: Vec<u32>,
        /// Each frame of the mix given to the playback, by the time its
        /// buffer came back.
        given: Vec<(u32, Stereo)>,
    }
    /// The match worker's passes over `script` until `end` (or its stop),
    /// paced as `platform::run` paces them, with made-up signals and devices:
    /// it wakes at once for a datagram or a call of the game (the socket's
    /// and `status.wake`), for the playback's buffers every 20 ms (it is fed
    /// all along; the microphone's, while it is open, here on the same
    /// grid) but while a speaker waits for its frames, and when [`wait_ms`]
    /// says. The relay answers each HELLO 15 ms
    /// later. What stands in for Windows here is the signals: that a datagram
    /// or a call does set them is the DLL's, run under Wine (voice-chat.md,
    /// "The worker's waits").
    fn paced(script: Vec<(u32, Scripted)>, end: u32) -> Paced {
        let mut script = VecDeque::from(script);
        let mut answers = VecDeque::new();
        let mut core = Core::new().unwrap();
        let (mut talk, mut held) = (TalkState::Idle, None);
        // An END's two repeats: how many are left, and when the next is due.
        let mut ending: Option<(u8, u32)> = None;
        let (mut welcomed, mut last_hello) = (false, None::<u32>);
        let mut talking = 0;
        let mut paced = Paced::default();
        let (mut before, mut now, mut woke) = (0, 0, Woke::Start);
        while now < end {
            paced.passes.push((now, woke));
            while answers.front().is_some_and(|&at| at <= now) {
                answers.pop_front();
                welcomed = true;
            }
            while let Some(&(at, _)) = script.front()
                && at <= now
            {
                match script.pop_front().unwrap().1 {
                    Scripted::Datagram(message) => core.receive(&message, at),
                    Scripted::Key(key) => held = key,
                    Scripted::Stop => return paced,
                }
            }
            let every = hello_every(welcomed);
            if last_hello.is_none_or(|last| now - last >= every) {
                paced.hellos.push(now);
                last_hello = Some(now);
                answers.push_back(now + 15);
            }
            for slot in before / 20..now / 20 {
                paced.given.push(((slot + 1) * 20, core.mix(1., &Hearing::UNITY, now)));
            }
            let heard = core.talking(&Hearing::UNITY, now);
            if heard != 0 && talking == 0 {
                paced.heard.push(now);
            }
            talking = heard;
            match talk.update(now, held, true) {
                TalkAction::Start(_) => paced.talked.push(now),
                TalkAction::Stop | TalkAction::Cap => ending = Some((2, now + 30)),
                TalkAction::None => (),
            }
            if let Some((left, due)) = ending
                && due <= now
            {
                ending = (left > 1).then_some((left - 1, now + 30));
            }
            let waiting = core.waiting();
            let due = [
                Some(last_hello.unwrap() + every),
                ending.map(|(_, due)| due),
                waiting.then_some(now + WAITING_MS),
            ];
            let ms = wait_ms(now, due.into_iter().flatten(), true);
            let next = [
                ms.map(|ms| (now + ms, Woke::Clock)),
                (!waiting).then_some(((now / 20 + 1) * 20, Woke::Device)),
                answers.front().map(|&at| (at, Woke::Datagram)),
                script.front().map(|(at, scripted)| {
                    (*at, if matches!(scripted, Scripted::Datagram(_)) { Woke::Datagram } else { Woke::Game })
                }),
            ];
            // The first; of two at once, the signal's.
            (before, (now, woke)) = (now, next.into_iter().flatten().min_by_key(|&(at, woke)| (at, woke == Woke::Clock)).unwrap());
        }
        paced
    }

    #[test]
    fn an_idle_minute_wakes_the_worker_at_the_playbacks_pace() {
        let paced = paced(Vec::new(), 60_000);
        // A HELLO every 2 s once the relay has answered (every 250 ms
        // before), in a pass of the playback's buffers.
        assert_eq!(paced.hellos, (0..30).map(|n| n * 2_000).collect::<Vec<_>>());
        // The playback's 50 buffers a second and the relay's 30 answers:
        // 3 030 passes, where a pass every 5 ms was 12 000. The limit of the
        // wait never comes first.
        assert_eq!(paced.passes.len(), 3_030);
        assert!(paced.passes.iter().all(|&(at, woke)| match woke {
            Woke::Start => at == 0,
            Woke::Device => at % 20 == 0,
            Woke::Datagram => at % 2_000 == 15,
            Woke::Game | Woke::Clock => false,
        }));
    }

    #[test]
    fn a_datagram_a_key_and_the_stop_are_taken_in_the_pass_they_wake() {
        let start = Message::RelayStart { slot: 4, utt: 1, channel: Channel::Radio, ms: 0 };
        let script = vec![
            (10_007, Scripted::Datagram(start)),
            (20_103, Scripted::Key(Some(Channel::Near))),
            (20_603, Scripted::Key(None)),
            (30_011, Scripted::Stop),
        ];
        let paced = paced(script, 60_000);
        let woke = |at| paced.passes.iter().find(|&&(pass, _)| pass == at).map(|&(_, woke)| woke);
        // A speaker's START: a pass at once, which lists it as talking.
        assert_eq!((woke(10_007), paced.heard.as_slice()), (Some(Woke::Datagram), &[10_007][..]));
        // The key: a pass at once, which opens the microphone; it is let go
        // in the pass of its release.
        assert_eq!((woke(20_103), paced.talked.as_slice()), (Some(Woke::Game), &[20_103][..]));
        assert_eq!(woke(20_603), Some(Woke::Game));
        // The clock wakes it while the START waits for its frames (the 1 s
        // until it times out, every 5 ms), and for the END's two repeats.
        let clock: Vec<_> = paced.passes.iter().filter(|&&(_, woke)| woke == Woke::Clock).map(|&(at, _)| at).collect();
        assert!(clock.iter().all(|&at| (10_007..11_030).contains(&at) || at == 20_633 || at == 20_663), "{clock:?}");
        assert_eq!(clock.iter().filter(|&&at| at > 11_030).count(), 2);
        assert!(clock.iter().filter(|&&at| at < 11_030).count() > 190);
        // The stop: its pass is the last.
        assert_eq!(paced.passes.last(), Some(&(30_011, Woke::Game)));
    }

    /// The same datagrams in the loop of before: a pass every 5 ms from
    /// `phase`, each taking the datagrams come by then and giving the
    /// playback's buffers back since the last pass a frame each.
    fn polled(script: &[(u32, Scripted)], end: u32, phase: u32) -> Vec<(u32, Stereo)> {
        let mut core = Core::new().unwrap();
        let mut given = Vec::new();
        let mut items = script.iter().peekable();
        let mut before = 0;
        for now in (phase..end).step_by(5) {
            while let Some((_, scripted)) = items.next_if(|&&(at, _)| at <= now) {
                if let Scripted::Datagram(message) = scripted {
                    core.receive(message, now);
                }
            }
            for slot in before / 20..now / 20 {
                given.push(((slot + 1) * 20, core.mix(1., &Hearing::UNITY, now)));
            }
            before = now;
        }
        given
    }
    fn first_sound(given: &[(u32, Stereo)]) -> u32 {
        given.iter().find(|&&(_, frame)| frame != [[0; 2]; FRAME]).unwrap().0
    }

    #[test]
    fn an_utterance_is_heard_from_no_later_a_buffer_than_before() {
        let mut encoder = Encoder::new().unwrap();
        let frames: Vec<_> = (0..20).map(|n| encoder.encode(&voiced(n, 8000., 8)).unwrap()).collect();
        let audio = |seq: u16| {
            let frames = frames[usize::from(seq) * 2..usize::from(seq) * 2 + 2].to_vec();
            Scripted::Datagram(Message::RelayAudio { slot: 3, utt: 1, channel: Channel::Near, seq, frames })
        };
        // Its second AUDIO (the one that lets it play) at each ms of a
        // buffer's 20. Neither loop's 5 ms is in step with the buffers: the
        // one of before runs from wherever it is (`phase`), ours from the
        // START (`offset`). Over the five of each, the first sound is in the
        // same buffers or earlier ones: ours also takes the buffers back at
        // the datagram's own pass. (Taken at each buffer's return instead,
        // one that came a few ms after it was passed by: 4 ms later on
        // average under Wine.)
        for late in 0..20 {
            let mut ours = 0;
            let mut before = 0;
            for shift in 0..5 {
                let start = Message::RelayStart { slot: 3, utt: 1, channel: Channel::Near, ms: 0 };
                let mut script = vec![(1_000 + shift, Scripted::Datagram(start)), (1_000 + shift, audio(0))];
                script.extend((1..10).map(|seq| (1_020 + late + 40 * (u32::from(seq) - 1), audio(seq))));
                let first = first_sound(&paced(script.clone(), 2_000).given);
                // At most the buffer after the one it came in.
                assert!(first <= 1_040, "{late}: {first}");
                ours += first;
                before += first_sound(&polled(&script, 2_000, shift));
            }
            assert!(ours <= before, "second AUDIO {late} ms after a buffer: {ours} against {before}");
        }
    }
}
