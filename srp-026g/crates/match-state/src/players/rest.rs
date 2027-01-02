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
//! | affect | 3,200 in all | `of` 2/1, cold `affect` 8/4 | the body's step, when one is due |
//! | hit a part sums | 2,048 in all | `of` 2/1, cold `hit` 8/4 | a hit |
//! | recent hit | 512 in all | `of` 1/1, hot `hit` 8/4 | the stagger, every step |
//! | turn sample | 4,500 in all | `of` 1/1, cold `turn` 8/4 | the pose and a bullet's crossing, within the last step |
//!
//! WHERE THE BOUNDS COME FROM
//!
//! - **Body parts, 20 a place**: the entries of the game's `human_hit_params`
//!   (`damage_model.md`, "The 20 parts"), which a match's context counts
//!   (`Inventory::body_parts`). A match whose data has more is [`Full`](crate::column::Full).
//! - **Affects, 8 a part** ([`PART_AFFECTS`]): the game's own room, a `fixed_vector` of 8 in a
//!   part (its reader stops a world with more, `cmp cl, 8` at 0x32B039), and it adds one kind
//!   to a part once. So 160 a place and 3,200 a world, which is the table: it cannot be full.
//! - **Hits a part sums, 64 a part** ([`PART_HITS`]): the game's own room (200h bytes of 8; at
//!   0x32A1A0..0x32A1DC a 65th moves every hit one down over the oldest and stands last; the
//!   reader's bound at 0x32B5C9). A part's list is emptied whenever its health comes back
//!   (the part's tick once the delay after its last hit is over), so it holds the hits of one
//!   exchange. At the game's bound that is 25,600 rows a world (307 KB); a player's state is
//!   0x1000 bytes on the wire at most (`world_frame::PLAYER_STATE_CAP`) and a hit takes 8 of
//!   them, so no world says more than 511 a place. The recorded worlds have 30 a place at
//!   most (49,583 states of 5,144 worlds), 0.6 on average. The places share a pool of 2,048,
//!   100 for each of twenty; [`State::sum_hit`] holds a part to its 64 and says
//!   [`Full`](crate::column::Full) when the pool is.
//! - **Recent hits**: the game has no bound, a `std::vector` that grows (`remember_hit`
//!   0x2DC0F0, the player's +2E8h); every pace tick drops those older than the stagger lasts
//!   (0.5 s). The wire's 511 a place holds here too; the recorded most is 6 a place. A pool
//!   of 512.
//! - **Turn samples, 225 a place** ([`PLACE_TURNS`]): `turn::HISTORY_MS`, the patch's own
//!   buffer of a sample a millisecond, and its reader refuses a longer record. So 4,500 a
//!   world, which is the table: it cannot be full.
//!
//! A place's affects, hits and turn samples lie in tables all places share, each row with its
//! owner (`of`: the place and the part, or the place): an owner's rows stand together, in the
//! order they came (a hit the oldest first), and the owners in rising order, so a part's
//! affects are one stretch of the table, found by two binary searches, and so are a place's.
//! A list of 8 affects and one of 64 hits in each part's own row would be 68 and 516 bytes a
//! part copied at every keep, used or not (11,680 bytes a place); here a keep copies the ones
//! there are.
//!
//! WHAT CHANGES WHICH ROWS THERE ARE
//!
//! | what happens | operation | what holds after it |
//! |---|---|---|
//! | a place is given its body's parts (a match's hit params) | [`State::set_parts`] | as many parts as the params have, in their order |
//! | something goes wrong with a part (`begin_affects`) | [`State::begin_affect`] | a part's affects together, in the order they began, 8 at most |
//! | an affect's time is over, or it is cured (`end_affects`) | `affects.remove`, `affects.retain` | the others keep their order |
//! | a hit is summed on a part (`Hits::count`) | [`State::sum_hit`] | a part's hits together, the oldest first, 64 at most: the oldest goes for a 65th |
//! | a part's health comes back (`Part::regenerate`) | [`State::forget_hits`] | the part sums no hit |
//! | a hit slows a player (`slow`); the stagger's tick keeps those still felt | `recent_hits.add`, `recent_hits.retain` | a place's hits together, in the order they came |
//! | a turn is sampled (`History::record`): the samples after its time and the expired ones go, then it is the newest | `turns.remove_all`, [`State::sample_turn`] | a place's samples together, the oldest first, 225 at most |
//! | a new life (`Born::equip`) | [`State::new_life`] | no affect, no summed hit and no recent hit of the place |
//! | a place leaves | [`State::leave`] | nothing of it is left |
//!
//! A living player's state has its controller and a dead one's has none: `stance.controlled`
//! says which, and the controller's columns are empty without it ([`State::controller`] and
//! [`State::set_controller`] are the way in that keeps them so).

use artefact_carry::carry::Carry;
use engine_math::{GameTime, Vec3};
pub use game_core::body::Affect;
pub use game_core::posture::Leap;
use srp_validate::world as wire;
use srp_validate::world::turn::{FootStart, HISTORY_MS};
use srp_validate::world::{ItemsAndRest, PlayerState};
use srp_validate::writer::Writer;

use crate::bounds::PLACES;
use crate::column::{Each, Full, Range};
use crate::error::{DecodeFault, EncodeFault, Refused};
use crate::id::Place;
use crate::units::Moment;
use crate::{fixed, group, grouped, index, row, state_row, table};

/// The parts of a body: the game data's `human_hit_params` has 20.
pub const MAX_PARTS: usize = 20;
/// The affects a part has at most: the game's own room (the module's doc).
pub const PART_AFFECTS: usize = 8;
/// The hits a part sums at most: the game's own room, whose oldest goes for one more.
pub const PART_HITS: usize = 64;
/// The turn samples a place has at most: one a millisecond of the record's reach.
pub const PLACE_TURNS: usize = HISTORY_MS as usize;
/// The affects of every part of every place: the table cannot be full.
pub const MAX_AFFECTS: usize = PLACES * MAX_PARTS * PART_AFFECTS;
/// The hits the parts sum and the recent hits of every place together: a pool each (the
/// module's doc).
pub const MAX_PART_HITS: usize = 2048;
pub const MAX_RECENT_HITS: usize = 512;
/// The turn samples of every place: the table cannot be full.
pub const MAX_TURNS: usize = PLACES * PLACE_TURNS;

index! {
    /// A part of a body: its rank in the game's hit params.
    pub struct PartIx(u8) < MAX_PARTS;
    pub struct AffectIx(u16) < MAX_AFFECTS;
    pub struct PartHitIx(u16) < MAX_PART_HITS;
    pub struct RecentHitIx(u16) < MAX_RECENT_HITS;
    pub struct TurnIx(u16) < MAX_TURNS;
}

row! {
    /// A part of a place's body: whose an affect or a summed hit is.
    pub struct PartOf[size 2, align 1] {
        pub place: Place = Place::FIRST,
        pub part: PartIx = PartIx::FIRST,
    }
}

impl Eq for PartOf {}

impl PartialOrd for PartOf {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PartOf {
    /// By place, then by part: the wire's order.
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        (self.place, self.part).cmp(&(other.place, other.part))
    }
}

impl PartOf {
    /// The first and the last part a place can have: what its rows lie between.
    pub fn all_of(place: Place) -> (PartOf, PartOf) {
        let last = PartIx::all().next_back().unwrap_or(PartIx::FIRST);
        (
            PartOf {
                place,
                part: PartIx::FIRST,
            },
            PartOf { place, part: last },
        )
    }
}

/// The jump a player is in (`jump_type_enum`): `None` is the wire's no jump, a [`Leap`] is its
/// own wire byte.
pub type Jump = Option<Leap>;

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
        pub jump: Jump = None,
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
        pub spare: [u8; 3] = [0; 3],
    }

    /// A hit a part sums: what it did there so far.
    pub struct PartHit[size 8, align 4] {
        pub hit_id: u32 = 0,
        pub damage: f32 = 0.0,
    }

    /// A hit that slows the player for half a second.
    pub struct RecentHit[size 8, align 4] {
        pub at: GameTime = GameTime(0),
        pub stopping_speed: f32 = 0.0,
    }

    /// The yaw a turn still needs at a millisecond of the last step.
    pub struct Turn[size 8, align 4] {
        pub at: GameTime = GameTime(0),
        pub yaw: f32 = 0.0,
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
    Leap[size 1, align 1] = Leap::Up;
    Jump[size 1, align 1] = None;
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
    /// A place's body parts, in the order of the game's hit params: as many as the params
    /// have, from [`State::set_parts`] on.
    pub struct Parts[PartIx; MAX_PARTS] of Part with nothing {
        hot pool: Pool,
    }
}

grouped! {
    /// The parts' affects, of every place: a part's are its rows, in the order they began.
    pub struct Affects[AffectIx; MAX_AFFECTS] of PartAffect by of: PartOf {
        cold affect: Affected,
    }

    /// The hits the parts sum, of every place: a part's are its rows, the oldest first.
    pub struct PartHits[PartHitIx; MAX_PART_HITS] of SummedHit by of: PartOf {
        cold hit: PartHit,
    }

    /// Every place's recent hits: a place's are its rows, in the order they came.
    pub struct RecentHits[RecentHitIx; MAX_RECENT_HITS] of Recent by of: Place {
        hot hit: RecentHit,
    }

    /// The turn records' samples: a place's are its rows, the oldest first.
    pub struct Turns[TurnIx; MAX_TURNS] of TurnSample by of: Place {
        cold turn: Turn,
    }
}

group! {
    pub struct State {
        pub bodies: Bodies = Bodies::EMPTY,
        /// Each place's body parts, in the order of the game's hit params.
        pub parts: Each<Place, Parts, PLACES> = Each::of([Parts::EMPTY; PLACES]),
        pub affects: Affects = Affects::EMPTY,
        pub part_hits: PartHits = PartHits::EMPTY,
        pub recent_hits: RecentHits = RecentHits::EMPTY,
        pub turns: Turns = Turns::EMPTY,
    }
}

const NO_PART: Refused = Refused::Missing { table: "Parts" };

impl State {
    /// Gives `place` its body's parts, in the order of the match's hit params: what a place
    /// that comes has. Its affects and the hits its parts summed go.
    pub fn set_parts(&mut self, place: Place, pools: &[Pool]) -> Result<(), Full> {
        if pools.len() > MAX_PARTS {
            return Err(Full {
                table: "Parts",
                capacity: MAX_PARTS,
            });
        }
        self.new_life(place);
        let parts = &mut self.parts[place];
        parts.clear();
        for pool in pools {
            parts.put_in(usize::MAX, Part { pool: *pool })?;
        }
        Ok(())
    }

    fn part(&self, at: PartOf) -> Result<PartOf, Refused> {
        if at.part.index() < self.parts[at.place].len() {
            Ok(at)
        } else {
            Err(NO_PART)
        }
    }

    /// The affect of `kind` a part has, if it has one: the game gives a part one of a kind.
    pub fn affect_of(&self, at: PartOf, kind: Affect) -> Option<AffectIx> {
        self.affects
            .run(at)
            .ids()
            .find(|id| self.affects.affect[*id].kind == kind)
    }

    /// Something goes wrong with a part until `ends` (`begin_affects`): the affect is its
    /// newest. A part has room for [`PART_AFFECTS`], as the game's has, and says the part is
    /// full past them. Until `affects.remove` (its time is over, or it is cured).
    pub fn begin_affect(
        &mut self,
        at: PartOf,
        kind: Affect,
        ends: GameTime,
    ) -> Result<AffectIx, Refused> {
        let at = self.part(at)?;
        if self.affects.run(at).len() >= PART_AFFECTS {
            return Err(Refused::Full(Full {
                table: "a part's affects",
                capacity: PART_AFFECTS,
            }));
        }
        Ok(self.affects.add(PartAffect {
            of: at,
            affect: Affected {
                ends,
                kind,
                spare: [0; 3],
            },
        })?)
    }

    /// A part sums one more hit (`Hits::count`, for a hit whose id the part has not yet): its
    /// newest. A part sums [`PART_HITS`]; with that many its oldest goes. Says whether one
    /// went.
    pub fn sum_hit(&mut self, at: PartOf, hit: PartHit) -> Result<(PartHitIx, bool), Refused> {
        let at = self.part(at)?;
        Ok(self
            .part_hits
            .add_within(SummedHit { of: at, hit }, PART_HITS)?)
    }

    /// A part sums no hit any more: its health came back (`Part::regenerate`).
    pub fn forget_hits(&mut self, at: PartOf) {
        self.part_hits.remove_all(self.part_hits.run(at));
    }

    /// A place's turn is sampled (`History::record`): its newest sample. A place has
    /// [`PLACE_TURNS`] at most, a millisecond each of the record's reach; the rule takes the
    /// expired ones out first (`turns.remove_all`), and one more than that is refused.
    pub fn sample_turn(&mut self, place: Place, turn: Turn) -> Result<TurnIx, Refused> {
        if self.turns.run(place).len() >= PLACE_TURNS {
            return Err(Refused::Full(Full {
                table: "a place's turn samples",
                capacity: PLACE_TURNS,
            }));
        }
        Ok(self.turns.add(TurnSample { of: place, turn })?)
    }

    /// The affects of every part of `place`, and the hits its parts sum.
    pub fn lists_of(&self, place: Place) -> (Range<AffectIx>, Range<PartHitIx>) {
        let (first, last) = PartOf::all_of(place);
        (
            self.affects.between(first, last),
            self.part_hits.between(first, last),
        )
    }

    /// A new life (`Born::equip`, `Part::start`): nothing is wrong with any part of `place`,
    /// none sums a hit and no hit slows it.
    pub fn new_life(&mut self, place: Place) {
        let (affects, hits) = self.lists_of(place);
        self.affects.remove_all(affects);
        self.part_hits.remove_all(hits);
        self.recent_hits.remove_all(self.recent_hits.run(place));
    }

    /// Takes out what the shared tables hold of `place`: its affects, its hits and its turn
    /// samples. The others keep their order.
    pub fn forget_lists(&mut self, place: Place) {
        self.new_life(place);
        self.turns.remove_all(self.turns.run(place));
    }

    /// Takes everything of `place` away: a place that left.
    pub fn leave(&mut self, place: Place) {
        self.forget_lists(place);
        self.bodies.clear(place);
        self.parts[place].clear();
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
    // The wire's 0 is no jump, and its other bytes are the leaps' own numbers.
    let jump = match wire::after_items_jump_byte(after.jump_type()) {
        0 => None,
        leap => Some(Leap::at(leap).ok_or(DecodeFault::Unchecked)?),
    };
    into.bodies.pace[place] = Pace {
        speed: after.linear_horizontal_speed().get(),
        stagger: after.stagger_speed_modifier().get(),
        jump,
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
        let id = parts.put_in(
            usize::MAX,
            Part {
                pool: Pool {
                    health: part.health().get(),
                    speed_modifier: part.movement_speed_modifier().get(),
                    last_hit: GameTime(part.last_hit_time_ms()),
                },
            },
        )?;
        for affect in part.affects().iter() {
            let kind = Affect::at(u32::from(affect.kind().byte())).ok_or(DecodeFault::Unchecked)?;
            into.affects.add(PartAffect {
                of: PartOf { place, part: id },
                affect: Affected {
                    ends: GameTime(affect.end_time_ms()),
                    kind,
                    spare: [0; 3],
                },
            })?;
        }
        for hit in part.hits() {
            into.part_hits.add(SummedHit {
                of: PartOf { place, part: id },
                hit: PartHit {
                    hit_id: hit.hit_id(),
                    damage: hit.damage().get(),
                },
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
        into.recent_hits.add(Recent {
            of: place,
            hit: RecentHit {
                at: GameTime(hit.timestamp_ms()),
                stopping_speed: hit.stopping_speed().get(),
            },
        })?;
    }
    let turn = after.turn().map(|record| (record, record.feet()));
    if let Some((record, _)) = turn {
        for (at, yaw) in record.samples() {
            into.turns.add(TurnSample {
                of: place,
                turn: Turn {
                    at: GameTime(at),
                    yaw,
                },
            })?;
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
                .affect
                .live()
                .of(from.affects.run(PartOf { place, part }))
                .iter()
                // An affect's kind is one of the wire's nine: its byte is the wire's own.
                .filter_map(|affect| Some((wire::AffectKind::of(affect.kind as u8)?, affect.ends.0))),
            hits: from
                .part_hits
                .hit
                .live()
                .of(from.part_hits.run(PartOf { place, part }))
                .iter()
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
        jump_type: wire::JumpType::of(pace.jump.map_or(0, |leap| leap as u8))
            .ok_or(EncodeFault::Unsayable("a jump the wire has not"))?,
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
            .hit
            .live()
            .of(from.recent_hits.run(place))
            .iter()
            .map(|hit| (hit.at.0, hit.stopping_speed)),
        respawn_disabled: life.respawn_disabled,
        turn: bodies.turn[place].map(|head| wire::TurnFields {
            time: head.time.0,
            samples: from
                .turns
                .turn
                .live()
                .of(from.turns.run(place))
                .iter()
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

// What each of these says of a world, for its number (`crate::told`).

impl crate::told::Tells for TurnHead {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.time, to);
        crate::told::Tells::tell(&self.feet, to);
    }
}

impl crate::told::Tells for SpringMovement {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.0, to);
    }
}
