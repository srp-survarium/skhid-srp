//! A temporary shot sample, between patch 296's evaluate_frame and its
//! weighting of this clip into one layer. Never mutate the shared clip.
use super::{Context, Gun, WeaponId, raw, read};
use crate::vostok::ui::c_string;
use core::sync::atomic::{AtomicU32, Ordering};

/// Fast path for the mixer's many bones. An aligned dword load in the
/// x86 entry skips the callback when this version has no motion changes.
/// The version's settings themselves are protected by the guns lock.
#[cfg(feature = "lab-template")]
#[unsafe(no_mangle)]
static SRP_LAB_HAS_MOTION: AtomicU32 = AtomicU32::new(0);

pub fn select(table: &weapon_lab::Table) {
    #[cfg(feature = "lab-template")]
    SRP_LAB_HAS_MOTION.store(
        if table
            .entries()
            .iter()
            .any(|e| e.stat() == weapon_lab::Stat::RecoilVersion && e.value() == Some(2.0))
        {
            2
        } else {
            u32::from(table.entries().iter().any(|e| e.stat().motion()))
        },
        Ordering::Release,
    );
    #[cfg(not(feature = "lab-template"))]
    let _ = table;
}

static SEEN: AtomicU32 = AtomicU32::new(0);

pub fn reset() {
    #[cfg(feature = "lab-template")]
    SRP_LAB_HAS_MOTION.store(0, Ordering::Release);
    SEEN.store(0, Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Actor(u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Optics {
    Bare,
    Equipped,
}

#[derive(Clone, Copy)]
pub enum Target {
    Camera(recoil::Aim),
    Body(Optics),
}

impl Gun<'_> {
    pub fn view(&self) -> (recoil::Aim, Optics) {
        // SAFETY: the live weapon is retained for the registry walk or bind.
        let (aim, optic) = unsafe { (read(self.weapon.aimed()), self.weapon.optics()) };
        (
            if aim != 0 {
                recoil::Aim::Aimed
            } else {
                recoil::Aim::Hip
            },
            if optic.is_some() {
                Optics::Equipped
            } else {
                Optics::Bare
            },
        )
    }

    /// The player whose hands this gun is in, as an identity only.
    pub fn holder(&self) -> Option<Actor> {
        // SAFETY: in the registry walk or on bind the weapon and its
        // current user are live. +128h holds the active object's address.
        let user = unsafe { self.weapon.user()? };
        // SAFETY: as above. Only compare the held item's identity.
        let held = unsafe { user.held_item()? };
        (held.address() == self.weapon.address()).then_some(Actor(user.address()))
    }
}

/// Back in metres (+Z), pitch and yaw in radians (X, Y), relative to
/// frame zero. None leaves the engine's exact original sample in place.
pub struct Offset {
    pub z: Option<f32>,
    pub x_angle: Option<f32>,
    pub y_angle: Option<f32>,
}

pub struct Sample<'a> {
    pub actor: Actor,
    pub item: WeaponId,
    pub bone: &'a [u8],
    frame: raw::LabSampleFrame,
    state: raw::AnimationState,
    _site: core::marker::PhantomData<&'a super::Thread>,
}

impl<'a> Sample<'a> {
    pub fn at(ctx: &'a Context<'_>) -> Option<Self> {
        use raw::site::weapon_lab_sample as site;
        // SAFETY: patch 296 calls this entry with its live state, bone
        // and evaluate_frame arguments still in their original slots.
        let (state, bone, frame) =
            unsafe { (site::state(ctx)?, site::bone(ctx)?, site::frame(ctx)?) };
        // SAFETY: the skeleton owns this zero-terminated name throughout the pass.
        let name = unsafe { c_string(bone.name(), 64)? }.to_bytes();
        // SAFETY: the mixer already selected this live node by this identity.
        let id = unsafe { read(state.node()?.animated_object()) };
        Some(Self {
            actor: Actor(id),
            item: WeaponId(id),
            bone: name,
            frame,
            state,
            _site: core::marker::PhantomData,
        })
    }

    /// The active resource and phase of the pass. A shot split over
    /// multiple intervals still plays just once.
    pub fn clip(&self, selected: impl FnOnce(&[u8]) -> bool) -> Option<(&[u8], f32)> {
        // SAFETY: the mixer holds the node and its contiguous interval
        // array (+18h, +48h count, resolve_links 0x3958B4) for this pass.
        let (at, intervals, count, mut elapsed) = unsafe {
            let node = self.state.node()?;
            (
                read(self.state.interval()),
                node.intervals()?,
                read(node.interval_count()),
                read(self.state.seconds()),
            )
        };
        if at >= count {
            return None;
        }
        // SAFETY: index bounded above. Each interval retains its clip and
        // the name registry owns the C string as long as that clip lives.
        let resource = unsafe { intervals.at(at as usize).clip()? };
        // SAFETY: same retained resource, as in lobby_idle.
        let name = unsafe { c_string(resource.name_entry()?.name(), 256)? };
        if !selected(name.to_bytes()) {
            return None;
        }
        let mut duration = 0.0;
        for i in 0..count {
            // SAFETY: i is inside this live array.
            let (clip, length) = unsafe {
                let interval = intervals.at(i as usize);
                (interval.clip()?, read(interval.length()))
            };
            if clip.address() != resource.address() {
                continue;
            }
            if i < at {
                elapsed += length;
            }
            duration += length;
        }
        (duration > 0.0 && duration.is_finite()).then(|| (name.to_bytes(), elapsed / duration))
    }

    /// Confirm the first actual shot sample of each kind once per match.
    pub fn note(&self, target: Target, clip: &[u8]) {
        use crate::vostok::log::{Piece::Text, line};
        let (bit, label) = match target {
            Target::Camera(_) => (1, "Camera wobble"),
            Target::Body(_) => (2, "Gun kick"),
        };
        if SEEN.load(Ordering::Relaxed) & bit == 0
            && SEEN.fetch_or(bit, Ordering::Relaxed) & bit == 0
        {
            line(&[
                Text("weapon_lab: sampled "),
                Text(label),
                Text(" "),
                Text(core::str::from_utf8(clip).unwrap_or("?")),
            ]);
        }
    }

    pub fn pose(&mut self, joint: Option<[f32; 6]>, custom: Option<Offset>) {
        let mut delta = joint.map_or([None; 6], |axes| axes.map(Some));
        if let Some(offset) = custom {
            delta[2] = offset.z.or(delta[2]);
            delta[3] = offset.x_angle.or(delta[3]);
            delta[4] = offset.y_angle.or(delta[4]);
        }
        let mut rest = [0.0; 6];
        let mut domains = [0; 6];
        // SAFETY: the very same channels patch 296 just sampled, with
        // six or nine channels. We only request the first six, in locals.
        unsafe {
            raw::engine_evaluate_frame(
                rest.as_mut_ptr(),
                self.frame.channels().cast(),
                0.0,
                domains.as_mut_ptr(),
                6,
            );
        }
        for (i, (base, change)) in rest.into_iter().zip(delta).enumerate() {
            if let Some(value) = change {
                // SAFETY: the output is this thread's local sample of at least
                // six floats. The six-element zip bounds the channel index.
                unsafe { self.frame.values().add(i).write(base + value) };
            }
        }
    }
}
