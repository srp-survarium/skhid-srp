//! The boundary to the wire: a checked world read into a [`World`], and a [`World`] written as
//! the bytes a game writes.
//!
//! The format has one definition, `srp_validate::world`'s views over `world_frame`. [`decode`]
//! reads through those views and nothing else; [`encode`] writes through the writers that stand
//! beside them (`world_frame::write` for the frame, each view's module for its records,
//! `world_frame::animation::write` for a tree). No offset or width of the format is said here.
//!
//! A world is decoded where its match is known: the [`Context`] the world was checked with
//! (the places' profiles, the kits, the game objects), because the bytes do not say which items
//! a state has nor which objects the world lists. What was read holds all of that, so
//! [`encode`] takes the [`World`] alone.

use engine_math::GameTime;
use srp_validate::world::{Block, Context, Frame, PlayerState};
use srp_validate::writer::Writer;
use world_frame::{Places, Section, Slot, Slots, WriteFault};

use crate::column::Keep;
use crate::error::{DecodeError, DecodeFault, EncodeError, EncodeFault, Needs, Part};
use crate::id::{Place, PlaceSet};
use crate::world::World;
use crate::{anim, bullets, effects, objects, players, rules, statistics};

/// Reads `frame`, a world that passed the format's check with `context`
/// (`srp_validate::world::validate_frame`), into `world`: every part of it, nothing kept from
/// what `world` was.
pub fn decode(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
    world.clear();
    world.time.set(GameTime(context.time));
    let places = PlaceSet::of_wire(frame.native().slots().mask()).ok_or(DecodeError {
        part: Part::Frame,
        fault: DecodeFault::Unchecked,
    })?;
    world.places.set(places);
    for block in frame.blocks() {
        let place = Place::of_wire(block.place).ok_or(DecodeError {
            part: Part::Frame,
            fault: DecodeFault::Unchecked,
        })?;
        decode_player(frame, &block, place, context, None, world)?;
    }
    let part = |part| move |fault| DecodeError { part, fault };
    bullets::decode(frame, context, &mut world.bullets).map_err(part(Part::Bullets))?;
    statistics::decode(frame, context, &mut world.statistics).map_err(part(Part::Statistics))?;
    objects::decode(frame, context, &mut world.objects).map_err(part(Part::Objects))?;
    if !frame.physics().bytes.is_empty() {
        return Err(DecodeError { part: Part::Physics, fault: DecodeFault::Unchecked });
    }
    rules::decode(frame, context, &mut world.rules).map_err(part(Part::Rules))?;
    effects::decode(frame, context, &mut world.effects).map_err(part(Part::Effects))?;
    Ok(())
}

/// Reads one part of `frame` into `world`, and nothing else of it: for a game whose parts become
/// Rust's one by one, which reads the others with its own objects still. `frame` passed the
/// format's check with `context`, as for [`decode`]; what the part was in `world` is gone, and the
/// world's time and places are the frame's.
///
/// What a part's reader needs of the match is in `context`, and one that lacks it says which
/// ([`DecodeFault::Missing`]): the players' heads need the profiles, their items and rest the
/// kits too, the objects the map's; the trees, the bullets and the effects need nothing.
///
/// Each part has its own reader in [`part`], which this names by the part: a program that reads
/// some parts only (the game, part by part) calls those, and has no other part's reader in it.
pub fn decode_part(
    frame: &Frame<'_>,
    context: &Context<'_>,
    part: crate::world::Part,
    world: &mut World,
) -> Result<(), DecodeError> {
    use crate::world::Part as Of;
    match part {
        Of::Heads => part::heads(frame, context, world),
        Of::Items => part::items(frame, context, world),
        Of::Rest => part::rest(frame, context, world),
        Of::Trees => part::trees(frame, context, world),
        Of::Bullets => part::bullets(frame, context, world),
        Of::Statistics => part::statistics(frame, context, world),
        Of::Objects => part::objects(frame, context, world),
        Of::Rules => part::rules(frame, context, world),
        Of::Effects => part::effects(frame, context, world),
    }
}

/// The reader of each part alone ([`decode_part`]'s words hold of each).
pub mod part {
    use super::*;
    use crate::world::Part as Of;

    /// The frame's time and places are the world's.
    fn begin(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        let places = PlaceSet::of_wire(frame.native().slots().mask());
        world.places.set(places.ok_or(DecodeError { part: Part::Frame, fault: DecodeFault::Unchecked })?);
        world.time.set(GameTime(context.time));
        Ok(())
    }

    fn players(frame: &Frame<'_>, context: &Context<'_>, only: Of, world: &mut World) -> Result<(), DecodeError> {
        begin(frame, context, world)?;
        for block in frame.blocks() {
            let place = Place::of_wire(block.place);
            let place = place.ok_or(DecodeError { part: Part::Frame, fault: DecodeFault::Unchecked })?;
            decode_player(frame, &block, place, context, Some(only), world)?;
        }
        Ok(())
    }

    pub fn heads(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        world.heads.empty();
        players(frame, context, Of::Heads, world)
    }

    pub fn items(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        world.items.empty();
        players(frame, context, Of::Items, world)
    }

    pub fn rest(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        world.rest.empty();
        players(frame, context, Of::Rest, world)
    }

    pub fn trees(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        begin(frame, context, world)?;
        world.trees.empty();
        for block in frame.blocks() {
            let place = Place::of_wire(block.place);
            let place = place.ok_or(DecodeError { part: Part::Frame, fault: DecodeFault::Unchecked })?;
            anim::decode(tree_bytes(frame, &block), place, &mut world.trees)
                .map_err(|fault| DecodeError { part: Part::Tree(place), fault })?;
        }
        Ok(())
    }

    pub fn bullets(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        begin(frame, context, world)?;
        world.bullets.empty();
        bullets::decode(frame, context, &mut world.bullets).map_err(|fault| DecodeError { part: Part::Bullets, fault })
    }

    pub fn statistics(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        begin(frame, context, world)?;
        world.statistics.empty();
        statistics::decode(frame, context, &mut world.statistics)
            .map_err(|fault| DecodeError { part: Part::Statistics, fault })
    }

    pub fn objects(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        begin(frame, context, world)?;
        world.objects.empty();
        objects::decode(frame, context, &mut world.objects).map_err(|fault| DecodeError { part: Part::Objects, fault })
    }

    pub fn rules(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        begin(frame, context, world)?;
        world.rules.empty();
        rules::decode(frame, context, &mut world.rules).map_err(|fault| DecodeError { part: Part::Rules, fault })
    }

    pub fn effects(frame: &Frame<'_>, context: &Context<'_>, world: &mut World) -> Result<(), DecodeError> {
        begin(frame, context, world)?;
        world.effects.empty();
        effects::decode(frame, context, &mut world.effects).map_err(|fault| DecodeError { part: Part::Effects, fault })
    }
}

/// Reads a player's block: all four of its parts, or the one of its state's three that `only` names.
fn decode_player(
    frame: &Frame<'_>,
    block: &Block<'_>,
    place: Place,
    context: &Context<'_>,
    only: Option<crate::world::Part>,
    world: &mut World,
) -> Result<(), DecodeError> {
    use crate::world::Part as Of;
    let wants = |part| only.is_none_or(|only| only == part);
    let head = |fault| DecodeError { part: Part::Head(place), fault };
    let profile = context
        .profiles
        .ok_or(head(DecodeFault::Missing(Needs::Profiles)))?
        .get(place.index())
        .ok_or(head(DecodeFault::Missing(Needs::Profiles)))?;
    let state = PlayerState::read(block.state, profile.items, context.artefacts)
        .map_err(|_| head(DecodeFault::Unchecked))?;
    if wants(Of::Heads) {
        players::head::decode(place, &state, &mut world.heads).map_err(head)?;
    }
    if only == Some(Of::Heads) {
        // the head is read without the match's kits
        return Ok(());
    }
    let rest = state
        .items_and_rest(block.place, context)
        .map_err(|_| DecodeError { part: Part::Items(place), fault: DecodeFault::Unchecked })?
        .ok_or(DecodeError { part: Part::Items(place), fault: DecodeFault::Missing(Needs::Kits) })?;
    if wants(Of::Items) {
        players::items::decode(place, &state, &rest, &mut world.items)
            .map_err(|fault| DecodeError { part: Part::Items(place), fault })?;
    }
    if wants(Of::Rest) {
        players::rest::decode(place, &state, &rest, &mut world.rest)
            .map_err(|fault| DecodeError { part: Part::Rest(place), fault })?;
    }
    if only.is_none() {
        anim::decode(tree_bytes(frame, block), place, &mut world.trees)
            .map_err(|fault| DecodeError { part: Part::Tree(place), fault })?;
    }
    Ok(())
}

/// The bytes of a block's animation tree, to the body's end: after its state, when the flag
/// byte there is set (`world_frame::Frame::parse`).
pub fn tree_bytes<'a>(frame: &Frame<'a>, block: &Block<'a>) -> Option<&'a [u8]> {
    let flag = block.at.checked_add(block.state.len())?;
    match frame.body().get(flag)? {
        0 => None,
        _ => frame.body().get(flag.checked_add(1)?..),
    }
}

/// Where the three parts of a player's state end in what [`encode_state`] wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateEnds {
    pub head: usize,
    pub items: usize,
    pub rest: usize,
}

type PartFault = (Part, EncodeFault);

fn state_parts(world: &World, place: Place, out: &mut [u8]) -> Result<StateEnds, PartFault> {
    let mut out = Writer::new(out);
    players::head::encode(&world.heads, place, &mut out).map_err(|fault| (Part::Head(place), fault))?;
    let head = out.at();
    players::items::encode(&world.items, place, &mut out).map_err(|fault| (Part::Items(place), fault))?;
    let items = out.at();
    // A state's reader takes a controller exactly when the head says its player lives; the rest's rows say by
    // themselves whether they have one. A state in which the two are not one fact is written by nobody.
    if world.heads.players.life[place].alive != world.rest.controller(place).is_some() {
        return Err((Part::Rest(place), EncodeFault::Unsayable("a living player without a controller, or a dead one with one")));
    }
    players::rest::encode(&world.rest, place, &mut out).map_err(|fault| (Part::Rest(place), fault))?;
    Ok(StateEnds { head, items, rest: out.at() })
}

fn section_part(world: &World, section: Section, out: &mut [u8]) -> Result<usize, PartFault> {
    let mut out = Writer::new(out);
    match section {
        Section::Bullets => bullets::encode(&world.bullets, &mut out).map_err(|fault| (Part::Bullets, fault))?,
        Section::Statistics => {
            statistics::encode(&world.statistics, &mut out).map_err(|fault| (Part::Statistics, fault))?;
        }
        Section::Objects => objects::encode(&world.objects, &mut out).map_err(|fault| (Part::Objects, fault))?,
        // The game writes nothing there and reads nothing (`srp_validate::world::physics`).
        Section::Physics => {}
        Section::Rules => rules::encode(&world.rules, &mut out).map_err(|fault| (Part::Rules, fault))?,
        Section::Effects => effects::encode(&world.effects, &mut out).map_err(|fault| (Part::Effects, fault))?,
    }
    Ok(out.at())
}

fn part_error((part, fault): PartFault) -> EncodeError {
    EncodeError::Part { part, fault }
}

/// Writes the state of the player at `place` (what a block holds behind its length) into `out`.
pub fn encode_state(world: &World, place: Place, out: &mut [u8]) -> Result<StateEnds, EncodeError> {
    state_parts(world, place, out).map_err(part_error)
}

/// One of the three parts a player's state comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatePart {
    Head,
    Items,
    Rest,
}

/// Writes one part of the state of the player at `place` alone, and says how many bytes it took.
pub fn encode_state_part(world: &World, place: Place, part: StatePart, out: &mut [u8]) -> Result<usize, EncodeError> {
    let mut out = Writer::new(out);
    match part {
        StatePart::Head => players::head::encode(&world.heads, place, &mut out).map_err(|fault| (Part::Head(place), fault)),
        StatePart::Items => {
            players::items::encode(&world.items, place, &mut out).map_err(|fault| (Part::Items(place), fault))
        }
        StatePart::Rest => players::rest::encode(&world.rest, place, &mut out).map_err(|fault| (Part::Rest(place), fault)),
    }
    .map_err(part_error)?;
    Ok(out.at())
}

/// Writes the head of the state of the player at `place` from the heads' rows alone, and says how many bytes it took:
/// for who holds that part by itself.
pub fn encode_head(heads: &players::head::State, place: Place, out: &mut [u8]) -> Result<usize, EncodeError> {
    let mut out = Writer::new(out);
    players::head::encode(heads, place, &mut out).map_err(|fault| part_error((Part::Head(place), fault)))?;
    Ok(out.at())
}

/// How many bytes the head takes of `state`, the state of a place whose profile has `items` items, as a world has it:
/// where its items begin. `None` for a state the format's view refuses. For who keeps a state's bytes without its head.
pub fn head_len(state: &[u8], items: usize, artefacts: Option<usize>) -> Option<usize> {
    PlayerState::read(state, items, artefacts).ok().map(|state| state.items_at())
}

/// Reads the record of the battery `place` carries into the heads' rows, alone: `record` as the battery's own writer
/// writes it behind its id, from its spotted mask to its portable object's end, and `id` its entry of the table of
/// active objects. Says how many bytes the record takes.
pub fn decode_carried(
    record: &[u8],
    id: u8,
    place: Place,
    heads: &mut players::head::State,
) -> Result<usize, DecodeError> {
    players::head::decode_carried(record, id, place, heads).map_err(|fault| DecodeError { part: Part::Head(place), fault })
}

/// Writes the battery `place` carries as a state has it, from the heads' rows alone: its id, then its record (what the
/// battery's own reader takes). Says how many bytes that took, the id's one among them; `None`, and nothing written,
/// for a place that carries none.
pub fn encode_carried(
    heads: &players::head::State,
    place: Place,
    out: &mut [u8],
) -> Result<Option<usize>, EncodeError> {
    let mut out = Writer::new(out);
    let carries =
        players::head::encode_carried(heads, place, &mut out).map_err(|fault| part_error((Part::Head(place), fault)))?;
    Ok(carries.then(|| out.at()))
}

/// Writes the tree of the player at `place`; `None` when it has none.
pub fn encode_tree(world: &World, place: Place, out: &mut [u8]) -> Result<Option<usize>, EncodeError> {
    anim::encode(&world.trees, place, out).map_err(|fault| part_error((Part::Tree(place), fault)))
}

/// Writes one of the body's six sections into `out` and says how many bytes it took.
pub fn encode_section(world: &World, section: Section, out: &mut [u8]) -> Result<usize, EncodeError> {
    section_part(world, section, out).map_err(part_error)
}

/// Writes `world` into `out` as a game writes it (the body, from the mask to the end of the
/// effects: what a game hashes and uploads) and says how many bytes it took.
pub fn encode(world: &World, out: &mut [u8]) -> Result<usize, EncodeError> {
    let frame = |_| EncodeError::Part { part: Part::Frame, fault: EncodeFault::Unsayable("a place past the wire's") };
    let slots = Slots::of_mask(world.places.get().wire(), Places::ALL).map_err(frame)?;
    let place = |slot: Slot| {
        Place::of_wire(slot.index()).ok_or((Part::Frame, EncodeFault::Unsayable("a place past the wire's")))
    };
    world_frame::write(
        out,
        slots,
        |slot, room| state_parts(world, place(slot)?, room).map(|ends| ends.rest),
        |slot, room| {
            let place = place(slot)?;
            anim::encode(&world.trees, place, room).map_err(|fault| (Part::Tree(place), fault))
        },
        |section, room| section_part(world, section, room),
    )
    .map_err(|fault| match fault {
        WriteFault::Part { fault, .. } => part_error(fault),
        WriteFault::NoRoom { part } => EncodeError::NoRoom { part: frame_part(part) },
        WriteFault::TooLong { part, len } => EncodeError::TooLong { part: frame_part(part), len },
    })
}

fn frame_part(part: world_frame::Part) -> Part {
    match part {
        world_frame::Part::Player(slot) => Place::of_wire(slot.index()).map_or(Part::Frame, Part::Head),
        world_frame::Part::Section(Section::Bullets) => Part::Bullets,
        world_frame::Part::Section(Section::Statistics) => Part::Statistics,
        world_frame::Part::Section(Section::Objects) => Part::Objects,
        world_frame::Part::Section(Section::Physics) => Part::Physics,
        world_frame::Part::Section(Section::Rules) => Part::Rules,
        world_frame::Part::Section(Section::Effects) => Part::Effects,
        _ => Part::Frame,
    }
}
