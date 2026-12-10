//! A fingerprint of the bench's match at every tick (`SRP_BENCH_FINGERPRINT=<dir>`): for a change that must leave the
//! bots' decisions as they were (a refactor), two runs' files show the first tick where their states part, even when
//! the decision digest (`tallies/decisions.rs`) only sees it later or not at all (an RNG draw that moved, a body that
//! stands a little elsewhere).
//!
//! Each tick hashes, after the bots' inputs went in: every body of the stand-in game (its feet, view, keys, health,
//! whether it lives) and every bot's random stream (`rng.rs`). One line a tick, `<clock>\t<tick>\t<running>`, in
//! `<dir>/level_<nn>-<mode>-<n>v<n>-s<seed>.tsv`, and the running value in the bench's `fingerprint` line. Unset, the
//! bench computes nothing. It reads and decides nothing (a run's decision digest is the same with it on).

use std::io::Write;

use mapdata::digest::Digest;

use super::standin::Game;
use crate::v026g::bots::Bots;

pub(crate) struct Fingerprint {
    file: Option<std::io::BufWriter<std::fs::File>>,
    running: Digest,
    ticks: u64,
}

impl Fingerprint {
    /// The run's fingerprint, written to the setting's folder; off when the setting is unset.
    pub(crate) fn open(level: u8, mode: u8, per_team: usize, seed: u32) -> Self {
        let file = super::settings::bench_settings().var_os("SRP_BENCH_FINGERPRINT").map(|dir| {
            let path = std::path::Path::new(&dir).join(format!("level_{level:02}-{mode}-{per_team}v{per_team}-s{seed}.tsv"));
            std::io::BufWriter::new(std::fs::File::create(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
        });
        Self { file, running: Digest::new(), ticks: 0 }
    }

    /// One tick's state, after the bots' inputs of the tick.
    pub(crate) fn tick(&mut self, clock: u32, game: &Game, bots: &Bots) {
        let Some(file) = self.file.as_mut() else {
            return;
        };
        let mut tick = Digest::new();
        tick.u64(u64::from(clock));
        for body in &game.bodies {
            for value in [body.feet.x, body.feet.y, body.feet.z, body.yaw, body.pitch, body.health] {
                tick.f32(value);
            }
            tick.u64(u64::from(body.keys));
            tick.u64(u64::from(body.alive));
        }
        for bot in &bots.bots {
            match bot {
                // The stream's state, as its `Debug` gives it (`Rng(<u64>)`).
                Some(bot) => format!("{:?}", bot.rng).bytes().for_each(|b| tick.u64(u64::from(b))),
                None => tick.u64(u64::MAX),
            }
        }
        let tick = tick.finish();
        self.running.u64(tick);
        self.ticks += 1;
        writeln!(file, "{clock}\t{tick:016x}\t{:016x}", self.running.finish()).unwrap();
    }

    /// The bench's line: the running fingerprint and the ticks it covers; none when the setting is unset.
    pub(crate) fn line(&mut self) -> Option<String> {
        let file = self.file.as_mut()?;
        file.flush().unwrap();
        Some(format!("fingerprint {:016x} ({} ticks)", self.running.finish(), self.ticks))
    }
}
