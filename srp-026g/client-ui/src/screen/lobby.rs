//! The largest movie stays live during matches. Keep its VM, embedded
//! art and render caches in their own address space. The helper is an
//! ordinary child with private stdin/stdout pipes, no listening service,
//! named objects, file exchange or shared mutable memory. Login, native
//! handlers and the D3D device never leave the game process.
#![forbid(unsafe_code)]

mod clipboard;
mod commands;
mod packet;
mod pixels;
pub(super) mod process;

use super::{Answer, Command, Image, Player, Publisher, Pulse, Queued, Reply};
use crate::{Error, Movie, Result, Value, game::Host};
use packet::{BAD, Packet, read_bytes, send_bytes};
use std::{
    collections::VecDeque,
    io::{self, BufReader, BufWriter, IsTerminal, Read, Write},
    process::{self as os, Stdio},
    sync::{
        Arc, Mutex,
        atomic::AtomicUsize,
        mpsc::{self, Receiver},
    },
};

const VERSION: &[u8; 8] = b"SKLOBBY3";
const ARGUMENT: &str = "--lobby-pipes-v3";
const BATCH: usize = 4096;
const CALL: u8 = 0;
const ANSWER: u8 = 1;
const UPDATED: u8 = 2;
const UNCHANGED: u8 = 3;
const COPY: u8 = 4;
const PASTE: u8 = 5;

pub(crate) fn path() -> io::Result<std::path::PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("skhid_lobby.exe"))
}

pub(super) fn serve(
    bytes: Box<[u8]>,
    receiver: Receiver<Queued>,
    output: Publisher,
    relay: process::Relay,
) -> Result<()> {
    let mut command = os::Command::new(path()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut worker = process::Worker(
        command
            .arg(ARGUMENT)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?,
    );
    let mut to = worker.0.stdin.take().ok_or(Error::Startup)?;
    let mut from = BufReader::new(worker.0.stdout.take().ok_or(Error::Startup)?);
    relay.monitor(worker)?;
    let mut version = [0; 8];
    from.read_exact(&mut version)?;
    if &version != VERSION {
        return Err(Error::Startup);
    }
    send_bytes(&mut to, &bytes)?;
    drop(bytes);

    let mut game = None;
    let mut size = None;
    let mut frames = pixels::Frames::default();
    #[cfg(windows)]
    let mut requests = crate::trace::timing::Requests::default();
    relay.idle();
    while let Ok(first) = receiver.recv() {
        relay.batch(frames.current().is_none());
        let messages = std::iter::once(first)
            .chain(receiver.try_iter())
            .take(BATCH)
            .collect::<Vec<_>>();
        let mut batch = Packet::default();
        batch.count(messages.len())?;
        let paint = messages
            .iter()
            .any(|q| matches!(q.command, Command::Present));
        let mut prepare = None;
        let mut queries = VecDeque::new();
        let mut permissions = clipboard::Permissions::default();
        // Keep the queue charge until serialization, including the
        // time each item spent waiting for the previous frame.
        for (index, queued) in messages.into_iter().enumerate() {
            #[cfg(windows)]
            requests.receive(&queued.sample, Movie::LobbyMenu);
            batch.push(&queued.command)?;
            match queued.command {
                Command::Resize(next) => size = Some(next),
                Command::Query(_, reply) => queries.push_back(reply),
                Command::Input(input) if game.is_some() => permissions.grant(index, &input),
                Command::ActivateGame(host) => {
                    if game.replace(host).is_some() {
                        return Err(BAD);
                    }
                }
                Command::Prepare(reply) => {
                    if prepare.replace(reply).is_some() {
                        return Err(BAD);
                    }
                }
                _ => (),
            }
        }
        batch.send(&mut to)?;
        drop(batch);
        loop {
            let mut tag = [0];
            from.read_exact(&mut tag)?;
            match tag[0] {
                CALL => answer_call(game.as_deref().ok_or(BAD)?, &mut from, &mut to)?,
                COPY | PASTE => {
                    permissions.service(tag[0], &mut from, &mut to, &crate::desktop::SystemText)?
                }
                ANSWER => {
                    let mut answer = [0];
                    from.read_exact(&mut answer)?;
                    let answer = match answer[0] {
                        0 => None,
                        1 => Some(Answer::Finished),
                        2 => Some(Answer::Boolean(false)),
                        3 => Some(Answer::Boolean(true)),
                        4 => Some(Answer::Tab(crate::game::TabId(packet::read_word(
                            &mut from,
                        )?))),
                        _ => return Err(BAD),
                    };
                    let _ = queries.pop_front().ok_or(BAD)?.send(Pulse::Answer(answer));
                }
                UPDATED => {
                    let next = frames.read(&mut from, size.ok_or(BAD)?)?;
                    #[cfg(windows)]
                    let next = next.with_inputs(requests.through());
                    *output.0.lock().map_err(|_| Error::Unavailable)? = Image::Ready(next);
                    break;
                }
                UNCHANGED => {
                    if paint {
                        frames.unchanged();
                        // The helper finished painting these inputs even
                        // if it reused the same pixels. Earlier snapshots
                        // in flight retain their original input count.
                        #[cfg(windows)]
                        if let Image::Ready(frame) =
                            &mut *output.0.lock().map_err(|_| Error::Unavailable)?
                        {
                            frame.inputs = requests.through();
                        }
                    }
                    break;
                }
                _ => return Err(BAD),
            }
        }
        if !queries.is_empty() {
            return Err(BAD);
        }
        #[cfg(windows)]
        requests.finish(Movie::LobbyMenu);
        if let Some(reply) = prepare {
            if frames.current().map(crate::Frame::dimensions) != Some(size.ok_or(BAD)?.dimensions())
            {
                return Err(Error::Startup);
            }
            let _ = reply.try_send(());
        }
        relay.idle();
    }
    let mut stop = Packet::default();
    stop.word(0);
    stop.send(&mut to)?;
    drop(to);
    // EOF on a graceful close. The supervisor bounds both the final
    // write and this wait even if the child has stopped responding.
    if from.read(&mut [0])? != 0 {
        return Err(Error::Unavailable);
    }
    Ok(())
}

fn answer_call(host: &dyn Host, from: &mut impl Read, to: &mut impl Write) -> Result<()> {
    let request = Packet::receive(from)?;
    let mut call = request.reader();
    let name = call.string()?;
    let arguments = call.values()?;
    call.finish()?;
    // The existing LobbyMenu protocol in the DLL is the only route
    // from an AVM call to a typed native request.
    let result = host.call(&name, &arguments).ok_or(Error::Unavailable)?;
    let replies = host.take_replies();
    let mut response = Packet::default();
    response.values(&[result])?;
    response.count(replies.len())?;
    for reply in replies {
        response.byte(match reply.operation {
            "invoke" => 0,
            "set" => 1,
            _ => return Err(BAD),
        });
        response.string(&reply.path)?;
        response.payload(&reply.args)?;
    }
    response.send(to)
}

// This end exists only in the child. No stdin or stdout guard spans
// an AVM call. A call may synchronously apply replies on the same VM.
#[derive(Default)]
struct Relay {
    replies: Mutex<Vec<Reply>>,
    used: Arc<AtomicUsize>,
}

impl Relay {
    fn transmit(&self, name: &str, values: &[Value]) -> Result<Value> {
        let mut request = Packet::default();
        request.string(name)?;
        request.values(values)?;
        io::stdout().write_all(&[CALL])?;
        request.send(&mut io::stdout().lock())?;
        let packet = Packet::receive(&mut io::stdin().lock())?;
        let mut data = packet.reader();
        let [result] = data.values()?.try_into().map_err(|_| BAD)?;
        let mut replies = Vec::new();
        for _ in 0..data.count(BATCH)? {
            let command = if data.flag()? {
                Command::Set(data.string()?, data.payload()?)
            } else {
                Command::Invoke(data.string()?, data.payload()?)
            };
            replies.push(Queued::new(command, &self.used)?.reply()?);
        }
        data.finish()?;
        *self.replies.lock().map_err(|_| Error::Unavailable)? = replies;
        Ok(result)
    }
}

impl Host for Relay {
    fn call(&self, name: &str, args: &[Value]) -> Option<Value> {
        self.transmit(name, args).ok()
    }

    fn take_replies(&self) -> Vec<Reply> {
        std::mem::take(&mut *self.replies.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

fn play() -> Result<()> {
    #[cfg(windows)]
    let _diagnostics = crate::trace::observe(Movie::LobbyMenu);
    io::stdout().write_all(VERSION)?;
    io::stdout().flush()?;
    let bytes = read_bytes(&mut io::stdin().lock(), crate::movie::MAX_BYTES)?;
    let mut player = Player::Waiting {
        kind: Movie::LobbyMenu,
        bytes: bytes.into_boxed_slice(),
        pending: Vec::new(),
    };
    let output = Publisher(Arc::new(Mutex::new(Image::Loading)));
    let (tx, rx) = mpsc::channel();
    let used = Arc::default();
    let mut previous = None;
    #[cfg(windows)]
    let mut meter = crate::trace::Meter::new(Movie::LobbyMenu);
    loop {
        let packet = match Packet::receive(&mut io::stdin().lock()) {
            Ok(p) => p,
            Err(Error::Write(err))
                if matches!(
                    err.kind(),
                    io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
                ) =>
            {
                return Ok(());
            }
            Err(err) => return Err(err),
        };
        let mut input = packet.reader();
        let n = input.count(BATCH)?;
        if n == 0 {
            return input.finish();
        }
        let mut present = false;
        for index in 0..n {
            let command = input.command(&tx)?;
            present |= matches!(command, Command::Present);
            player.apply(
                Queued::new(command, &used)?,
                &output,
                Some(&clipboard::Remote(index)),
            )?;
            while let Ok(pulse) = rx.try_recv() {
                let code = match pulse {
                    Pulse::Answer(None) => 0,
                    Pulse::Answer(Some(Answer::Finished)) => 1,
                    Pulse::Answer(Some(Answer::Boolean(false))) => 2,
                    Pulse::Answer(Some(Answer::Boolean(true))) => 3,
                    Pulse::Answer(Some(Answer::Tab(id))) => {
                        let mut out = io::stdout().lock();
                        out.write_all(&[ANSWER, 4])?;
                        out.write_all(&id.get().to_le_bytes())?;
                        out.flush()?;
                        continue;
                    }
                    Pulse::Request => return Err(BAD),
                };
                io::stdout().write_all(&[ANSWER, code])?;
                io::stdout().flush()?;
            }
        }
        input.finish()?;
        player.paint(
            present,
            &output,
            #[cfg(windows)]
            Default::default(),
            #[cfg(windows)]
            &mut meter,
        )?;
        let mut to = BufWriter::with_capacity(64 * 1024, io::stdout().lock());
        let published = output.0.lock().map_err(|_| Error::Unavailable)?;
        if let Image::Ready(frame) = &*published
            && previous
                .as_ref()
                .is_none_or(|old| !frame.shares_pixels(old))
        {
            to.write_all(&[UPDATED])?;
            pixels::write(&mut to, frame, previous.as_ref())?;
            previous = Some(frame.clone());
        } else {
            to.write_all(&[UNCHANGED])?;
        }
        to.flush()?;
    }
}

#[doc(hidden)]
pub fn run_worker() -> os::ExitCode {
    if !std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsStr::new(ARGUMENT)])
        || io::stdin().is_terminal()
        || io::stdout().is_terminal()
    {
        return os::ExitCode::FAILURE;
    }
    let result = std::thread::Builder::new()
        .name("ui-lobby".into())
        .stack_size(4 * 1024 * 1024)
        .spawn(|| match play() {
            Ok(()) => os::ExitCode::SUCCESS,
            Err(error) => {
                #[cfg(windows)]
                crate::trace::failed(Movie::LobbyMenu, &error);
                #[cfg(not(windows))]
                let _ = error;
                os::ExitCode::FAILURE
            }
        });
    match result {
        Ok(thread) => thread.join().unwrap_or(os::ExitCode::FAILURE),
        Err(_) => os::ExitCode::FAILURE,
    }
}
