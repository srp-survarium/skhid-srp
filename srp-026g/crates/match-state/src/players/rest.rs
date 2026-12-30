//! What a player's state has after its items: the body (where it is, how it moves and stands),
//! the damage model, and what the patches save behind them (`srp_validate::world::AfterItems`).
//!
//! | kind | most | columns (row bytes, alignment) | read by |
//! |---|---|---|---|
//! | body | 20 (a place) | hot `position` 12/4, `motion` 24/4, `contact` 24/4, `stance` 8/1, `pace` 12/4 | the player's step, every hit test and zone (`position`) |
//! | damage model | 20 (a place) | hot `guard` 20/4 | the body's step, a hit |
//! | spotting | 20 (a place) | hot `spotting` 8/4 | the player's step counts both down |
//! | the rest of a place | 20 | cold `life` 8/4, `using` 36/4, `carry` 40/4, `sights` 20/4, `spring` 8/4, `turn` 44/4 | a use, the carry's and the sights' own steps, the pose |
//! | body part | 20 a place | hot `pool` 12/4 | the body's step (health back), a hit, the pace (the legs' modifier) |
//! | affect | 640 in all | cold `affect` 8/4 | the body's step, when one is due |
//! | hit a part sums | 2,048 in all | cold `hit` 12/4 | a hit |
//! | recent hit | 512 in all | hot `hit` 12/4 | the stagger, every step |
//! | turn sample | 1,024 in all | cold `turn` 12/4 | the pose and a bullet's crossing, within the last step |
//!
//! Where the bounds come from:
//! - body parts: the entries of the game's `human_hit_params` (`damage_model.md`, "The 20
//!   parts"), which a match's context counts (`Inventory::body_parts`). A match whose data has
//!   more is [`Full`](crate::column::Full).
//! - affects, the hits a part sums, recent hits and turn samples: the format bounds each by a
//!   place (8 affects a part, an inline buffer the game's reader asserts past, 0x32B039; 64 hits
//!   a part, 0x32B5C9; a recent hit and a summed hit are 8 bytes of a state's 0x1000,
//!   `world_frame::PLAYER_STATE_CAP`; a turn sample a millisecond of `turn::HISTORY_MS`), far
//!   over what a place ever has: counted over the 49,583 states of 5,144 recorded worlds, a
//!   place has at most 7 affects, 30 summed hits, 6 recent hits and 8 turn samples, on average
//!   0.1, 0.6, 0.1 and 2.7. So the places share one table of each kind, each row with its
//!   place: 32 affects, 100 summed hits, 25 recent hits and 51 turn samples for each of twenty
//!   places, over three times the most seen for every place at once. A world with more is
//!   [`Full`](crate::column::Full), not read short. Room for the format's own bounds in every
//!   place would be 13,320 bytes a place, 266 KB a world.
//!
//! A place's affects and hits lie in those tables with its other rows of the kind, every row
//! with its place and its part: a part's are those of its rows, in the table's order (a hit
//! the oldest first), so a new one is pushed at the end. A list of 8 affects and one of 64 hits
//! in each part's own row would be 68 and 516 bytes a part copied at every keep, used or not
//! (11,680 bytes a place); here a keep copies the ones there are.
//!
//! A living player's state has its controller and a dead one's has none: `stance.controlled`
//! says which, and the controller's columns are empty without it ([`State::controller`] and
//! [`State::set_controller`] are the way in that keeps them so).

use artefact_carry::carry::Carry;
use engine_math::{GameTime, Vec3};
use srp_validate::world as wire;
use srp_validate::world::turn::FootStart;
use srp_validate::world::{ItemsAndRest, PlayerState};
use srp_validate::writer::Writer;

use crate::bounds::PLACES;
use crate::column::Each;
use crate::error::{DecodeFault, EncodeFault};
use crate::id::Place;
use crate::units::Moment;
use crate::{fixed, group, index, row, state_row, table};

/// The parts of a body: the game data's `human_hit_params` has 20.
pub const MAX_PARTS: usize = 20;
/// The affects, the hits the parts sum, the recent hits and the turn samples of every place
/// together (the module's doc): 32, 100, 25 and 51 a place for twenty places.
pub const MAX_AFFECTS: usize = 640;
pub const MAX_PART_HITS: usize = 2048;
pub const MAX_RECENT_HITS: usize = 512;
pub const MAX_TURNS: usize = 1024;

index! {
    /// A part of a body: its rank in the game's hit params.
    pub struct PartIx(u8) < MAX_PARTS;
    pub struct AffectIx(u16) < MAX_AFFECTS;
    pub struct PartHitIx(u16) < MAX_PART_HITS;
    pub struct RecentHitIx(u16) < MAX_RECENT_HITS;
    pub struct TurnIx(u16) < MAX_TURNS;
}

/// `jump_type_enum`: the jump a player is in, by its wire byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum JumpKind {
    NoJump,
    OnSite,
    SprintFwd,
    SprintFwdRight,
    SprintFwdLeft,
    FromSiteFwd,
    FromSiteFwdRight,
    FromSiteRight,
    FromSiteBackRight,
    FromSiteBack,
    FromSiteBackLeft,
    FromSiteLeft,
    FromSiteFwdLeft,
}

impl JumpKind {
    const ALL: [JumpKind; 13] = [
        JumpKind::NoJump,
        JumpKind::OnSite,
        JumpKind::SprintFwd,
        JumpKind::SprintFwdRight,
        JumpKind::SprintFwdLeft,
        JumpKind::FromSiteFwd,
        JumpKind::FromSiteFwdRight,
        JumpKind::FromSiteRight,
        JumpKind::FromSiteBackRight,
        JumpKind::FromSiteBack,
        JumpKind::FromSiteBackLeft,
        JumpKind::FromSiteLeft,
        JumpKind::FromSiteFwdLeft,
    ];
}

/// `hit_affects_type_enum`: what is wrong with a wounded part, by its wire byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Affect {
    Death,
    Bleeding,
    Concussion,
    HandDamage,
    LegDamage,
    CriticalPoisoning,
    Poisoning,
    RadiationSickness,
    Blindness,
}

impl Affect {
    const ALL: [Affect; 9] = [
        Affect::Death,
        Affect::Bleeding,
        Affect::Concussion,
        Affect::HandDamage,
        Affect::LegDamage,
        Affect::CriticalPoisoning,
        Affect::Poisoning,
        Affect::RadiationSickness,
        Affect::Blindness,
    ];
}

row! {
    /// How the body moves besides its walk: what the controller's step carries over.
    pub struct Motion[size 24, align 4] {
        pub fall_and_slide_velocity: Vec3 = Vec3::ZERO,
        pub ceiling_slide_velocity: Vec3 = Vec3::ZERO,
    }

    /// What the body touches.
    pub struct Contact[size 24, align 4] {
        pub ground_normal: Vec3 = Vec3::ZERO,
        pub ceiling_normal: Vec3 = Vec3::ZERO,
    }

    /// How the body stands. Without `controlled` (a dead player's state has no controller) the
    /// other flags and the controller's other columns are empty.
    pub struct Stance[size 8, align 1] {
        pub controlled: bool = false,
        pub jumping: bool = false,
        pub input_crouch: bool = false,
        pub logic_crouch: bool = false,
        pub capsule_crouch: bool = false,
        pub can_stand: bool = false,
        pub colliding_with_player: bool = false,
        pub sprinting: bool = false,
    }

    /// How fast it goes.
    pub struct Pace[size 12, align 4] {
        /// `m_linear_horizontal_speed`: the last step's move over its time.
        pub speed: f32 = 0.0,
        /// `m_stagger_speed_modifier`.
        pub stagger: f32 = 0.0,
        pub jump: JumpKind = JumpKind::NoJump,
        pub spare: [u8; 3] = [0; 3],
    }

    /// The damage model's own state, and its protector's.
    pub struct Guard[size 20, align 4] {
        /// The protector's `m_last_hit_time_ms`.
        pub last_hit: GameTime = GameTime(0),
        pub last_tick: Option<Moment> = None,
        /// `m_invulnerability_time_in_ms`: the spawn protection.
        pub invulnerable: Option<Moment> = None,
        /// `m_invulnerability_attenuation`: the fade after it, ms.
        pub attenuation_ms: u32 = 0,
        pub second_chance: bool = false,
        pub spare: [u8; 3] = [0; 3],
    }

    /// The time left of being shown to the enemy, and to the next try.
    pub struct Spotting[size 8, align 4] {
        pub left_ms: u32 = 0,
        pub try_left_ms: u32 = 0,
    }

    pub struct Life[size 8, align 4] {
        /// `m_inserted_time_in_ms`: `None` before the player is in the world.
        pub inserted: Option<Moment> = None,
        pub respawn_disabled: bool = false,
        pub spare: [u8; 3] = [0; 3],
    }

    /// A usable object in use (`usable_object_user_data`).
    pub struct Using[size 32, align 4] {
        pub started: GameTime = GameTime(0),
        pub head_offset: Vec3 = Vec3::ZERO,
        pub use_point: Vec3 = Vec3::ZERO,
        pub progress: f32 = 0.0,
    }

    /// Where the feet started from (the turn record's): each boot's yaw, lift and the
    /// stance midpoint's offset, left then right.
    pub struct Feet[size 36, align 4] {
        pub at: GameTime = GameTime(0),
        pub yaw: [f32; 2] = [0.0; 2],
        pub lift: [f32; 2] = [0.0; 2],
        pub offset: [[f32; 2]; 2] = [[0.0; 2]; 2],
    }

    /// A part of the body.
    pub struct Pool[size 12, align 4] {
        pub health: f32 = 0.0,
        /// `m_movement_speed_modifier`.
        pub speed_modifier: f32 = 0.0,
        pub last_hit: GameTime = GameTime(0),
    }

    /// What is wrong with a part, and until when.
    pub struct Affected[size 8, align 4] {
        pub ends: GameTime = GameTime(0),
        pub kind: Affect = Affect::Death,
        pub place: Place = Place::FIRST,
        pub part: PartIx = PartIx::FIRST,
        pub spare: u8 = 0,
    }

    /// A hit a part sums: what it did there so far.
    pub struct PartHit[size 12, align 4] {
        pub hit_id: u32 = 0,
        pub damage: f32 = 0.0,
        pub place: Place = Place::FIRST,
        pub part: PartIx = PartIx::FIRST,
        pub spare: [u8; 2] = [0; 2],
    }

    /// A hit that slows the player for half a second.
    pub struct RecentHit[size 12, align 4] {
        pub at: GameTime = GameTime(0),
        pub stopping_speed: f32 = 0.0,
        pub place: Place = Place::FIRST,
        pub spare: [u8; 3] = [0; 3],
    }

    /// The yaw a turn still needs at a millisecond of the last step.
    pub struct Turn[size 12, align 4] {
        pub at: GameTime = GameTime(0),
        pub yaw: f32 = 0.0,
        pub place: Place = Place::FIRST,
        pub spare: [u8; 3] = [0; 3],
    }
}

/// The turn record's own state: the time its samples count back from, and the feet's start
/// while the stance settles. A state without the record has no sample either.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnHead {
    pub time: GameTime,
    pub feet: Option<Feet>,
}

/// The shared Spring movement the player's animation last sampled: never below zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringMovement(pub f32);

state_row! {
    JumpKind[size 1, align 1] = JumpKind::NoJump;
    Affect[size 1, align 1] = Affect::Death;
    Option<Using>[size 36, align 4] = None;
    Carry[size 40, align 4] = Carry::NEW;
    Option<second_sight::Record>[size 20, align 4] = None;
    Option<SpringMovement>[size 8, align 4] = None;
    Option<TurnHead>[size 44, align 4] = None;
}

fixed! {
    /// A place's body and what goes with it, one row a place in each column.
    pub struct Bodies[Place; PLACES] {
        /// `m_last_pos`: where the body is.
        hot position: Vec3,
        hot motion: Motion,
        hot contact: Contact,
        hot stance: Stance,
        hot pace: Pace,
        hot guard: Guard,
        hot spotting: Spotting,
        cold life: Life,
        cold using: Option<Using>,
        /// Patch 78's carry.
        cold carry: Carry,
        /// Patch 206's second sights; `None` in a state that keeps none.
        cold sights: Option<second_sight::Record>,
        cold spring: Option<SpringMovement>,
        cold turn: Option<TurnHead>,
    }
}

table! {
    pub struct Parts[PartIx; MAX_PARTS] of Part {
        hot pool: Pool,
    }

    pub struct Affects[AffectIx; MAX_AFFECTS] of PartAffect {
        cold affect: Affected,
    }

    pub struct PartHits[PartHitIx; MAX_PART_HITS] of SummedHit {
        cold hit: PartHit,
    }

    pub struct RecentHits[RecentHitIx; MAX_RECENT_HITS] of Recent {
        hot hit: RecentHit,
    }

    pub struct Turns[TurnIx; MAX_TURNS] of TurnSample {
        cold turn: Turn,
    }
}

group! {
    pub struct State {
        pub bodies: Bodies = Bodies::EMPTY,
        /// Each place's body parts, in the order of the game's hit params.
        pub parts: Each<Place, Parts, PLACES> = Each::of([Parts::EMPTY; PLACES]),
        /// The parts' affects, of every place: a part's are its rows, in order.
        pub affects: Affects = Affects::EMPTY,
        /// The hits the parts sum, of every place: a part's are its rows, the oldest first.
        pub part_hits: PartHits = PartHits::EMPTY,
        /// Every place's recent hits: a place's are its rows, in order.
        pub recent_hits: RecentHits = RecentHits::EMPTY,
        /// The turn records' samples: a place's are its rows, the oldest first.
        pub turns: Turns = Turns::EMPTY,
    }
}

impl State {
    /// Takes out what the shared tables hold of `place`: its affects, its hits and its turn
    /// samples. The others keep their order.
    pub fn forget_lists(&mut self, place: Place) {
        for id in self.affects.ids().rev() {
            if self.affects.affect[id].place == place {
                self.affects.remove(id);
            }
        }
        for id in self.part_hits.ids().rev() {
            if self.part_hits.hit[id].place == place {
                self.part_hits.remove(id);
            }
        }
        for id in self.recent_hits.ids().rev() {
            if self.recent_hits.hit[id].place == place {
                self.recent_hits.remove(id);
            }
        }
        for id in self.turns.ids().rev() {
            if self.turns.turn[id].place == place {
                self.turns.remove(id);
            }
        }
    }
}

/// The character controller of a living player, whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controller {
    pub position: Vec3,
    pub motion: Motion,
    pub contact: Contact,
    pub jumping: bool,
    pub input_crouch: bool,
    pub logic_crouch: bool,
    pub capsule_crouch: bool,
    pub can_stand: bool,
    pub colliding_with_player: bool,
    pub sprinting: bool,
}

impl State {
    /// The controller of the player at `place`; `None` for a dead one.
    pub fn controller(&self, place: Place) -> Option<Controller> {
        let stance = self.bodies.stance[place];
        stance.controlled.then(|| Controller {
            position: self.bodies.position[place],
            motion: self.bodies.motion[place],
            contact: self.bodies.contact[place],
            jumping: stance.jumping,
            input_crouch: stance.input_crouch,
            logic_crouch: stance.logic_crouch,
            capsule_crouch: stance.capsule_crouch,
            can_stand: stance.can_stand,
            colliding_with_player: stance.colliding_with_player,
            sprinting: stance.sprinting,
        })
    }

    /// Gives the player at `place` this controller, or none: its columns are empty then.
    pub fn set_controller(&mut self, place: Place, controller: Option<Controller>) {
        use crate::column::Row;
        let (position, motion, contact, stance) = match controller {
            Some(controller) => (
                controller.position,
                controller.motion,
                controller.contact,
                Stance {
                    controlled: true,
                    jumping: controller.jumping,
                    input_crouch: controller.input_crouch,
                    logic_crouch: controller.logic_crouch,
                    capsule_crouch: controller.capsule_crouch,
                    can_stand: controller.can_stand,
                    colliding_with_player: controller.colliding_with_player,
                    sprinting: controller.sprinting,
                },
            ),
            None => (Vec3::ZERO, Motion::EMPTY, Contact::EMPTY, Stance::EMPTY),
        };
        self.bodies.position[place] = position;
        self.bodies.motion[place] = motion;
        self.bodies.contact[place] = contact;
        self.bodies.stance[place] = stance;
    }
}

fn vec3(floats: [srp_validate::Finite; 3]) -> Vec3 {
    Vec3::from_array(floats.map(srp_validate::Finite::get))
}

pub(crate) fn decode(
    place: Place,
    _state: &PlayerState<'_>,
    rest: &ItemsAndRest<'_, '_>,
    into: &mut State,
) -> Result<(), DecodeFault> {
    let after = rest.rest();
    let jump = JumpKind::ALL
        .get(usize::from(wire::after_items_jump_byte(after.jump_type())))
        .ok_or(DecodeFault::Unchecked)?;
    into.bodies.pace[place] = Pace {
        speed: after.linear_horizontal_speed().get(),
        stagger: after.stagger_speed_modifier().get(),
        jump: *jump,
        spare: [0; 3],
    };
    let model = after.damage_model();
    into.bodies.guard[place] = Guard {
        last_hit: GameTime(model.last_hit_time_ms()),
        last_tick: model.last_tick_time_ms().and_then(Moment::of_wire),
        invulnerable: model.invulnerability_time_ms().and_then(Moment::of_wire),
        attenuation_ms: model.invulnerability_attenuation(),
        second_chance: model.have_second_chance(),
        spare: [0; 3],
    };
    into.forget_lists(place);
    let parts = &mut into.parts[place];
    parts.clear();
    for part in model.body_parts() {
        let id = parts.push(Part {
            pool: Pool {
                health: part.health().get(),
                speed_modifier: part.movement_speed_modifier().get(),
                last_hit: GameTime(part.last_hit_time_ms()),
            },
        })?;
        for affect in part.affects().iter() {
            let kind = Affect::ALL.get(usize::from(affect.kind().byte())).ok_or(DecodeFault::Unchecked)?;
            into.affects.push(PartAffect {
                affect: Affected { ends: GameTime(affect.end_time_ms()), kind: *kind, place, part: id, spare: 0 },
            })?;
        }
        for hit in part.hits() {
            into.part_hits.push(SummedHit {
                hit: PartHit { hit_id: hit.hit_id(), damage: hit.damage().get(), place, part: id, spare: [0; 2] },
            })?;
        }
    }
    if parts.len() != model.body_part_count() {
        return Err(DecodeFault::Unchecked);
    }
    into.bodies.using[place] = after.usable().map(|usable| Using {
        started: GameTime(usable.start_using_time_ms()),
        head_offset: vec3(usable.head_offset()),
        use_point: vec3(usable.use_point()),
        progress: usable.current_progress().get(),
    });
    into.bodies.life[place] = Life {
        inserted: after.inserted_time_ms().and_then(Moment::of_wire),
        respawn_disabled: after.respawn_disabled(),
        spare: [0; 3],
    };
    into.set_controller(
        place,
        after.controller().map(|controller| Controller {
            position: vec3(controller.last_pos()),
            motion: Motion {
                fall_and_slide_velocity: vec3(controller.fall_and_slide_velocity()),
                ceiling_slide_velocity: vec3(controller.blocking_ceiling_slide_velocity()),
            },
            contact: Contact {
                ground_normal: vec3(controller.supporting_surface_normal()),
                ceiling_normal: vec3(controller.blocking_ceiling_normal()),
            },
            jumping: controller.jumping(),
            input_crouch: controller.input_is_in_crouch(),
            logic_crouch: controller.logic_is_in_crouch(),
            capsule_crouch: controller.capsule_is_in_crouch(),
            can_stand: controller.can_stand(),
            colliding_with_player: controller.colliding_with_player(),
            sprinting: controller.is_sprinting(),
        }),
    );
    into.bodies.spotting[place] =
        Spotting { left_ms: after.spotted_time_left_ms(), try_left_ms: after.time_left_to_try_spot_ms() };
    for hit in after.recent_hits() {
        into.recent_hits.push(Recent {
            hit: RecentHit {
                at: GameTime(hit.timestamp_ms()),
                stopping_speed: hit.stopping_speed().get(),
                place,
                spare: [0; 3],
            },
        })?;
    }
    let turn = after.turn().map(|record| (record, record.feet()));
    if let Some((record, _)) = turn {
        for (at, yaw) in record.samples() {
            into.turns.push(TurnSample { turn: Turn { at: GameTime(at), yaw, place, spare: [0; 3] } })?;
        }
    }
    into.bodies.turn[place] = turn.map(|(record, feet)| TurnHead {
        time: GameTime(record.time()),
        feet: feet.map(|(at, start)| Feet { at: GameTime(at), yaw: start.yaw, lift: start.lift, offset: start.offset }),
    });
    // The format's check takes any snapshot of the carry's version; the carry's own reader
    // takes only what its writer makes.
    into.bodies.carry[place] = Carry::restore(*after.carry()).ok_or(DecodeFault::Unchecked)?;
    into.bodies.sights[place] = after.sights();
    into.bodies.spring[place] = after.shared_spring().map(|spring| SpringMovement(spring.value()));
    Ok(())
}

pub(crate) fn encode(from: &State, place: Place, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let bodies = &from.bodies;
    let parts = &from.parts[place];
    let pace = bodies.pace[place];
    let guard = bodies.guard[place];
    let life = bodies.life[place];
    let spotting = bodies.spotting[place];
    let body_parts = parts.ids().map(|part| {
        let pool = parts.pool[part];
        wire::BodyPartFields {
            health: pool.health,
            last_hit_time_ms: pool.last_hit.0,
            affects: from
                .affects
                .ids()
                .map(|id| from.affects.affect[id])
                .filter(move |affect| affect.place == place && affect.part == part)
                // An affect's kind is one of the wire's nine: its byte is the wire's own.
                .filter_map(|affect| Some((wire::AffectKind::of(affect.kind as u8)?, affect.ends.0))),
            hits: from
                .part_hits
                .ids()
                .map(|id| from.part_hits.hit[id])
                .filter(move |hit| hit.place == place && hit.part == part)
                .map(|hit| (hit.hit_id, hit.damage)),
            movement_speed_modifier: pool.speed_modifier,
        }
    });
    let shared_spring = match bodies.spring[place] {
        Some(SpringMovement(value)) => Some(
            wire::SharedSpringMovement::from_value(value)
                .ok_or(EncodeFault::Unsayable("a shared Spring movement below zero or no number"))?,
        ),
        None => None,
    };
    wire::AfterItemsFields {
        jump_type: wire::JumpType::of(pace.jump as u8).ok_or(EncodeFault::Unsayable("a jump the wire has not"))?,
        linear_horizontal_speed: pace.speed,
        have_second_chance: guard.second_chance,
        last_hit_time_ms: guard.last_hit.0,
        last_tick_time_ms: guard.last_tick.map(Moment::ms),
        invulnerability_time_ms: guard.invulnerable.map(Moment::ms),
        invulnerability_attenuation: guard.attenuation_ms,
        body_parts,
        usable: bodies.using[place].map(|using| wire::UsableFields {
            start_using_time_ms: using.started.0,
            head_offset: using.head_offset.to_array(),
            use_point: using.use_point.to_array(),
            current_progress: using.progress,
        }),
        inserted_time_ms: life.inserted.map(Moment::ms),
        controller: from.controller(place).map(|controller| wire::ControllerFields {
            last_pos: controller.position.to_array(),
            jumping: controller.jumping,
            input_is_in_crouch: controller.input_crouch,
            logic_is_in_crouch: controller.logic_crouch,
            capsule_is_in_crouch: controller.capsule_crouch,
            can_stand: controller.can_stand,
            colliding_with_player: controller.colliding_with_player,
            fall_and_slide_velocity: controller.motion.fall_and_slide_velocity.to_array(),
            supporting_surface_normal: controller.contact.ground_normal.to_array(),
            blocking_ceiling_normal: controller.contact.ceiling_normal.to_array(),
            blocking_ceiling_slide_velocity: controller.motion.ceiling_slide_velocity.to_array(),
            is_sprinting: controller.sprinting,
        }),
        spotted_time_left_ms: spotting.left_ms,
        time_left_to_try_spot_ms: spotting.try_left_ms,
        stagger_speed_modifier: pace.stagger,
        recent_hits: from
            .recent_hits
            .ids()
            .map(|id| from.recent_hits.hit[id])
            .filter(|hit| hit.place == place)
            .map(|hit| (hit.at.0, hit.stopping_speed)),
        respawn_disabled: life.respawn_disabled,
        turn: bodies.turn[place].map(|head| wire::TurnFields {
            time: head.time.0,
            samples: from
                .turns
                .ids()
                .map(|id| from.turns.turn[id])
                .filter(|turn| turn.place == place)
                .map(|turn| (turn.at.0, turn.yaw)),
            feet: head.feet.map(|feet| (feet.at.0, FootStart { yaw: feet.yaw, lift: feet.lift, offset: feet.offset })),
        }),
        carry: bodies.carry[place].snapshot(),
        sights: bodies.sights[place],
        shared_spring,
    }
    .write(out)
    .map_err(|fault| match fault {
        wire::AfterItemsFault::NoRoom(short) => EncodeFault::NoRoom(short),
        wire::AfterItemsFault::TooMany { what, .. } => EncodeFault::Unsayable(what),
        wire::AfterItemsFault::Turn => EncodeFault::Unsayable("a turn record its reader does not take back"),
    })
}
