//! What players' games tell about themselves (client patches 125 and 126,
//! `srp_validate::report`, `docs/notes/memory-report.md`,
//! `docs/notes/module-report.md`): the one owner of a carrier once the game
//! has taken it. Each kind has its own log target and so its own file
//! (`servers/srp/src/logger.rs`): `memory` for the memory reports, read by
//! `release/moderate memory`, `modules` for the module reports, read by
//! `release/moderate modules`, `system` for the system info (which hardware
//! and Windows builds players run, for performance work), `timeline` for the
//! matches' input timelines (client patch 316, one line a connection), `perf` and
//! `hits` the matches' performance summaries and hit registration (client
//! patch 286, one line each a connection, its newest). Only logged:
//! nothing a player sees, nothing in the db.

use srp_validate::memory::{self, Entry, Usage};
use srp_validate::modules;
use srp_validate::report::{Body, Carrier};
use srp_validate::timeline::{Last, Piece};

/// The log target of the memory reports (`logs/memory.log`).
pub const MEMORY: &str = "memory";
/// The log target of the module reports (`logs/modules.log`).
pub const MODULES: &str = "modules";
/// The log target of the system info (`logs/system.log`).
pub const SYSTEM: &str = "system";
/// The log target of the matches' performance summaries (`logs/perf.log`;
/// client patch 286, the launcher's "Measure performance"; one line a
/// connection, its newest summary: `Kept`).
pub const PERF: &str = "perf";

/// Logs one part of a report, of the player `name` (account `account`)
/// in match `match_id`.
pub fn log(carrier: &Carrier, name: &str, account: u32, match_id: u32) {
    match carrier.body {
        Body::Input(summary) => log::info!(target: "input", "{name} (account {account}), match {match_id:#x}, {}, injected key-downs {} button-downs {} mouse moves {}",
            summary.moment.wire(), summary.counts.key_down, summary.counts.button_down, summary.counts.mouse_move),
        Body::Memory(part) => log::info!(target: MEMORY, "{}", memory_line(carrier, &part, name, account, match_id)),
        Body::Modules(part) => log::info!(target: MODULES, "{}", modules_line(carrier, &part, name, account, match_id)),
        Body::System(info) => log::info!(target: SYSTEM, "{}", system_line(&info, name, account, match_id)),
        // Kept a connection at a time, newest only: `Kept`.
        Body::Perf(_) | Body::Hits(_) => {}
        // Compared, not logged as they come: `resource_checks`.
        Body::Checks(_) => {}
        // Gathered a connection at a time: `Timeline`.
        Body::Timeline(_) => {}
    }
}

/// The log target of the matches' input timelines (`logs/timeline.log`;
/// client patch 316).
pub const TIMELINE: &str = "timeline";

/// Who a connection's timeline is of, for its line.
struct Who {
    name: String,
    account: u32,
    match_id: u32,
}

/// The pieces of a connection's timeline heard so far, each as its line's
/// text, by number.
struct Pieces {
    who: Who,
    texts: std::collections::BTreeMap<u8, String>,
    /// The last piece's number and how the timeline ended, once heard.
    last: Option<(u8, Last)>,
}

impl Pieces {
    /// Every piece up to the last one is in.
    fn complete(&self) -> bool {
        self.last.is_some_and(|(last, _)| (0..=last).all(|n| self.texts.contains_key(&n)))
    }

    fn line(&self) -> String {
        let how = self.last.map_or("unfinished", |(_, last)| last.word());
        let top = self.last.map_or_else(|| self.texts.keys().next_back().copied().unwrap_or(0), |(last, _)| last);
        let missing: Vec<String> = (0..=top).filter(|n| !self.texts.contains_key(n)).map(|n| n.to_string()).collect();
        let missing = if missing.is_empty() { String::new() } else { format!(", missing {}", missing.join(",")) };
        let seconds: Vec<&str> = self.texts.values().map(String::as_str).filter(|text| !text.is_empty()).collect();
        let Who { name, account, match_id } = &self.who;
        format!("{name} (account {account}), match {match_id:#x}, {how}, pieces {}{missing}: {}", self.texts.len(), seconds.join(" | "))
    }
}

/// A connection's input timeline (client patch 316,
/// `srp_validate::timeline`): its pieces gathered as they come, written as
/// one line of `logs/timeline.log` once the last piece and every piece
/// before it are in, or, when the connection's peer goes first (its match
/// over, its place taken again), with what came (`unfinished` without the
/// last piece, `missing` the numbers not heard). One line a connection, so
/// it can be laid beside the match's replay by the match's id.
#[derive(Default)]
pub struct Timeline(Gathered);

#[derive(Default)]
enum Gathered {
    #[default]
    Unheard,
    Gathering(Pieces),
    Written,
}

impl Timeline {
    /// One piece, heard once (`Carrier::key`), of the player `name`
    /// (account `account`) in match `match_id`.
    pub fn add(&mut self, piece: &Piece, name: &str, account: u32, match_id: u32) {
        let mut pieces = match std::mem::take(&mut self.0) {
            Gathered::Unheard => Pieces {
                who: Who { name: name.to_string(), account, match_id },
                texts: std::collections::BTreeMap::new(),
                last: None,
            },
            Gathered::Gathering(pieces) => pieces,
            Gathered::Written => {
                self.0 = Gathered::Written;
                return;
            }
        };
        pieces.texts.insert(piece.index(), piece_text(piece));
        if let Some(last) = piece.last() {
            pieces.last = Some((piece.index(), last));
        }
        self.0 = if pieces.complete() {
            log::info!(target: TIMELINE, "{}", pieces.line());
            Gathered::Written
        } else {
            Gathered::Gathering(pieces)
        };
    }
}

impl Drop for Timeline {
    fn drop(&mut self) {
        if let Gathered::Gathering(pieces) = &self.0 {
            log::info!(target: TIMELINE, "{}", pieces.line());
        }
    }
}

/// A piece's seconds as its line shows them, ` | ` between two:
/// `<second> m <x>,<y> t <yaw>,<pitch> <event> ...`, `m` and `t` only when
/// not 0, an event `k<code>` (a key's DirectInput code, hex) or `b<n>` (a
/// mouse button), `+` pressed or `-` let go, then its milliseconds into the
/// second.
fn piece_text(piece: &Piece) -> String {
    use srp_validate::timeline::{Edge, Input};
    let seconds: Vec<String> = piece
        .seconds()
        .map(|(second, events)| {
            let mut text = second.at.get().to_string();
            if second.mouse_x != 0 || second.mouse_y != 0 {
                text += &format!(" m {},{}", second.mouse_x, second.mouse_y);
            }
            if second.yaw.get() != 0.0 || second.pitch.get() != 0.0 {
                text += &format!(" t {},{}", second.yaw.get(), second.pitch.get());
            }
            for event in events {
                let input = match event.input {
                    Input::Key(key) => format!("k{key:02x}"),
                    Input::Button(button) => format!("b{}", button.number()),
                };
                let edge = match event.edge {
                    Edge::Press => '+',
                    Edge::Release => '-',
                };
                text += &format!(" {input}{edge}{}", event.at.ms());
            }
            text
        })
        .collect();
    seconds.join(" | ")
}

/// A memory part's line: `<name> (account <id>), match <id>, <moment>,
/// part <n>/<parts>: process free <bytes> largest <bytes> video <bytes> |
/// arena "<name>" size <bytes> used <bytes> largest <bytes> | arena "..."
/// size <bytes> counted <bytes> | arena "..." size <bytes> unknown`,
/// bytes in decimal.
fn memory_line(carrier: &Carrier, part: &memory::Part, name: &str, account: u32, match_id: u32) -> String {
    let entries: Vec<String> = part
        .entries()
        .iter()
        .map(|entry| match entry {
            Entry::Process(process) => format!(
                "process free {} largest {} video {}",
                process.free, process.largest_free, process.video_budget
            ),
            Entry::Arena(arena) => {
                let usage = match arena.usage {
                    Usage::Unknown => "unknown".to_string(),
                    Usage::Counted { used } => format!("counted {used}"),
                    Usage::Heap { used, largest_free } => format!("used {used} largest {largest_free}"),
                };
                format!("arena {:?} size {} {usage}", arena.name.as_str(), arena.size)
            }
        })
        .collect();
    format!(
        "{name} (account {account}), match {match_id:#x}, {}, part {}/{}: {}",
        part.moment.word(),
        u16::from(carrier.part) + 1,
        carrier.parts,
        entries.join(" | ")
    )
}

/// A module part's line: `<name> (account <id>), match <id>, <moment>,
/// part <n>/<parts> of <seen> entries: <entry> | <entry> ...`, an entry one of
/// - `<place> "<name>" <image size> pe <stamp>/<checksum>` (a module),
/// - `code <memory> <protect> <exec size>/<size> start <fingerprint> pe ...`,
/// - `load <place> "<name>" <image size> pe ... at <seconds> listed|unlisted`,
/// - `over "<exe name>"|? class "<class>"|? <extended styles> <width>x<height> from <place>|windows|?`
///   (another process's always-on-top window over the game's, and where its exe is),
/// - `over unknown: <why>`,
/// - `exe <place> "<name>" sha256 <hex> size <bytes>` (the file of such a window's exe, read
///   through), or `... too big` / `... unread` where it was not,
///
/// sizes and addresses hex, seconds decimal, `-` for what is not there; a
/// place is `game`, `temp` or `other`, then ` in "<folders>"` where it has
/// any (below the game's or the temporary folder; an other one's from its
/// drive, a user's name `*`).
fn modules_line(carrier: &Carrier, part: &modules::Part, name: &str, account: u32, match_id: u32) -> String {
    use srp_validate::modules::{Entry, File, Home, Name, PeMarks, Place};
    let place = |place: Place| match place.dir.as_str() {
        "" => place.folder.word().to_string(),
        dir => format!("{} in {dir:?}", place.folder.word()),
    };
    let pe = |pe: Option<PeMarks>| pe.map_or_else(|| "-".to_string(), |pe| format!("{:08x}/{:x}", pe.stamp, pe.checksum));
    let entries: Vec<String> = part
        .entries()
        .iter()
        .map(|entry| match entry {
            Entry::Module(module) => {
                format!("{} {:?} {:x} pe {}", place(module.place), module.name, module.image_size, pe(module.pe))
            }
            Entry::Code(code) => format!(
                "code {} {} {:x}/{:x} start {} pe {}",
                code.memory.word(),
                code.protect.word(),
                code.exec_size,
                code.size,
                code.start.map_or_else(|| "-".to_string(), |start| format!("{start:08x}")),
                pe(code.pe)
            ),
            Entry::Load(load) => format!(
                "load {} {:?} {:x} pe {} at {} {}",
                place(load.place),
                load.name,
                load.image_size,
                pe(load.pe),
                load.at,
                if load.listed { "listed" } else { "unlisted" }
            ),
            Entry::Over(over) => {
                let quoted = |name: Option<Name>| name.map_or_else(|| "?".to_string(), |name| format!("{name:?}"));
                let home = match over.home {
                    Home::Unknown => "?".to_string(),
                    Home::Windows => "windows".to_string(),
                    Home::At(at) => place(at),
                };
                format!(
                    "over {} class {} {:x} {}x{} from {home}",
                    quoted(over.name),
                    quoted(over.class),
                    over.style,
                    over.width,
                    over.height
                )
            }
            Entry::Unseen(why) => format!("over unknown: {}", why.word()),
            Entry::Exe(exe) => {
                let file = match exe.file {
                    File::Hashed(identity) => format!("sha256 {identity} size {}", identity.size()),
                    File::TooBig => "too big".to_string(),
                    File::Unread => "unread".to_string(),
                };
                format!("exe {} {:?} {file}", place(exe.place), exe.name)
            }
        })
        .collect();
    format!(
        "{name} (account {account}), match {match_id:#x}, {}, part {}/{} of {} entries: {}",
        part.moment,
        u16::from(carrier.part) + 1,
        carrier.parts,
        part.seen,
        entries.join(" | ")
    )
}

/// A connection's newest performance summary and hit registration (client
/// patch 286, sent once a minute and at the match's close, each cumulative):
/// kept as they come, each written as one line (`logs/perf.log`,
/// `logs/hits.log`) when the connection's peer goes (its match over, its
/// place taken again). The newest is the latest moment: the close, else the
/// highest minute (copies are resent until acked and may come out of order).
#[derive(Default)]
pub struct Kept {
    perf: Option<(Who, PerfSummary)>,
    hits: Option<(Who, HitSummary)>,
}

use srp_validate::hit_report::Summary as HitSummary;
use srp_validate::perf_report::{Summary as PerfSummary, When};

/// The order of moments: a minute by its number, the close after all.
fn rank(moment: When) -> u16 {
    match moment {
        When::Minute(minute) => u16::from(minute.get()),
        When::Ended => u16::MAX,
    }
}

impl Kept {
    /// Keeps a performance summary or a hit registration of the player
    /// `name` (account `account`) in match `match_id` when it is newer than the
    /// one kept; `false` for any other body.
    pub fn keep(&mut self, body: &Body, name: &str, account: u32, match_id: u32) -> bool {
        let who = || Who { name: name.to_string(), account, match_id };
        match *body {
            Body::Perf(summary) => {
                if self.perf.as_ref().is_none_or(|(_, kept)| rank(summary.moment()) > rank(kept.moment())) {
                    self.perf = Some((who(), summary));
                }
                true
            }
            Body::Hits(summary) => {
                if self.hits.as_ref().is_none_or(|(_, kept)| rank(summary.moment()) > rank(kept.moment())) {
                    self.hits = Some((who(), summary));
                }
                true
            }
            _ => false,
        }
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        if let Some((who, summary)) = &self.perf {
            log::info!(target: PERF, "{}", perf_line(summary, &who.name, who.account, who.match_id));
        }
        if let Some((who, summary)) = &self.hits {
            log::info!(target: HITS, "{}", hits_line(summary, &who.name, who.account, who.match_id));
        }
    }
}

/// The log target of the matches' hit registration (`logs/hits.log`; client
/// patch 286, the launcher's "Measure performance").
pub const HITS: &str = "hits";

/// Tenths as a number with one decimal.
fn tenths(n: u16) -> String {
    format!("{}.{}", n / 10, n % 10)
}

/// A connection's newest performance summary: `<name> (account <id>), match
/// <id>, <ended|minute n>, revision <n>, <dx11|vulkan> <W>x<H>|resolution
/// unknown, preset <n>|unknown, aa <word> ao <word> shadows <word> textures
/// <word> geometry <word> decorations <word>, join <s> s worst <ms> ms,
/// played <s> s` and, when it has played seconds, `, fps median <n> low <n>,
/// worst <ms> ms, limit cap <s> memory <s> gpu <s> game <s> render <s> none
/// <s>, drops <n>, frames <n> over33 <n> over50 <n> over100 <n>, players
/// 1-4 <s> s <fps> fps, 5-8 ..., 17-20 ..., game frame ms median <x> p90
/// <x>|unknown, render waits for game mean <n>% p90 <n>%, rollbacks/s mean
/// <x> worst minute <x>, re-run ticks/s mean <x> worst minute <x>, capped
/// render <b>/<b>/<b>/<b>/<b> gpu <b>/<b>/<b>/<b>/<b>` (the capped seconds by
/// share, 0-19 % to 80-100 %). `release/perf-table` reads it.
fn perf_line(summary: &PerfSummary, name: &str, account: u32, match_id: u32) -> String {
    let setup = summary.setup();
    let resolution =
        setup.resolution.map_or_else(|| "resolution unknown".to_string(), |r| format!("{}x{}", r.width(), r.height()));
    let preset = setup.preset.map_or_else(|| "unknown".to_string(), |p| p.get().to_string());
    let s = setup.settings;
    let word = |w: Option<&'static str>| w.unwrap_or("unknown");
    let settings = format!(
        "aa {} ao {} shadows {} textures {} geometry {} decorations {}",
        word(s.antialiasing.map(|v| v.word())),
        word(s.ambient_occlusion.map(|v| v.word())),
        word(s.shadows.map(|v| v.word())),
        word(s.textures.map(|v| v.word())),
        word(s.geometry.map(|v| v.word())),
        word(s.decorations.map(|v| v.word())),
    );
    let join = summary.join();
    let mut line = format!(
        "{name} (account {account}), match {match_id:#x}, {}, revision {}, {} {resolution}, preset {preset}, {settings}, \
         join {} s worst {} ms, played {} s",
        summary.moment().wire(),
        setup.revision,
        setup.renderer.word(),
        join.seconds,
        join.worst_ms,
        summary.played().map_or(0, |p| p.seconds()),
    );
    let Some(p) = summary.played() else { return line };
    let l = p.limits();
    let f = p.frames();
    let players: Vec<String> = p
        .buckets()
        .iter()
        .enumerate()
        .map(|(index, b)| {
            let (first, last) = srp_validate::perf_report::Bucket::players(index);
            format!("{first}-{last} {} s {} fps", b.seconds, b.fps_median)
        })
        .collect();
    let g = p.game();
    let frame = g.frame_tenths.map_or_else(|| "unknown".to_string(), |c| format!("median {} p90 {}", tenths(c.median), tenths(c.p90)));
    let bins = |b: [u16; 5]| b.map(|n| n.to_string()).join("/");
    let (r, x, c) = (p.rollbacks(), p.reruns(), p.capped());
    line.push_str(&format!(
        ", fps median {} low {}, worst {} ms, limit cap {} memory {} gpu {} game {} render {} none {}, drops {}, \
         frames {} over33 {} over50 {} over100 {}, players {}, game frame ms {frame}, render waits for game mean {}% \
         p90 {}%, rollbacks/s mean {} worst minute {}, re-run ticks/s mean {} worst minute {}, capped render {} gpu {}",
        p.fps_median(),
        p.fps_low(),
        p.worst_ms(),
        l.frame_cap,
        l.video_memory,
        l.gpu,
        l.game_thread,
        l.render_thread,
        l.none,
        p.drops(),
        f.frames,
        f.over_33,
        f.over_50,
        f.over_100,
        players.join(", "),
        g.wait_mean,
        g.wait_p90,
        tenths(r.mean_tenths),
        tenths(r.worst_minute_tenths),
        tenths(x.mean_tenths),
        tenths(x.worst_minute_tenths),
        bins(c.render),
        bins(c.gpu),
    ));
    line
}

/// The confirmed view's counters of a hit registration (`srp_validate::
/// hit_report::confirmed`): `confirmed-view, seconds by age <n>/.. (eleven:
/// 0 to 150 ms)`, then `shown <class> <n>/<n>/<n>/<n>/<n> sum <mm>` for jump,
/// reversal, stop, crouch and rest (ticks by mm over the level to 50, 100,
/// 200, 400 and over), `greatest <mm>`, `under <n>/<n>/<n>` (ticks over 10 to
/// 20, to 40, over 40 cm under the final place), `moved <ticks> ticks <cm>
/// cm`, `steps late <n>/<n>/<n> age ... knot ... other ...` (over 3 to 5,
/// over 5 to 10, over 10 cm), and for `shooting` and `hit`: `levels <n>/..
/// (ten: 15 to 150 ms) declared <ms> mm <n>/../<n> sum <mm> cover <n> lower
/// <n> sum <mm> cover <n>`.
fn trial_words(counters: &srp_validate::hit_report::confirmed::Counters) -> String {
    use srp_validate::hit_report::confirmed::{Class, Frame, Side};
    fn slashed<T: ToString>(numbers: &[T]) -> String {
        numbers.iter().map(T::to_string).collect::<Vec<_>>().join("/")
    }
    let mut parts = vec![format!("confirmed-view, seconds by age {}", slashed(&counters.seconds()))];
    for class in Class::ALL {
        let spread = counters.shown_of(class);
        parts.push(format!("shown {} {} sum {}", class.word(), slashed(&spread.bins()), spread.sum_mm()));
    }
    let (moved, steps) = (counters.moved(), counters.steps());
    parts.push(format!("greatest {}", counters.greatest_mm()));
    parts.push(format!("under {}", slashed(&counters.under())));
    parts.push(format!("moved {} ticks {} cm", moved.ticks, moved.sum_cm));
    let by_frame: Vec<String> = Frame::ALL.iter().map(|&frame| format!("{} {}", frame.word(), slashed(&steps.of(frame)))).collect();
    parts.push(format!("steps {}", by_frame.join(" ")));
    for side in Side::ALL {
        let r = counters.rewound_of(side);
        let lower = r.lower();
        parts.push(format!(
            "{} levels {} declared {} mm {} sum {} cover {} lower {} sum {} cover {}",
            side.word(),
            slashed(&r.by_level()),
            r.declared_ms(),
            slashed(&r.bins()),
            r.sum_mm(),
            r.behind_cover(),
            lower.hits,
            lower.sum_mm,
            lower.behind_cover
        ));
    }
    parts.join(", ")
}

/// A connection's newest hit registration: `<name> (account <id>), match
/// <id>, <ended|minute n>, shots <n>, markers <n>, confirmed <n>, markers
/// without a confirmed hit <n>, confirmed without a marker <n>, markers
/// unsettled <n>, kills <n>, deaths <n>, both died <n>, trial none` or, of a
/// match that plays the confirmed view,
/// `trial ` and its counters ([`trial_words`]). `release/perf-table --hits`
/// reads it.
fn hits_line(summary: &HitSummary, name: &str, account: u32, match_id: u32) -> String {
    let c = summary.counts();
    let trial = match summary.trial() {
        srp_validate::hit_report::Trial::None => "none".to_string(),
        srp_validate::hit_report::Trial::ConfirmedView(counters) => trial_words(&counters),
    };
    format!(
        "{name} (account {account}), match {match_id:#x}, {}, shots {}, markers {}, confirmed {}, markers without a \
         confirmed hit {}, confirmed without a marker {}, markers unsettled {}, kills {}, deaths {}, both died {}, \
         trial {trial}",
        summary.moment().wire(),
        c.shots,
        c.markers,
        c.confirmed,
        c.markers_unconfirmed,
        c.confirmed_unmarked,
        c.markers_unsettled,
        c.kills,
        c.deaths,
        c.both_died,
    )
}

/// The system info line (client patch 227, `srp_validate::system_report`):
/// `<name> (account <id>), match <id>: install <hash> system-uuid <hash>
/// system-serial <hash> board-serial <hash> volume <hash> own <hash>
/// game-install <hash> adapters <hash>,<hash> | cpu "<text>" cpus <n> ram <n> MiB display
/// "<text>" monitors <n>: <w>x<h>,<w>x<h> | os <major>.<minor>.<build> wine
/// yes|no ui-language <hex> locale "<text>" layouts <hex>,<hex> time-zone
/// "<text>" bias <minutes>`, a hash 16 hex digits (hashed hardware
/// identifiers, a per-PC id, and the game install's own; the raw values are not sent), any value
/// `absent` or `unread` where it was not read.
fn system_line(info: &srp_validate::system_report::SystemInfo, name: &str, account: u32, match_id: u32) -> String {
    use srp_validate::system_report::{Hash, Reading};
    fn reading<T>(reading: Reading<T>, show: impl FnOnce(T) -> String) -> String {
        match reading {
            Reading::Read(value) => show(value),
            Reading::Absent => "absent".to_string(),
            Reading::Unread => "unread".to_string(),
        }
    }
    let hash = |value: Reading<Hash>| reading(value, |hash| hash.to_string());
    let joined = |items: Vec<String>| items.join(",");
    let m = info;
    format!(
        "{name} (account {account}), match {match_id:#x}: install {} system-uuid {} system-serial {} board-serial {} \
         volume {} own {} game-install {} adapters {} | cpu {} cpus {} ram {} display {} monitors {} | os {} wine {} \
         ui-language {} \
         locale {} layouts {} time-zone {} bias {}",
        hash(m.install),
        hash(m.system_uuid),
        hash(m.system_serial),
        hash(m.board_serial),
        hash(m.volume),
        hash(m.own),
        hash(m.game_install),
        reading(m.adapters, |list| joined(list.as_slice().iter().map(Hash::to_string).collect())),
        reading(m.cpu, |text| format!("{text:?}")),
        reading(m.cpus, |n| n.to_string()),
        reading(m.ram_mib, |mib| format!("{mib} MiB")),
        reading(m.display, |text| format!("{text:?}")),
        reading(m.monitors, |monitors| {
            let sizes = monitors.sizes().iter().map(|size| format!("{}x{}", size.width, size.height)).collect();
            format!("{}: {}", monitors.count(), joined(sizes))
        }),
        reading(m.version, |v| format!("{}.{}.{}", v.major, v.minor, v.build)),
        reading(m.wine, |wine| if wine { "yes" } else { "no" }.to_string()),
        reading(m.ui_language, |language| format!("{language:04x}")),
        reading(m.locale, |text| format!("{text:?}")),
        reading(m.layouts, |list| joined(list.as_slice().iter().map(|hkl| format!("{hkl:08x}")).collect())),
        reading(m.time_zone, |text| format!("{text:?}")),
        reading(m.bias, |bias| bias.to_string()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use srp_validate::memory::{Arena, Moment, Name, Process, Report};

    #[test]
    fn a_memory_part_is_one_line() {
        let mut report = Report::new(Moment::Loaded, Process { free: 300, largest_free: 200, video_budget: 1 << 32 });
        report.add(Arena { name: Name::of_c(b"render"), size: 1000, usage: Usage::Heap { used: 900, largest_free: 40 } });
        report.add(Arena { name: Name::of_c(b"global multithreaded"), size: 800, usage: Usage::Counted { used: 10 } });
        report.add(Arena { name: Name::of_c(b"process heap"), size: 0, usage: Usage::Unknown });
        let report = srp_validate::report::Report::Memory(report);
        let (bytes, len) = report.part(0x8000_0001, 0).unwrap();
        let carrier = Carrier::parse(&bytes[..len]).unwrap();
        let Body::Memory(part) = carrier.body else { panic!("{carrier:?}") };
        assert_eq!(
            memory_line(&carrier, &part, "Ivan", 7, 0x8000_0001),
            "Ivan (account 7), match 0x80000001, loaded, part 1/1: process free 300 largest 200 video 4294967296 \
             | arena \"render\" size 1000 used 900 largest 40 | arena \"global multithreaded\" size 800 counted 10 \
             | arena \"process heap\" size 0 unknown"
        );
    }

    #[test]
    fn a_module_part_is_one_line() {
        use srp_validate::executable::Identity;
        use srp_validate::modules::{
            Entry, Exe, File, Folder, Home, Load, Module, Moment, Name, Over, PeMarks, Place, Report, Unseen,
        };
        let wide = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        let downloads = Place::of(&wide("C:\\Users\\Ivan\\Downloads\\extra.dll"), &[], &[], &[]).unwrap();
        let shell = Some(PeMarks { stamp: 0x4b4b_4321, checksum: 0 });
        let name = |text: &str| Name::of_path(&text.encode_utf16().collect::<Vec<u16>>()).unwrap();
        let mut report = Report::new(Moment::Ended);
        for entry in [
            Entry::Over(Over { name: Some(name("overlay.exe")), class: Some(name("Overlay")), style: 0x8_00a8, width: 1280, height: 720, home: Home::At(downloads) }),
            Entry::Over(Over { name: Some(name("explorer.exe")), class: None, style: 0x88, width: 1280, height: 40, home: Home::Windows }),
            Entry::Unseen(Unseen::NoOrder),
            Entry::Exe(Exe { name: name("overlay.exe"), place: downloads, file: File::Hashed(Identity::new(4321, [0xab; 32]).unwrap()) }),
            Entry::Exe(Exe { name: name("big.exe"), place: Place::bare(Folder::Game), file: File::TooBig }),
            Entry::Module(Module { name: name("extra.dll"), place: downloads, image_size: 0x1_2000, pe: None }),
            Entry::Load(Load { name: name("added.dll"), place: Place::bare(Folder::Temp), image_size: 0x7000, pe: shell, at: 311, listed: false }),
        ] {
            report.add(entry);
        }
        let report = srp_validate::report::Report::Modules(report);
        let (bytes, len) = report.part(0x8000_0001, 0).unwrap();
        let carrier = Carrier::parse(&bytes[..len]).unwrap();
        let Body::Modules(part) = carrier.body else { panic!("{carrier:?}") };
        assert_eq!(
            modules_line(&carrier, &part, "Ivan", 7, 0x8000_0001),
            "Ivan (account 7), match 0x80000001, ended, part 1/1 of 7 entries: \
             over \"overlay.exe\" class \"Overlay\" 800a8 1280x720 from other in \"C:\\\\Users\\\\*\\\\Downloads\" \
             | over \"explorer.exe\" class ? 88 1280x40 from windows \
             | over unknown: game window not in the order \
             | exe other in \"C:\\\\Users\\\\*\\\\Downloads\" \"overlay.exe\" sha256 abababababababababababababababababababababababababababababababab size 4321 \
             | exe game \"big.exe\" too big \
             | other in \"C:\\\\Users\\\\*\\\\Downloads\" \"extra.dll\" 12000 pe - \
             | load temp \"added.dll\" 7000 pe 4b4b4321/0 at 311 unlisted"
        );
    }

    #[test]
    fn a_minute_part_names_its_minute() {
        use srp_validate::modules::{Entry, Minute, Moment, Report, Unseen};
        let line = |entries: &[Entry]| {
            let mut report = Report::new(Moment::Minute(Minute::FIRST.next().unwrap()));
            entries.iter().for_each(|&entry| report.add(entry));
            let (bytes, len) = srp_validate::report::Report::Modules(report).part(0x8000_0001, 0).unwrap();
            let carrier = Carrier::parse(&bytes[..len]).unwrap();
            let Body::Modules(part) = carrier.body else { panic!("{carrier:?}") };
            modules_line(&carrier, &part, "Ivan", 7, 0x8000_0001)
        };
        assert_eq!(
            line(&[Entry::Unseen(Unseen::NoOrder)]),
            "Ivan (account 7), match 0x80000001, minute 2, part 1/1 of 1 entries: over unknown: game window not in the order"
        );
        assert_eq!(line(&[]), "Ivan (account 7), match 0x80000001, minute 2, part 1/1 of 0 entries: ");
    }

    #[test]
    fn system_info_is_one_line() {
        use srp_validate::system_report::{Hash, List, SystemInfo, Monitors, Reading, Size, Text, Version};
        fn text<const N: usize>(text: &str) -> Reading<Text<N>> {
            Reading::of(Text::of_chars(text.chars()))
        }
        let info = SystemInfo {
            install: Reading::Read(Hash::new([0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef])),
            system_uuid: Reading::Absent,
            system_serial: Reading::Unread,
            adapters: Reading::of(List::of(&[Hash::new([0x11; 8]), Hash::new([0x22; 8])])),
            cpu: text("AMD Ryzen 7 5800X 8-Core Processor"),
            cpus: Reading::Read(16),
            ram_mib: Reading::Read(32_691),
            display: text("NVIDIA GeForce \"RTX\" 3070"),
            monitors: Reading::of(Monitors::new(2, &[Size { width: 2560, height: 1440 }, Size { width: 1920, height: 1080 }])),
            version: Reading::Read(Version { major: 10, minor: 0, build: 19045 }),
            wine: Reading::Read(false),
            ui_language: Reading::Read(0x419),
            locale: text("ru-RU"),
            layouts: Reading::of(List::of(&[0x0409_0409, 0x0419_0419])),
            time_zone: text("Russian Standard Time"),
            bias: Reading::Read(-180),
            ..SystemInfo::UNREAD
        };
        let (bytes, len) = srp_validate::report::Report::System(info).part(0x8000_0001, 0).unwrap();
        let carrier = Carrier::parse(&bytes[..len]).unwrap();
        let Body::System(info) = carrier.body else { panic!("{carrier:?}") };
        assert_eq!(
            system_line(&info, "Ivan", 7, 0x8000_0001),
            "Ivan (account 7), match 0x80000001: install 0123456789abcdef system-uuid absent system-serial unread \
             board-serial unread volume unread own unread game-install unread adapters 1111111111111111,2222222222222222 \
             | cpu \"AMD Ryzen 7 5800X 8-Core Processor\" cpus 16 ram 32691 MiB display \"NVIDIA GeForce \\\"RTX\\\" 3070\" \
             monitors 2: 2560x1440,1920x1080 | os 10.0.19045 wine no ui-language 0419 locale \"ru-RU\" \
             layouts 04090409,04190419 time-zone \"Russian Standard Time\" bias -180"
        );
        assert_eq!(
            system_line(&SystemInfo::UNREAD, "Ivan", 7, 1),
            "Ivan (account 7), match 0x1: install unread system-uuid unread system-serial unread board-serial unread \
             volume unread own unread game-install unread adapters unread | cpu unread cpus unread ram unread display unread monitors unread \
             | os unread wine unread ui-language unread locale unread layouts unread time-zone unread bias unread"
        );
    }

    #[test]
    fn a_performance_summary_and_hit_registration_are_one_line_each() {
        use srp_validate::modules::Minute;
        use srp_validate::perf_report::{
            AmbientOcclusion, AntiAliasing, Bucket, Capped, Centre, FrameCounts, GameThread, Geometry, Join,
            LimitSeconds, Played, PlayedValues, Preset, Rate, Renderer, Resolution, Settings, Setup, Shadows, Summary,
            Textures,
        };
        let setup = Setup {
            revision: 92,
            renderer: Renderer::DirectX11,
            resolution: Resolution::new(2560, 1440),
            preset: Preset::new(3),
            settings: Settings {
                antialiasing: Some(AntiAliasing::Fxaa),
                ambient_occlusion: Some(AmbientOcclusion::Ssdo),
                shadows: Some(Shadows::High),
                textures: Some(Textures::Medium),
                geometry: Some(Geometry::High),
                decorations: None,
            },
        };
        let played = Played::new(PlayedValues {
            fps_median: 120,
            fps_low: 45,
            worst_ms: 85,
            limits: LimitSeconds { frame_cap: 10, video_memory: 0, gpu: 600, game_thread: 200, render_thread: 40, none: 50 },
            drops: 3,
            frames: FrameCounts { frames: 108_000, over_33: 40, over_50: 12, over_100: 2 },
            buckets: [
                Bucket { seconds: 60, fps_median: 160 },
                Bucket::default(),
                Bucket { seconds: 300, fps_median: 130 },
                Bucket { seconds: 500, fps_median: 110 },
                Bucket::default(),
            ],
            game: GameThread { frame_tenths: Some(Centre { median: 62, p90: 91 }), wait_mean: 21, wait_p90: 48 },
            rollbacks: Rate { mean_tenths: 512, worst_minute_tenths: 571 },
            reruns: Rate { mean_tenths: 1180, worst_minute_tenths: 1302 },
            capped: Capped { render: [0, 2, 5, 3, 0], gpu: [10, 0, 0, 0, 0] },
        });
        let summary = Summary::new(When::Ended, setup, Join { seconds: 31, worst_ms: 2757 }, played).unwrap();
        let (bytes, len) = srp_validate::report::Report::Perf(summary).part(0x8000_0001, 0).unwrap();
        let carrier = Carrier::parse(&bytes[..len]).unwrap();
        let Body::Perf(summary) = carrier.body else { panic!() };
        assert_eq!(
            perf_line(&summary, "Ivan", 7, 0x8000_0001),
            "Ivan (account 7), match 0x80000001, ended, revision 92, dx11 2560x1440, preset 3, aa fxaa ao ssdo shadows high \
             textures medium geometry high decorations unknown, join 31 s worst 2757 ms, played 900 s, fps median 120 \
             low 45, worst 85 ms, limit cap 10 memory 0 gpu 600 game 200 render 40 none 50, drops 3, frames 108000 \
             over33 40 over50 12 over100 2, players 1-4 60 s 160 fps, 5-8 0 s 0 fps, 9-12 300 s 130 fps, 13-16 500 s \
             110 fps, 17-20 0 s 0 fps, game frame ms median 6.2 p90 9.1, render waits for game mean 21% p90 48%, \
             rollbacks/s mean 51.2 worst minute 57.1, re-run ticks/s mean 118.0 worst minute 130.2, capped render \
             0/2/5/3/0 gpu 10/0/0/0/0"
        );
        let joining =
            Summary::new(When::Minute(Minute::FIRST), setup, Join { seconds: 60, worst_ms: 400 }, None).unwrap();
        assert!(perf_line(&joining, "Ivan", 7, 1).ends_with(", minute 1, revision 92, dx11 2560x1440, preset 3, aa fxaa \
             ao ssdo shadows high textures medium geometry high decorations unknown, join 60 s worst 400 ms, played 0 s"));
        // the newest kept: the close over any minute, a later minute over an earlier one, whatever order they came in
        let mut kept = Kept::default();
        assert!(kept.keep(&Body::Perf(summary), "Ivan", 7, 1));
        assert!(kept.keep(&Body::Perf(joining), "Ivan", 7, 1));
        assert_eq!(kept.perf.as_ref().map(|(_, s)| s.moment()), Some(When::Ended));
        let hits = srp_validate::hit_report::Summary::new(
            When::Minute(Minute::FIRST),
            srp_validate::hit_report::Counts {
                shots: 900,
                markers: 120,
                confirmed: 118,
                markers_unconfirmed: 6,
                confirmed_unmarked: 4,
                markers_unsettled: 1,
                kills: 9,
                deaths: 7,
                both_died: 1,
            },
            srp_validate::hit_report::Trial::None,
        )
        .unwrap();
        assert!(kept.keep(&Body::Hits(hits), "Ivan", 7, 1));
        assert_eq!(
            hits_line(&hits, "Ivan", 7, 1),
            "Ivan (account 7), match 0x1, minute 1, shots 900, markers 120, confirmed 118, markers without a confirmed \
             hit 6, confirmed without a marker 4, markers unsettled 1, kills 9, deaths 7, both died 1, trial none"
        );
    }

    #[test]
    fn a_trial_matchs_hit_registration_tells_its_counters() {
        use srp_validate::hit_report::confirmed::{Age, Class, Counters, Frame, Level, Off, RewoundHit, Side};
        use srp_validate::hit_report::{Counts, Summary, Trial};
        let mut counters = Counters::EMPTY;
        for (class, level_mm, under_mm, moved_mm) in
            [(Class::Rest, 3, 0, 0), (Class::Rest, 51, 0, 0), (Class::JumpOrFall, 450, 230, 0), (Class::Stop, 130, 0, 0), (Class::Reversal, 90, 0, 35)]
        {
            counters.shown(class, Off { level_mm, under_mm, moved_mm });
        }
        for (frame, mm) in [(Frame::Knot, 31), (Frame::Late, 120), (Frame::Age, 75), (Frame::Other, 0)] {
            counters.step(frame, mm);
        }
        let level = |ms| Level::of_ms(ms).unwrap();
        for ms in [0, 90, 90] {
            counters.second(level(ms));
        }
        let hit = RewoundHit { level: level(90), declared: Age::new(120).unwrap(), off_mm: 55, behind_cover: false, target_lower: true };
        counters.rewound(Side::Shooting, hit);
        counters.rewound(Side::Hit, RewoundHit { level: level(150), declared: Age::MAX, off_mm: 260, behind_cover: true, ..hit });
        let counts = Counts { shots: 900, markers: 120, confirmed: 118, markers_unconfirmed: 6, confirmed_unmarked: 4, ..Counts::default() };
        let summary = Summary::new(When::Ended, counts, Trial::ConfirmedView(counters)).unwrap();
        // as the game sends it and the server reads it
        let (bytes, len) = srp_validate::report::Report::Hits(summary).part(0x8000_0001, 0).unwrap();
        let Body::Hits(read) = Carrier::parse(&bytes[..len]).unwrap().body else { panic!() };
        let mut kept = Kept::default();
        assert!(kept.keep(&Body::Hits(read), "Ivan", 7, 0x8000_0001));
        assert_eq!(
            hits_line(&read, "Ivan", 7, 0x8000_0001),
            "Ivan (account 7), match 0x80000001, ended, shots 900, markers 120, confirmed 118, markers without a \
             confirmed hit 6, confirmed without a marker 4, markers unsettled 0, kills 0, deaths 0, both died 0, trial \
             confirmed-view, seconds by age 1/0/0/0/0/0/2/0/0/0/0, shown jump 0/0/0/0/1 sum 450, shown reversal \
             0/1/0/0/0 sum 90, shown stop 0/0/1/0/0 sum 130, shown crouch 0/0/0/0/0 sum 0, shown rest 1/1/0/0/0 sum \
             54, greatest 450, under 0/1/0, moved 1 ticks 3 cm, steps late 0/0/1 age 0/1/0 knot 1/0/0 other 0/0/0, \
             shooting levels 0/0/0/0/0/1/0/0/0/0 declared 120 mm 0/1/0/0/0 sum 55 cover 0 lower 1 sum 55 cover 0, hit \
             levels 0/0/0/0/0/0/0/0/0/1 declared 150 mm 0/0/0/1/0 sum 260 cover 1 lower 1 sum 260 cover 1"
        );
        // a block a game's counting does not make refuses the whole report: more ticks under than ticks
        let mut broken = bytes[..len].to_vec();
        broken[len - 254 + 97] = 9;
        assert_eq!(Carrier::parse(&broken), None);
    }

    /// The pieces a recorder makes of `seconds` seconds, each with a key's
    /// press and release, a mouse move and a turn, ended `how`.
    fn pieces(seconds: u32, how: Last) -> Vec<Piece> {
        use srp_validate::timeline::{Button, Edge, Input, MatchTime, Recorder, Sample};
        let mut out = Vec::new();
        let mut recorder = Recorder::new();
        for s in 0..seconds {
            let at = |ms: u32| MatchTime::from_ms(60_000 + s * 1000 + ms);
            for (ms, sample) in [
                (5, Sample::Event(Input::Key(0x11), Edge::Press)),
                (10, Sample::Mouse { x: 12, y: -3 }),
                (10, Sample::Turn { yaw: -0.5, pitch: 0.25 }),
                (250, Sample::Event(Input::Button(Button::new(0).unwrap()), Edge::Press)),
                (480, Sample::Event(Input::Key(0x11), Edge::Release)),
            ] {
                recorder.add(at(ms), sample, &mut |piece| out.push(piece));
            }
        }
        recorder.end(how, &mut |piece| out.push(piece));
        out
    }

    #[test]
    fn a_timeline_is_one_line_once_all_its_pieces_are_in() {
        let all = pieces(60, Last::Finished);
        assert!(all.len() > 2);
        assert_eq!(
            piece_text(&all[0]).split(" | ").next().unwrap(),
            "60 m 12,-3 t -0.5,0.25 k11+5 b0+250 k11-480"
        );
        // out of order, the last piece before one of the others
        let mut timeline = Timeline::default();
        let (last, rest) = all.split_last().unwrap();
        timeline.add(last, "Ivan", 7, 0x8000_0001);
        for piece in rest.iter().rev() {
            assert!(matches!(timeline.0, Gathered::Gathering(_)));
            timeline.add(piece, "Ivan", 7, 0x8000_0001);
        }
        assert!(matches!(timeline.0, Gathered::Written));
        timeline.add(&all[0], "Ivan", 7, 0x8000_0001);
        assert!(matches!(timeline.0, Gathered::Written), "one line a connection");
    }

    #[test]
    fn a_timeline_cut_short_says_what_it_lacks() {
        let all = pieces(60, Last::Closed);
        let mut timeline = Timeline::default();
        timeline.add(&all[1], "Ivan", 7, 0x8000_0001);
        let Gathered::Gathering(gathered) = &timeline.0 else { panic!() };
        let line = gathered.line();
        assert!(line.starts_with("Ivan (account 7), match 0x80000001, unfinished, pieces 1, missing 0: "), "{line}");
        timeline.add(all.last().unwrap(), "Ivan", 7, 0x8000_0001);
        let Gathered::Gathering(gathered) = &timeline.0 else { panic!() };
        let missing: Vec<String> = (0..all.len() - 1).filter(|&n| n != 1).map(|n| n.to_string()).collect();
        assert!(gathered.line().starts_with(&format!("Ivan (account 7), match 0x80000001, closed, pieces 2, missing {}: ", missing.join(","))));
        // a match with nothing recorded: its one empty piece
        let mut quiet = Timeline::default();
        let empty = pieces(0, Last::Finished);
        assert_eq!(empty.len(), 1);
        quiet.add(&empty[0], "Ivan", 7, 1);
        assert!(matches!(quiet.0, Gathered::Written));
    }
}
