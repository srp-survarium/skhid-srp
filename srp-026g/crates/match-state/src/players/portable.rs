//! The portable object: what a gun in the hands and a carried battery both end with
//! (`portable_interactive_object_core`, `srp_validate::world::Portable`). It is the holder's
//! animation selector: which way of standing, running or jumping the player is in, and how
//! hard each part of the body was hit of late.
//!
//! | kind | most | row | read by |
//! |---|---|---|---|
//! | portable | one for each thing in a player's hands | [`Portable`] 120, align 4 | the selector's step (its state every tick), a hit (the parts) |
//!
//! A jump is one enum: a sprint jump goes through a sprint jump's steps and any other through a
//! short jump's, and only a jump from the spot in a direction has a weight of its own for the
//! on-site animation (the others' is 1.0, which is not kept). The wire says the type, the step
//! and the weight apart and its reader refuses what does not fit; here it cannot be said.

use engine_math::GameTime;
use game_core::posture::Leap;
use srp_validate::Finite;
use srp_validate::world as wire;
use srp_validate::writer::Writer;

use crate::error::{DecodeFault, EncodeFault};
use crate::{row, state_row};

/// The hit animations selector's body parts (the name table 0x91FF08): head, back, the arms,
/// the two sides of the chest, the legs.
pub const HIT_PARTS: usize = wire::HIT_BODY_PARTS.len();

/// Where a sprint jump goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SprintWay {
    Forward,
    ForwardRight,
    ForwardLeft,
}

/// Where a jump from the spot goes, clockwise from straight ahead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Way {
    Forward,
    ForwardRight,
    Right,
    BackRight,
    Back,
    BackLeft,
    Left,
    ForwardLeft,
}

row! {
    /// What every step of a jump waits for: an interval of its animation, and whether the jump
    /// is over.
    pub struct JumpWait[size 3, align 1] {
        pub interval: Option<u8> = None,
        pub finished: bool = false,
    }

    /// How a part of the body was hit of late.
    pub struct HitPart[size 12, align 4] {
        /// 0 until the first hit.
        pub last_hit: GameTime = GameTime(0),
        pub current: u32 = 0,
        pub target: u32 = 0,
    }
}

/// The steps of a sprint jump (`jump_logic`'s prepare, start, landing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SprintStep {
    Prepare { wait: JumpWait, time_scale: f32, prepare_ended: bool },
    Start { wait: JumpWait, preface_ended: bool, jump_ended: bool },
    Landing { wait: JumpWait, landing_ended: bool },
}

/// The steps of any other jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShortStep {
    Start { wait: JumpWait, animation_ended: bool },
    Landing { wait: JumpWait },
}

/// A jump that is no sprint jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShortJump {
    OnSite,
    /// `on_site_weight`: how much of the on-site animation is in it.
    FromSite { way: Way, on_site_weight: f32 },
}

/// A jump (`player_logic_stand_jump_state` 0x337510).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jump {
    Sprint { way: SprintWay, from_right_leg: bool, step: SprintStep },
    Short { jump: ShortJump, from_right_leg: bool, step: ShortStep },
}

impl Jump {
    /// Which of the rule's leaps it is (`game_core::posture::Leap`, the jump kind a body's
    /// `pace` has too): the selector's jump says it by its shape, so a sprint jump cannot have
    /// a short jump's steps.
    pub const fn leap(&self) -> Leap {
        match *self {
            Jump::Sprint {
                way: SprintWay::Forward,
                ..
            } => Leap::Long,
            Jump::Sprint {
                way: SprintWay::ForwardRight,
                ..
            } => Leap::LongRight,
            Jump::Sprint {
                way: SprintWay::ForwardLeft,
                ..
            } => Leap::LongLeft,
            Jump::Short {
                jump: ShortJump::OnSite,
                ..
            } => Leap::Up,
            Jump::Short {
                jump: ShortJump::FromSite { way, .. },
                ..
            } => match way {
                Way::Forward => Leap::Forward,
                Way::ForwardRight => Leap::ForwardRight,
                Way::Right => Leap::Right,
                Way::BackRight => Leap::BackRight,
                Way::Back => Leap::Back,
                Way::BackLeft => Leap::BackLeft,
                Way::Left => Leap::Left,
                Way::ForwardLeft => Leap::ForwardLeft,
            },
        }
    }
}

/// The animation selector's state (`weapon_user_animations_selector`'s machine, 0x2FAB70).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Selector {
    StandOnSite,
    StandRun,
    StandSprint,
    StandJump(Jump),
    CrouchOnSite,
    CrouchWalk,
    /// `animation`: which of the holder's death animations (their count is the game data's).
    Dead { ready_to_be_deactivated: bool, animation: u8 },
}

/// The portable object of a thing in a player's hands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Portable {
    /// The selector's `m_random.seed()`: any u32.
    pub seed: u32,
    pub selector: Selector,
    /// By [`wire::HIT_BODY_PARTS`].
    pub hits: [HitPart; HIT_PARTS],
    pub right_leg_is_supporting: bool,
}

impl Portable {
    pub const AT_REST: Portable = Portable {
        seed: 0,
        selector: Selector::StandOnSite,
        hits: [HitPart { last_hit: GameTime(0), current: 0, target: 0 }; HIT_PARTS],
        right_leg_is_supporting: false,
    };
}

state_row! {
    SprintWay[size 1, align 1] = SprintWay::Forward;
    Way[size 1, align 1] = Way::Forward;
    Selector[size 16, align 4] = Selector::StandOnSite;
    Portable[size 120, align 4] = Portable::AT_REST;
    Option<Portable>[size 120, align 4] = None;
}

fn wait_of(wait: wire::JumpWait) -> JumpWait {
    JumpWait { interval: wait.interval_id_to_wait_for(), finished: wait.is_jump_finished() }
}

fn jump_of(view: &wire::Jump) -> Result<Jump, DecodeFault> {
    use wire::JumpType as Type;
    let from_right_leg = view.from_right_leg();
    let sprint = |way| {
        let step = match view.step() {
            wire::JumpStep::Prepare { wait, time_scale, prepare_interval_ended } => SprintStep::Prepare {
                wait: wait_of(wait),
                time_scale: time_scale.get(),
                prepare_ended: prepare_interval_ended,
            },
            wire::JumpStep::Start { wait, preface_interval_ended, jump_interval_ended } => SprintStep::Start {
                wait: wait_of(wait),
                preface_ended: preface_interval_ended,
                jump_ended: jump_interval_ended,
            },
            wire::JumpStep::Landing { wait, landing_interval_ended } => {
                SprintStep::Landing { wait: wait_of(wait), landing_ended: landing_interval_ended }
            }
            wire::JumpStep::ShortStart { .. } | wire::JumpStep::ShortLanding { .. } => {
                return Err(DecodeFault::Unchecked);
            }
        };
        Ok(Jump::Sprint { way, from_right_leg, step })
    };
    let short = |jump| {
        let step = match view.step() {
            wire::JumpStep::ShortStart { wait, jump_animation_ended } => {
                ShortStep::Start { wait: wait_of(wait), animation_ended: jump_animation_ended }
            }
            wire::JumpStep::ShortLanding { wait } => ShortStep::Landing { wait: wait_of(wait) },
            _ => return Err(DecodeFault::Unchecked),
        };
        Ok(Jump::Short { jump, from_right_leg, step })
    };
    let from_site = |way| short(ShortJump::FromSite { way, on_site_weight: view.weight_for_on_site_animation().get() });
    match view.jump_type() {
        Type::NoJump => Err(DecodeFault::Unchecked),
        Type::OnSite => short(ShortJump::OnSite),
        Type::SprintFwd => sprint(SprintWay::Forward),
        Type::SprintFwdRight => sprint(SprintWay::ForwardRight),
        Type::SprintFwdLeft => sprint(SprintWay::ForwardLeft),
        Type::FromSiteFwd => from_site(Way::Forward),
        Type::FromSiteFwdRight => from_site(Way::ForwardRight),
        Type::FromSiteRight => from_site(Way::Right),
        Type::FromSiteBackRight => from_site(Way::BackRight),
        Type::FromSiteBack => from_site(Way::Back),
        Type::FromSiteBackLeft => from_site(Way::BackLeft),
        Type::FromSiteLeft => from_site(Way::Left),
        Type::FromSiteFwdLeft => from_site(Way::ForwardLeft),
    }
}

/// The portable object a view says.
pub(crate) fn decode(view: &wire::Portable) -> Result<Portable, DecodeFault> {
    let selector = match view.selector() {
        wire::SelectorState::StandOnSite => Selector::StandOnSite,
        wire::SelectorState::StandRun => Selector::StandRun,
        wire::SelectorState::StandSprint => Selector::StandSprint,
        wire::SelectorState::StandJump(jump) => Selector::StandJump(jump_of(&jump)?),
        wire::SelectorState::CrouchOnSite => Selector::CrouchOnSite,
        wire::SelectorState::CrouchWalk => Selector::CrouchWalk,
        wire::SelectorState::Dead { is_ready_to_be_deactivated, animation_index } => {
            Selector::Dead { ready_to_be_deactivated: is_ready_to_be_deactivated, animation: animation_index }
        }
    };
    Ok(Portable {
        seed: view.random_seed(),
        selector,
        hits: view.hit_body_parts().map(|part| HitPart {
            last_hit: GameTime(part.last_hit_time_ms()),
            current: part.current_hit_amount(),
            target: part.target_hit_amount(),
        }),
        right_leg_is_supporting: view.right_leg_is_supporting(),
    })
}

/// A float the wire takes: a number.
pub(crate) fn number(value: f32) -> Result<Finite, EncodeFault> {
    Finite::of_bits(value.to_bits()).ok_or(EncodeFault::Unsayable("a float that is no number"))
}

fn wire_wait(wait: JumpWait) -> wire::JumpWait {
    wire::JumpWait::new(wait.interval, wait.finished)
}

fn wire_jump(jump: Jump) -> Result<wire::Jump, EncodeFault> {
    use wire::JumpType as Type;
    let whole = number(1.0)?;
    let (jump_type, from_right_leg, weight, step) = match jump {
        Jump::Sprint { way, from_right_leg, step } => {
            let jump_type = match way {
                SprintWay::Forward => Type::SprintFwd,
                SprintWay::ForwardRight => Type::SprintFwdRight,
                SprintWay::ForwardLeft => Type::SprintFwdLeft,
            };
            let step = match step {
                SprintStep::Prepare { wait, time_scale, prepare_ended } => wire::JumpStep::Prepare {
                    wait: wire_wait(wait),
                    time_scale: number(time_scale)?,
                    prepare_interval_ended: prepare_ended,
                },
                SprintStep::Start { wait, preface_ended, jump_ended } => wire::JumpStep::Start {
                    wait: wire_wait(wait),
                    preface_interval_ended: preface_ended,
                    jump_interval_ended: jump_ended,
                },
                SprintStep::Landing { wait, landing_ended } => {
                    wire::JumpStep::Landing { wait: wire_wait(wait), landing_interval_ended: landing_ended }
                }
            };
            (jump_type, from_right_leg, whole, step)
        }
        Jump::Short { jump, from_right_leg, step } => {
            let (jump_type, weight) = match jump {
                ShortJump::OnSite => (Type::OnSite, whole),
                ShortJump::FromSite { way, on_site_weight } => {
                    let jump_type = match way {
                        Way::Forward => Type::FromSiteFwd,
                        Way::ForwardRight => Type::FromSiteFwdRight,
                        Way::Right => Type::FromSiteRight,
                        Way::BackRight => Type::FromSiteBackRight,
                        Way::Back => Type::FromSiteBack,
                        Way::BackLeft => Type::FromSiteBackLeft,
                        Way::Left => Type::FromSiteLeft,
                        Way::ForwardLeft => Type::FromSiteFwdLeft,
                    };
                    (jump_type, number(on_site_weight)?)
                }
            };
            let step = match step {
                ShortStep::Start { wait, animation_ended } => {
                    wire::JumpStep::ShortStart { wait: wire_wait(wait), jump_animation_ended: animation_ended }
                }
                ShortStep::Landing { wait } => wire::JumpStep::ShortLanding { wait: wire_wait(wait) },
            };
            (jump_type, from_right_leg, weight, step)
        }
    };
    wire::Jump::new(jump_type, from_right_leg, weight, step).ok_or(EncodeFault::Unsayable("a jump the format has not"))
}

/// The view of a portable object: what its writer takes.
pub(crate) fn view(portable: &Portable) -> Result<wire::Portable, EncodeFault> {
    let selector = match portable.selector {
        Selector::StandOnSite => wire::SelectorState::StandOnSite,
        Selector::StandRun => wire::SelectorState::StandRun,
        Selector::StandSprint => wire::SelectorState::StandSprint,
        Selector::StandJump(jump) => wire::SelectorState::StandJump(wire_jump(jump)?),
        Selector::CrouchOnSite => wire::SelectorState::CrouchOnSite,
        Selector::CrouchWalk => wire::SelectorState::CrouchWalk,
        Selector::Dead { ready_to_be_deactivated, animation } => {
            wire::SelectorState::Dead { is_ready_to_be_deactivated: ready_to_be_deactivated, animation_index: animation }
        }
    };
    let hits = portable.hits.map(|part| wire::HitBodyPart::new(part.last_hit.0, part.current, part.target));
    Ok(wire::Portable::new(portable.seed, portable.right_leg_is_supporting, selector, hits))
}

/// Writes a portable object as the game does.
pub(crate) fn encode(portable: &Portable, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    view(portable)?.write(out)?;
    Ok(())
}

// What each of these says of a world, for its number (`crate::told`).

crate::told::a_set!(SprintWay, Way);

impl crate::told::Tells for SprintStep {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            SprintStep::Prepare { wait, time_scale, prepare_ended } => {
                to.byte(0);
                crate::told::Tells::tell(wait, to);
                crate::told::Tells::tell(time_scale, to);
                crate::told::Tells::tell(prepare_ended, to);
            }
            SprintStep::Start { wait, preface_ended, jump_ended } => {
                to.byte(1);
                crate::told::Tells::tell(wait, to);
                crate::told::Tells::tell(preface_ended, to);
                crate::told::Tells::tell(jump_ended, to);
            }
            SprintStep::Landing { wait, landing_ended } => {
                to.byte(2);
                crate::told::Tells::tell(wait, to);
                crate::told::Tells::tell(landing_ended, to);
            }
        }
    }
}

impl crate::told::Tells for ShortStep {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            ShortStep::Start { wait, animation_ended } => {
                to.byte(0);
                crate::told::Tells::tell(wait, to);
                crate::told::Tells::tell(animation_ended, to);
            }
            ShortStep::Landing { wait } => {
                to.byte(1);
                crate::told::Tells::tell(wait, to);
            }
        }
    }
}

impl crate::told::Tells for ShortJump {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            ShortJump::OnSite => to.byte(0),
            ShortJump::FromSite { way, on_site_weight } => {
                to.byte(1);
                crate::told::Tells::tell(way, to);
                crate::told::Tells::tell(on_site_weight, to);
            }
        }
    }
}

impl crate::told::Tells for Jump {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Jump::Sprint { way, from_right_leg, step } => {
                to.byte(0);
                crate::told::Tells::tell(way, to);
                crate::told::Tells::tell(from_right_leg, to);
                crate::told::Tells::tell(step, to);
            }
            Jump::Short { jump, from_right_leg, step } => {
                to.byte(1);
                crate::told::Tells::tell(jump, to);
                crate::told::Tells::tell(from_right_leg, to);
                crate::told::Tells::tell(step, to);
            }
        }
    }
}

impl crate::told::Tells for Selector {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Selector::StandOnSite => to.byte(0),
            Selector::StandRun => to.byte(1),
            Selector::StandSprint => to.byte(2),
            Selector::StandJump(v0) => {
                to.byte(3);
                crate::told::Tells::tell(v0, to);
            }
            Selector::CrouchOnSite => to.byte(4),
            Selector::CrouchWalk => to.byte(5),
            Selector::Dead { ready_to_be_deactivated, animation } => {
                to.byte(6);
                crate::told::Tells::tell(ready_to_be_deactivated, to);
                crate::told::Tells::tell(animation, to);
            }
        }
    }
}

impl crate::told::Tells for Portable {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.seed, to);
        crate::told::Tells::tell(&self.selector, to);
        crate::told::Tells::tell(&self.hits, to);
        crate::told::Tells::tell(&self.right_leg_is_supporting, to);
    }
}
