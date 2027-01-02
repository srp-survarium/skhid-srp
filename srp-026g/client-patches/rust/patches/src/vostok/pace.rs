//! How fast a player goes, in the game's memory, for patch 486 (posture): its config's speeds, what its kit, its drugs and its
//! gun make of them, and what the last hits do. The rule is game-core's.

use engine_math::GameTime;
use game_core::pace::{Blow, Boost, Forward, Gait, Heading, Rolls, Staggering, of_clips, of_steps};

use super::context::{Context, Reg};
use super::modifiers::KitModifiers;
use super::posture::Mover;
use super::world::{floats, read};
use super::{mechanism, medical, srp_modifiers, technical};
use crate::raw::site;
use crate::srp_modifiers::SrpModifier;

/// How fast the clips of going somewhere play.
pub fn clips(ctx: &mut Context<'_>) {
    use site::pace_clips as at;
    // SAFETY: at movement_speed's start the direction is in EAX and a live player, their posture, the mode and whether they
    // aim are on the stack; the answer goes back in XMM0.
    let speed = unsafe {
        let told = at::arguments(ctx).expect("pace: a clip's arguments");
        let mover = Mover::of(told.player().expect("pace: whose"), ctx.thread());
        let gait = Gait::of(at::direction(ctx), read(told.posture()), read(told.mode()));
        mover.of_clips(gait.expect("pace: a way to go"), read(told.aims()) != 0)
    };
    ctx.set_xmm_f32(0, speed);
}

/// How far a second's steps go at most.
pub fn steps(ctx: &mut Context<'_>) {
    // SAFETY: at max_speed's start EAX is a live player; the answer goes back in XMM0.
    let mover = unsafe { Mover::of(site::pace_steps::player(ctx).expect("pace: whose"), ctx.thread()) };
    ctx.set_xmm_f32(0, mover.of_steps());
}

/// What the last hits do now, and whether that is something else than before.
pub fn stagger(ctx: &mut Context<'_>) {
    use site::pace_stagger as at;
    // SAFETY: at update_stagger's start EAX is a live player and the time is on the stack; the answer goes back in AL.
    let changed = unsafe {
        let mover = Mover::of(at::player(ctx).expect("pace: whom hits slow"), ctx.thread());
        mover.stagger_at(GameTime(read(at::arguments(ctx).expect("pace: now").time())))
    };
    ctx.set_reg(Reg::Eax, u32::from(changed));
}

/// Less than this is no change.
const SAME: f32 = 1.0e-5;
/// A player's config has so many speeds, and as many least ones.
const SHARES: usize = 13;

impl Mover<'_> {
    fn kit(&self) -> KitModifiers<'_> {
        // SAFETY: `Mover::of`'s contract.
        unsafe { KitModifiers::of_player(self.player, self.thread) }
    }

    fn of_clips(&self, gait: Gait, aims: bool) -> f32 {
        let (player, thread) = (self.player, self.thread);
        // SAFETY: `Mover::of`'s contract: a player has its config's speeds, thirteen of each, and a way's share is one of them.
        let ((wanted, least), boost) = unsafe {
            let (drug, hurt) = medical::speed(player, thread);
            let gun = self.gun().map_or(1.0, |hands| mechanism::speed(thread, hands.weapon));
            let shares = match gait.share(aims) {
                Some(share) if share < SHARES => (read(player.speeds().add(share)), read(player.least_speeds().add(share))),
                Some(_) => panic!("pace: a share past the thirteen"),
                None => (1.0, 1.0),
            };
            (shares, Boost { drug, gun, hurt, oxygen: technical::speed(player) })
        };
        // a roll is looked up where it counts: the crouch's for who is low, the other for who goes back
        let rolls = match gait {
            Gait::Goes { low, heading } => {
                let of = |counts: bool, kind| if counts { srp_modifiers::of(thread, player, kind) } else { 0.0 };
                Rolls { crouch: of(low, SrpModifier::CrouchSpeed), backpedal: of(heading == Heading::Back, SrpModifier::BackpedalSpeed) }
            }
            Gait::Still | Gait::Sprints => Rolls::default(),
        };
        of_clips(wanted, least, gait, aims, rolls, &self.kit(), boost)
    }

    pub(super) fn of_steps(&self) -> f32 {
        // SAFETY: `Mover::of`'s contract: a player has its config's speeds.
        let (forward, drug) = unsafe {
            let [walks, sprints, least_of_walks, least_of_sprints] = floats(self.player.forward_speeds());
            let forward = if self.gun().is_some_and(|hands| hands.is_sprinting()) {
                Forward { wanted: sprints, least: least_of_sprints }
            } else {
                Forward { wanted: walks, least: least_of_walks }
            };
            (forward, medical::drug_speed(self.player, self.thread))
        };
        of_steps(forward, &self.kit(), drug)
    }

    /// The hits which are not felt any more are forgotten.
    pub(super) fn stagger_at(&self, now: GameTime) -> bool {
        let player = self.player;
        // SAFETY: `Mover::of`'s contract: the hits are a vector of the player's, and what they come to is in its kit.
        unsafe {
            let staggering = Staggering { most: read(player.most_stagger()), lasts: read(player.stagger_lasts()) };
            let mut slows = 0.0;
            let hits = player.recent_hits();
            if let (Some(first), Some(end)) = (hits.first(), hits.end()) {
                let count = end.index_from(first).expect("pace: the hits of a player");
                let blow = |at: usize| Blow { at: GameTime(read(first.at(at).time())), slows: read(first.at(at).stopping()) };
                let mut felt = 0;
                for at in (0..count).filter(|&at| staggering.is_felt(blow(at), now)) {
                    let Blow { at: when, slows } = blow(at);
                    first.at(felt).time().write(when.0);
                    first.at(felt).stopping().write(slows);
                    felt += 1;
                }
                hits.set_end(Some(first.at(felt)));
                slows = if felt == 0 {
                    staggering.rest()
                } else {
                    staggering.stagger((0..felt).map(blow), &self.kit(), |sum| medical::stopping(player, self.thread, sum))
                };
            }
            let node = player.stagger();
            if SAME > (read(node.value()) - slows).abs() {
                return false;
            }
            self.kit().set(node, slows);
            true
        }
    }
}
