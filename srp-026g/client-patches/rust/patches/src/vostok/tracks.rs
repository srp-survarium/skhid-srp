//! The tracks of a map's `track` objects (`anm_track`): the game's object keeps one word of ours, where the track is.

use alloc::boxed::Box;
use alloc::vec::Vec;

use animation::matrix::Matrix;
use animation::track::{CHANNELS, Curve, Key, Track};

use super::config::{ConfigTable, ConfigValue};
use super::context::{Context, Reg};
use super::world::read;
use crate::raw::{self, site};

/// The game's object of a track, which owns ours from its load to its end.
struct Slot(raw::AnmTrack);

impl Slot {
    /// # Safety
    /// The word is one that `made` or `keep` wrote.
    unsafe fn track(&self) -> Option<&Track> {
        // SAFETY: the caller's; nobody else has the track, and the object's owner asks for one thing at a time.
        unsafe { (read(self.0.ours()) as usize as *const Track).as_ref() }
    }

    /// Lets the track go, and keeps another or none.
    ///
    /// # Safety
    /// As [`Self::track`].
    unsafe fn keep(&self, track: Option<Track>) {
        // SAFETY: the caller's; the word is written before the track before it is let go.
        unsafe {
            let before = read(self.0.ours()) as usize as *mut Track;
            let now = track.map_or(core::ptr::null_mut(), |track| Box::into_raw(Box::new(track)));
            self.0.ours().write(now as usize as u32);
            if !before.is_null() {
                drop(Box::from_raw(before));
            }
        }
    }
}

/// The object is made, with no track (0x393CB0).
pub fn made(ctx: &mut Context<'_>) {
    // SAFETY: at the constructor: 14h bytes that are the object's from now on.
    let track = unsafe {
        let track = site::track_made::arguments(ctx).and_then(|told| told.track()).expect("a track's memory");
        track.ours().write(0);
        track
    };
    ctx.set_reg(Reg::Eax, track.address());
}

/// A track is read out of its object's config (0x394870).
pub fn load(ctx: &mut Context<'_>) {
    // SAFETY: at the entry: EAX the config's value, alive and not changed during the call, and an object that was made.
    unsafe {
        let slot = Slot(site::track_load::arguments(ctx).and_then(|told| told.track()).expect("a track"));
        let config = ConfigValue::read(site::track_load::config(ctx).expect("a track's config"));
        slot.keep(Some(told(&config.and_then(ConfigValue::table).expect("a track's config"))));
    }
}

/// The curves a config tells. One of a version the game does not know has none.
fn told(config: &ConfigTable<'_>) -> Track {
    let version = config.required(c"version").and_then(ConfigValue::integer).expect("a track's version");
    if version != 1 {
        return Track::default();
    }
    let channels = config.required(c"channels").and_then(ConfigValue::table).expect("a track's channels").entries();
    let mut curves: [Curve; CHANNELS.len()] = Default::default();
    for (name, curve) in channels.keyed() {
        let name = name.expect("a channel's name").to_bytes();
        let channel = CHANNELS.iter().position(|channel| *channel == name).expect("a place or a turn");
        curves[channel] = told_curve(&curve.and_then(ConfigValue::table).expect("a channel's curve"));
    }
    Track::new(curves)
}

fn told_curve(config: &ConfigTable<'_>) -> Curve {
    let value = |name| config.required(name);
    let is = |name| value(name).and_then(ConfigValue::boolean).expect("yes or no");
    let beyond = |name| value(name).and_then(ConfigValue::integer).expect("how a curve goes on");
    let plain = !is(c"is_weighted") && !is(c"is_static") && beyond(c"pre_inf") == 0 && beyond(c"post_inf") == 0;
    assert!(plain, "a track's curve has no weights and stands still outside of its keys");
    let keys = value(c"keys").and_then(ConfigValue::entries).expect("a curve's keys");
    let keys: Vec<Key> = keys.iter().map(|key| told_key(&key.and_then(ConfigValue::table).expect("a key"))).collect();
    Curve::new(keys).expect("keys that go up in time, each to the next by a tangent")
}

fn told_key(config: &ConfigTable<'_>) -> Key {
    let number = |name| config.required(name).and_then(ConfigValue::number).expect("a key's number");
    let pair = |name| match config.required(name) {
        Ok(ConfigValue::Pair(pair)) => pair,
        _ => panic!("a key's tangent"),
    };
    Key { time: number(c"time"), value: number(c"value"), arrives: pair(c"in_tan"), leaves: pair(c"out_tan") }
}

/// When its first curve starts (0x3943C0).
pub fn starts(ctx: &mut Context<'_>) {
    // SAFETY: at the entry: an object that was made.
    let start = unsafe { seconds(site::track_starts::track(ctx)) }.0;
    ctx.set_xmm_f32(0, start);
}

/// When its last curve ends (0x394410).
pub fn ends(ctx: &mut Context<'_>) {
    // SAFETY: at the entry: an object that was made.
    let end = unsafe { seconds(site::track_ends::track(ctx)) }.1;
    ctx.set_xmm_f32(0, end);
}

/// # Safety
/// An object that was made, and is not at its end.
unsafe fn seconds(track: Option<raw::AnmTrack>) -> (f32, f32) {
    let slot = Slot(track.expect("a track"));
    // SAFETY: the caller's.
    unsafe { slot.track() }.expect("a track that was loaded").seconds()
}

/// Where it is at a moment (0x394140).
pub fn at(ctx: &mut Context<'_>) {
    // SAFETY: at the entry: EAX an object that was made, room for a matrix and a time.
    unsafe {
        let told = site::track_at::arguments(ctx).expect("the arguments");
        let slot = Slot(site::track_at::track(ctx).expect("a track"));
        let place = slot.track().expect("a track that was loaded").at(read(told.seconds()));
        told.matrix().cast::<Matrix>().write_unaligned(place);
    }
}

/// The object goes, and its track with it (0x393CF0).
pub fn gone(ctx: &mut Context<'_>) {
    // SAFETY: at the destructor: an object that was made, for the last time.
    unsafe { Slot(site::track_gone::arguments(ctx).and_then(|told| told.track()).expect("a track")).keep(None) };
}
