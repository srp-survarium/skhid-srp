//! The state's bytes in the world's rules section: the one definition of them.
//!
//! | bytes | what | values |
//! |---|---|---|
//! | 1 | how far the mission has come | 0 playing, 1 won, 2 lost, 3 the fighting over and no verdict yet |
//! | 20 x 8 | each place: what it is (1), its life (2, little-endian), what he was told last of a motion (1), since when (4) | 0 no life yet and zero for the rest, else a sum: 1 a life, 2 held dead, 4 calm, 8 entered with this life, 16 it waits for the man who left the place last, 32 calm and he jogs, or without the 4 calm and he steps to an exact place; the point in the life's lowest 10 bits, the character above; 0 nothing, else the row of the motion and 1 in the lowest 7 bits, the highest one if he was told to end it |
//! | 3 | which of the mission's traps are laid | one bit each, the first trap's the lowest of the first byte |
//! | 3 + 24 x 4 | which of the mission's sounds play, and since when | one bit each, as the traps; the world's ms, zero for one that is silent |
//! | 1 + 8 x 4 | which of the mission's blasts have gone off, and when each last did | one bit each, 1 byte; then as the sounds |
//! | 16 x 10 | each of the mission's doors: what it is told (1), its leaf's last step (1), when that was (4), until when a shutting waits (4) | 0 nothing yet, 1 to be open, 2 to be shut or shut, 3 to shut, 4 to shut at once, 5 a shutting given up; 80h more while locked, 10h while drawn open; the pose it left and, in the low 4 bits, the pose it took, 0 for none; the world's ms of the step, zero for none, and of 3's end of waiting |
//! | 20 x 7 | each lane: the commands done (1), the command coming (1), its data so far (5) | the values as they came on the wire, zero for those that have not; no data without a code |
//! | 20 x 10 | each place's player: what he is (1), since when (4), who helps him (1), since when (4) | 0 stands, 1 down, 2 getting up, 3 dying; the helper's place and 1, 0 for none; the world's ms; zero for what the state has not. Of one who gets up, the mate who pulls him, with no time |
//! | 3 + 3 | who was hit, and who gave up, since the last step | one bit a place, as the traps |
//! | 20 x 8 | each body's place: what the last man who left it alive had left | his pools in 255ths of the most each holds; zero for all: nobody |
//! | 20 x 9 | each place's player: how often he was helped up in this life (1), the hit that he is to die of (8) | of the hit: 1 there is one, 2 it has a distance, 4 a headshot, 8 the gun's stock, 16 through cover, 32 a ricochet, 64 he had a battery; whose it was, the place and 1, 0 nobody's; his kit; the weapon's category, its dict id (2), the decimetres (2); zero for all: none |
//! | 3 | which bodies are kept from harm | one bit a place, as the traps |
//! | 1 + 4 + 4 + 4 | whether the players are held (1), since when (4), what they see (4, little-endian), since when (4) | 0 or 1, and zero for the rest if they are free; the bits of a view as in its command |
//! | 3 | the thing that is carried: what the server commanded of it last (1), the number of its point or its place (2, little-endian) | 0 nothing yet and zero for the rest, 1 nowhere, 2 at a point, 3 in the hands of a place; and 4 the command's turn, 8 it has left those hands or 16 it has been in them |
//! | 1 + 2 | how often the run has begun anew, and the row of the table of points at which the players begin (little-endian) | |
//! | 4 | which rows of the mission's scenery are turned from how they began (little-endian) | one bit a row, the first row's the lowest |
//! | 4 × 5 × 2 | the points of damage of the things that bullets and grenades hurt, by shooter (little-endian) | |
//! | 20 x 4 x 4 | each place: what each of the first four players took off the body there, by what struck it (2) and what burst near it (2) | ten-thousandths of a pool of pain, little-endian; zero for none |
//! | 20 x 1 | each place: the character of the man who is there or lay there last | 0 none, else its row and 1 |
//! | 8 x 6 | the recorded lines of the men: each one's command bits (2, little-endian) and since when (4) | the bits of its command and 1 above the place's, the voice's, the kind's and the take's; zero for all: none |
//! | 20 x 5 | each place: what it was told last of the work of its hands (1), since when (4) | as a body's motion |
//! | 3 | whose gun is put away | one bit a place, as the traps |
//! | 1 + 1 + 4 | the music: what was said last (1), its fading in tenths of a second (1), since when (4) | 0 nothing yet and zero for the rest, 1 silence, else the track's number and 2; the world's ms |
//! | 20 x 8 | each place: the spot onto which it is eased, its top bit set (4), since when (4) | zeros for none |
//! | 3 x 4 | what a short scene has its actors do: the place and 1 (1), its direction's bits (3, little-endian) | zeros for none |
//! | 1 + 3 + 1 + 4 | the light: the row it is turned to and 1 (1), the sky its fade began from, as two rows and the part of the way between them (3), the fade in seconds (1), since when (4) | zeros while it has the one it began with |
//! | 1 | the squad's night vision | 0 none, 1 had, 2 had and put on as it comes |
//! | 3 | whose night vision goggles are down | one bit a place, as the traps |
//! | 3 | who wears the goggles' bag | one bit a place, as the traps |
//! | 3 | whose goggles are pushed up | one bit a place, as the traps |
//!
//! Which layout a match's worlds have is said by its options ([`Tables::layout`](crate::Tables::layout)): a
//! recording outlives the build that made it, and its worlds cannot be split without the size of the state.
//! Another layout is another [`Layout`] here, with its own bytes and its own reading.
//!
//! Every state has one writing: [`State::decode`] takes no bytes that [`State::encode`] does not
//! write.

use match_place::{PLACES, Place};

use crate::Places;
use crate::blow::Blow;
use crate::directed::Directed;
use crate::command::{BLASTS, CalmPace, CharacterRow, Comes, DOORS, Life, PointRow, SCENERY, SOUNDS, TRAPS, Verdict};
use crate::doors::{Door, DoorState, Leaves, Pace, Step, Turned};
use crate::friendly::Friendly;
use crate::tables::RANKED_PLAYERS;
use crate::health::{Health, POOLS};
use crate::held::{Held, View};
use crate::hits::{HIT_THINGS, SHOOTERS};
use crate::motions::{MotionRow, Told};
use crate::light::{LightIndex, Relight, TurnedSky};
use crate::night::{issue_bits, issue_of};
use crate::music::{Cue, Fading, Track};
use crate::squad::{Help, Squad, Stance};
use crate::state::{Body, Coming, Lane, Outcome, Stage, State};
use crate::ease::Ease;
use crate::kept;
use crate::teleport::Blackout;
use crate::thing::Thing;
use crate::value::{MOST_DATA, Value};
use crate::voices::{LINES, Line, Utterance};

/// One of the ways a state's bytes were laid out since missions were played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout(u8);

impl Layout {
    /// What this build writes.
    pub const NOW: Layout = Layout(55);

    /// None for a number that this build does not know.
    pub(crate) fn of(number: u8) -> Option<Layout> {
        (number == Self::NOW.0).then_some(Self::NOW)
    }

    pub const fn number(self) -> u8 {
        self.0
    }

    /// The bytes of a state.
    pub const fn bytes(self) -> usize {
        State::BYTES
    }
}

const HEAD: usize = 1;
const BODY: usize = 8;
/// One bit a trap.
const LAID: usize = TRAPS as usize / 8;
const _: () = assert!(LAID * 8 == TRAPS as usize);
/// The bytes that say which of `rows` things happen, one bit each, and since when.
const fn since_bytes(rows: u8) -> usize {
    let rows = rows as usize;
    rows.div_ceil(8) + rows * 4
}
const HEARD: usize = since_bytes(SOUNDS);
const BLASTED: usize = since_bytes(BLASTS);
// every bit of the masks is a row's, so that no other writing of a state reads
const _: () = assert!(SOUNDS.is_multiple_of(8) && BLASTS.is_multiple_of(8));
/// One of the mission's doors: what it is told and whether it is locked (1), its leaf's last step (1) and when that was
/// (4), until when a shutting waits (4).
const DOOR: usize = 10;
const TURNED: usize = DOORS as usize * DOOR;
const LANE: usize = 2 + MOST_DATA;
const PLAYER: usize = 10;
const SQUAD: usize = PLACES as usize * PLAYER + 2 * Places::BYTES;
const LEFT_WITH: usize = PLACES as usize * POOLS;
const DEATH: usize = 1 + Blow::BYTES;
const DEATHS: usize = PLACES as usize * DEATH;
const VIEW: usize = size_of::<u32>();
const _: () = assert!(View::BITS <= u32::BITS);
const HOLDS: usize = 1 + 4 + VIEW + 4;
/// The restarts and the players' row.
const RESTARTS: usize = 1 + 2;
const SCENERY_TURNED: usize = size_of::<u32>();
/// What was told of a motion, and since when.
const TOLD: usize = 1 + 4;
const LIGHT: usize = 1 + 3 + 1 + 4;
const NIGHT: usize = 1;
const MUSIC: usize = 1 + 1 + 4;
/// The music's first byte: nothing said yet, silence, else a track's number and this.
const NOTHING_SAID: u8 = 0;
const SILENCE: u8 = 1;
const FIRST_TRACK: u8 = 2;
/// What the bytes of a world carry behind the lines: each place's job, who has stowed, the music.
const EASES: usize = PLACES as usize * Ease::BYTES;
pub(crate) const AFTER_THE_LINES: usize = PLACES as usize * TOLD + Places::BYTES + MUSIC;
const _: () = assert!(SCENERY_TURNED * 8 == SCENERY as usize);
/// A row of a recorded line: the line's bits plus one, so that zeros are no line, and when it began.
const LINE: usize = 2 + 4;
const SPOKEN: usize = LINES as usize * LINE;
const WORN: usize = PLACES as usize;
const HITS: usize = HIT_THINGS * SHOOTERS * 2;
/// A player's two sums on one body.
const PAIN: usize = 2 + 2;
const FRIENDLY: usize = PLACES as usize * RANKED_PLAYERS * PAIN;

/// The head's number of a fight that is over with no verdict yet; a verdict is its own number.
const FIGHT_OVER: u8 = 3;

const AS_STARTED: u8 = 0;
const TOLD_OPEN: u8 = 1;
const TOLD_SHUT: u8 = 2;
const SHUTTING: u8 = 3;
const SHUTTING_AT_ONCE: u8 = 4;
const REFUSED: u8 = 5;
/// Set in a door's first byte while it is locked.
const LOCKED: u8 = 0x80;
/// Set there while only its first leaf moves or stands open, or only its second.
const FIRST_LEAF: u8 = 0x20;
const SECOND_LEAF: u8 = 0x40;
/// Set there while the leaf that opens, or opened, goes at the pace of one that a man draws.
const DRAWN: u8 = 0x10;

const STANDS: u8 = 0;
const DOWN: u8 = 1;
const RISING: u8 = 2;
const DYING: u8 = 3;

const NO_BODY: u8 = 0;
const HELD: u8 = 2;
const CALM: u8 = 4;
/// Beside [`CALM`]: he jogs where a calm man walks. Without it: he is calm and steps to an exact place.
const JOGS: u8 = 32;
/// A body, by how far its life is.
const WAITS: u8 = 1;
const BEGUN: u8 = 1 + 8;
const WAITS_AGAIN: u8 = 1 + 16;
/// Beside the number of a motion: he was told to end it.
const ENDS: u8 = 0x80;

/// Writes [`since_bytes`] of the rows: a bit for each that has a time, then each one's time, zero for the rest.
fn encode_since<const ROWS: usize>(times: &[Option<u32>; ROWS], out: &mut [u8]) {
    let (which, since) = out.split_at_mut(ROWS.div_ceil(8));
    for (row, (out, time)) in since.chunks_exact_mut(4).zip(times).enumerate() {
        if let Some(time) = time {
            which[row / 8] |= 1 << (row % 8);
            out.copy_from_slice(&time.to_le_bytes());
        }
    }
}

/// The times of [`encode_since`]'s bytes; none if they are not as it writes them.
fn decode_since<const ROWS: usize>(bytes: &[u8]) -> Option<[Option<u32>; ROWS]> {
    let (which, since) = bytes.split_at_checked(ROWS.div_ceil(8))?;
    let mut times = [None; ROWS];
    for (row, (time, bytes)) in times.iter_mut().zip(since.chunks_exact(4)).enumerate() {
        let since = u32::from_le_bytes(bytes.try_into().ok()?);
        *time = match which[row / 8] >> (row % 8) & 1 {
            0 if since == 0 => None,
            0 => return None,
            _ => Some(since),
        };
    }
    Some(times)
}

impl State {
    /// The bytes of a state as this build writes it, [`Layout::NOW`].
    pub const BYTES: usize = HEAD + PLACES as usize * (BODY + LANE) + LAID + HEARD + BLASTED + TURNED + SQUAD + LEFT_WITH + DEATHS + Places::BYTES + Blackout::BYTES + HOLDS + Thing::BYTES
        + RESTARTS + SCENERY_TURNED + HITS + FRIENDLY + WORN + SPOKEN + AFTER_THE_LINES + kept::BYTES + EASES + Directed::BYTES + LIGHT + NIGHT + 3 * Places::BYTES;

    pub fn encode(&self) -> [u8; Self::BYTES] {
        let mut out = [0; Self::BYTES];
        let (head, rest) = out.split_at_mut(HEAD);
        let (bodies, rest) = rest.split_at_mut(PLACES as usize * BODY);
        let (laid, rest) = rest.split_at_mut(LAID);
        let (heard, rest) = rest.split_at_mut(HEARD);
        let (blasted, rest) = rest.split_at_mut(BLASTED);
        let (doors, rest) = rest.split_at_mut(TURNED);
        let (lanes, rest) = rest.split_at_mut(PLACES as usize * LANE);
        let (squad, rest) = rest.split_at_mut(SQUAD);
        let (left_with, rest) = rest.split_at_mut(LEFT_WITH);
        let (deaths, rest) = rest.split_at_mut(DEATHS);
        let (guarded, rest) = rest.split_at_mut(Places::BYTES);
        let (blackout, rest) = rest.split_at_mut(Blackout::BYTES);
        let (holds, rest) = rest.split_at_mut(HOLDS);
        let (thing, rest) = rest.split_at_mut(Thing::BYTES);
        let (restarts, rest) = rest.split_at_mut(RESTARTS);
        let (turned, rest) = rest.split_at_mut(SCENERY_TURNED);
        let (hits, rest) = rest.split_at_mut(HITS);
        let (friendly, rest) = rest.split_at_mut(FRIENDLY);
        let (worn, rest) = rest.split_at_mut(WORN);
        let (spoken, rest) = rest.split_at_mut(SPOKEN);
        let (jobs, rest) = rest.split_at_mut(PLACES as usize * TOLD);
        let (stowed, rest) = rest.split_at_mut(Places::BYTES);
        let (music, rest) = rest.split_at_mut(MUSIC);
        let (kept, rest) = rest.split_at_mut(kept::BYTES);
        let (eases, rest) = rest.split_at_mut(EASES);
        let (directed, rest) = rest.split_at_mut(Directed::BYTES);
        let (light, night) = rest.split_at_mut(LIGHT);
        let (issue, goggles) = night.split_at_mut(1);
        let (goggles, bags) = goggles.split_at_mut(Places::BYTES);
        let (bags, up) = bags.split_at_mut(Places::BYTES);
        bags.copy_from_slice(&self.bags_on.encode());
        up.copy_from_slice(&self.goggles_up.encode());
        kept::encode(&self.kept, kept);
        self.directed.encode(directed);
        light.copy_from_slice(&encode_light(self.light));
        issue.copy_from_slice(&[issue_bits(self.night_vision)]);
        goggles.copy_from_slice(&self.goggles_down.encode());
        for (out, ease) in eases.chunks_exact_mut(Ease::BYTES).zip(self.eases) {
            out.copy_from_slice(&Ease::encode(ease));
        }
        encode_friendly(&self.friendly, friendly);
        head.copy_from_slice(&[encode_outcome(self.outcome)]);
        for (out, body) in bodies.chunks_exact_mut(BODY).zip(&self.bodies) {
            out.copy_from_slice(&encode_body(body));
        }
        for (trap, _) in self.laid.iter().enumerate().filter(|&(_, &laid)| laid) {
            laid[trap / 8] |= 1 << (trap % 8);
        }
        encode_since(&self.sounds, heard);
        encode_since(&self.blasts, blasted);
        for (out, turned) in doors.chunks_exact_mut(DOOR).zip(&self.doors) {
            out.copy_from_slice(&encode_door(*turned));
        }
        for (out, lane) in lanes.chunks_exact_mut(LANE).zip(&self.lanes) {
            out.copy_from_slice(&encode_lane(lane));
        }
        encode_squad(&self.squad, squad);
        for (out, health) in left_with.chunks_exact_mut(POOLS).zip(&self.left_with) {
            out.copy_from_slice(&health.map_or([0; POOLS], Health::encode));
        }
        for (at, out) in deaths.chunks_exact_mut(DEATH).enumerate() {
            out[0] = self.squad.got_up[at];
            out[1..].copy_from_slice(&self.squad.blows[at].map_or([0; Blow::BYTES], Blow::encode));
        }
        guarded.copy_from_slice(&self.guarded.encode());
        blackout.copy_from_slice(&self.blackout.encode());
        holds.copy_from_slice(&encode_held(self.held));
        thing.copy_from_slice(&self.thing.encode());
        let [low, high] = self.players_from.get().to_le_bytes();
        restarts.copy_from_slice(&[self.restarts, low, high]);
        turned.copy_from_slice(&self.turned.to_le_bytes());
        for (out, job) in jobs.chunks_exact_mut(TOLD).zip(&self.jobs) {
            out.copy_from_slice(&encode_told(*job));
        }
        for (place, _) in self.stowed.iter().enumerate().filter(|&(_, &stowed)| stowed) {
            stowed[place / 8] |= 1 << (place % 8);
        }
        for (out, sum) in hits.chunks_exact_mut(2).zip(self.hits.as_flattened()) {
            out.copy_from_slice(&sum.to_le_bytes());
        }
        for (out, row) in worn.iter_mut().zip(self.worn) {
            *out = row.map_or(0, |row| row.get() + 1);
        }
        for (out, line) in spoken.chunks_exact_mut(LINE).zip(&self.lines) {
            out.copy_from_slice(&encode_line(*line));
        }
        music.copy_from_slice(&encode_music(self.music));
        out
    }

    /// The state of the bytes that [`encode`](Self::encode) wrote in this layout; none for any other.
    pub fn decode(layout: Layout, bytes: &[u8]) -> Option<State> {
        if bytes.len() != layout.bytes() {
            return None;
        }
        let (head, rest) = bytes.split_at(HEAD);
        let (bodies, rest) = rest.split_at(PLACES as usize * BODY);
        let (laid, rest) = rest.split_at(LAID);
        let (heard, rest) = rest.split_at(HEARD);
        let (blasted, rest) = rest.split_at(BLASTED);
        let (doors, rest) = rest.split_at(TURNED);
        let (lanes, rest) = rest.split_at(PLACES as usize * LANE);
        let (squad, rest) = rest.split_at(SQUAD);
        let (left_with, rest) = rest.split_at(LEFT_WITH);
        let (deaths, rest) = rest.split_at(DEATHS);
        let (guarded, rest) = rest.split_at(Places::BYTES);
        let (blackout, rest) = rest.split_at(Blackout::BYTES);
        let (holds, rest) = rest.split_at(HOLDS);
        let (thing, rest) = rest.split_at(Thing::BYTES);
        let (restarts, rest) = rest.split_at(RESTARTS);
        let (turned, rest) = rest.split_at(SCENERY_TURNED);
        let (hits, rest) = rest.split_at(HITS);
        let (friendly, rest) = rest.split_at(FRIENDLY);
        let (worn, rest) = rest.split_at(WORN);
        let (spoken, rest) = rest.split_at(SPOKEN);
        let (jobs, rest) = rest.split_at(PLACES as usize * TOLD);
        let (stowed, rest) = rest.split_at(Places::BYTES);
        let (music, rest) = rest.split_at(MUSIC);
        let (kept, rest) = rest.split_at(kept::BYTES);
        let (eases, rest) = rest.split_at(EASES);
        let (directed, rest) = rest.split_at(Directed::BYTES);
        let (light, night) = rest.split_at(LIGHT);
        let mut state = State::EMPTY;
        state.outcome = decode_outcome(*head.first()?)?;
        state.squad = decode_squad(squad)?;
        for (body, bytes) in state.bodies.iter_mut().zip(bodies.chunks_exact(BODY)) {
            *body = decode_body(bytes)?;
        }
        for (trap, is_laid) in state.laid.iter_mut().enumerate() {
            *is_laid = laid[trap / 8] >> (trap % 8) & 1 == 1;
        }
        state.sounds = decode_since(heard)?;
        state.blasts = decode_since(blasted)?;
        for (turned, bytes) in state.doors.iter_mut().zip(doors.chunks_exact(DOOR)) {
            *turned = decode_door(bytes)?;
        }
        for (lane, bytes) in state.lanes.iter_mut().zip(lanes.chunks_exact(LANE)) {
            *lane = decode_lane(bytes)?;
        }
        for (health, bytes) in state.left_with.iter_mut().zip(left_with.chunks_exact(POOLS)) {
            *health = Health::decode(bytes.try_into().ok()?);
        }
        for (at, bytes) in deaths.chunks_exact(DEATH).enumerate() {
            let (&got_up, blow) = bytes.split_first()?;
            state.squad.got_up[at] = got_up;
            state.squad.blows[at] = Blow::decode(blow.try_into().ok()?)?;
        }
        state.guarded = Places::decode(guarded.try_into().ok()?)?;
        state.blackout = Blackout::decode(blackout.try_into().ok()?)?;
        state.held = decode_held(holds.try_into().ok()?)?;
        state.thing = Thing::decode(thing.try_into().ok()?)?;
        let &[nth, low, high] = restarts else {
            return None;
        };
        state.restarts = nth;
        state.players_from = PointRow::new(u16::from_le_bytes([low, high]))?;
        state.turned = u32::from_le_bytes(turned.try_into().ok()?);
        for (sum, bytes) in state.hits.as_flattened_mut().iter_mut().zip(hits.chunks_exact(2)) {
            *sum = u16::from_le_bytes(bytes.try_into().ok()?);
        }
        state.friendly = decode_friendly(friendly);
        for (row, &byte) in state.worn.iter_mut().zip(worn) {
            *row = match byte.checked_sub(1) {
                None => None,
                Some(row) => Some(CharacterRow::new(row)?),
            };
        }
        for (line, bytes) in state.lines.iter_mut().zip(spoken.chunks_exact(LINE)) {
            *line = decode_line(bytes.try_into().ok()?)?;
        }
        for (job, bytes) in state.jobs.iter_mut().zip(jobs.chunks_exact(TOLD)) {
            *job = decode_told(bytes.try_into().ok()?)?;
        }
        for (place, is_stowed) in state.stowed.iter_mut().enumerate() {
            *is_stowed = stowed[place / 8] >> (place % 8) & 1 == 1;
        }
        // no bit for a place that the match has not
        if stowed[Places::BYTES - 1] >> (PLACES % 8) != 0 {
            return None;
        }
        state.music = decode_music(music.try_into().ok()?)?;
        state.light = decode_light(light.try_into().ok()?)?;
        let (&issue, goggles) = night.split_first()?;
        state.night_vision = issue_of(issue)?;
        let (goggles, bags) = goggles.split_at_checked(Places::BYTES)?;
        state.goggles_down = Places::decode(goggles.try_into().ok()?)?;
        let (bags, up) = bags.split_at_checked(Places::BYTES)?;
        state.bags_on = Places::decode(bags.try_into().ok()?)?;
        state.goggles_up = Places::decode(up.try_into().ok()?)?;
        for (ease, bytes) in state.eases.iter_mut().zip(eases.chunks_exact(Ease::BYTES)) {
            *ease = Ease::decode(bytes.try_into().ok()?)?;
        }
        kept::decode(&mut state.kept, kept)?;
        state.directed = Directed::decode(directed)?;
        Some(state)
    }
}

fn encode_line(line: Option<Line>) -> [u8; LINE] {
    let mut out = [0; LINE];
    if let Some(Line { said, begun }) = line {
        out[..2].copy_from_slice(&(said.bits() + 1).to_le_bytes());
        out[2..].copy_from_slice(&begun.to_le_bytes());
    }
    out
}

/// None for bytes that nobody writes.
fn decode_line(bytes: [u8; LINE]) -> Option<Option<Line>> {
    let [low, high, a, b, c, d] = bytes;
    match u16::from_le_bytes([low, high]).checked_sub(1) {
        None => (bytes == [0; LINE]).then_some(None),
        Some(bits) => {
            let begun = u32::from_le_bytes([a, b, c, d]);
            Some(Some(Line { said: Utterance::of(bits)?, begun }))
        }
    }
}

fn encode_friendly(friendly: &Friendly, out: &mut [u8]) {
    for (out, pain) in out.chunks_exact_mut(PAIN).zip(friendly.as_flattened()) {
        let ([a, b], [c, d]) = (pain.struck.to_le_bytes(), pain.burst.to_le_bytes());
        out.copy_from_slice(&[a, b, c, d]);
    }
}

fn decode_friendly(bytes: &[u8]) -> Friendly {
    let mut friendly = Friendly::default();
    for (pain, bytes) in friendly.as_flattened_mut().iter_mut().zip(bytes.chunks_exact(PAIN)) {
        pain.struck = u16::from_le_bytes([bytes[0], bytes[1]]);
        pain.burst = u16::from_le_bytes([bytes[2], bytes[3]]);
    }
    friendly
}

fn encode_door(DoorState { turned, locked, pace, step }: DoorState) -> [u8; DOOR] {
    let leaf = |leaves| match leaves {
        Leaves::All => 0,
        Leaves::First => FIRST_LEAF,
        Leaves::Second => SECOND_LEAF,
    };
    let (how, until) = match turned {
        Turned::AsStarted => (AS_STARTED, 0),
        Turned::Open(leaves) => (TOLD_OPEN | leaf(leaves), 0),
        Turned::Shut(leaves) => (TOLD_SHUT | leaf(leaves), 0),
        Turned::Shutting { until, leaves } => (SHUTTING | leaf(leaves), until),
        Turned::ShuttingAtOnce(leaves) => (SHUTTING_AT_ONCE | leaf(leaves), 0),
        Turned::Refused(leaves) => (REFUSED | leaf(leaves), 0),
    };
    let (poses, at) = step.map_or((0, 0), |Step { from, to, at }| (from << 4 | to, at));
    let mut out = [0; DOOR];
    out[0] = how | if locked { LOCKED } else { 0 } | if pace == Pace::Drawn { DRAWN } else { 0 };
    out[1] = poses;
    out[2..6].copy_from_slice(&at.to_le_bytes());
    out[6..].copy_from_slice(&until.to_le_bytes());
    out
}

fn decode_door(bytes: &[u8]) -> Option<DoorState> {
    let &[how, poses, a, b, c, d, e, f, g, h] = bytes else {
        return None;
    };
    let (at, until) = (u32::from_le_bytes([a, b, c, d]), u32::from_le_bytes([e, f, g, h]));
    let leaves = match how & (FIRST_LEAF | SECOND_LEAF) {
        0 => Leaves::All,
        FIRST_LEAF => Leaves::First,
        SECOND_LEAF => Leaves::Second,
        _ => return None,
    };
    let pace = if how & DRAWN != 0 { Pace::Drawn } else { Pace::Pushed };
    let turned = match how & !(LOCKED | DRAWN | FIRST_LEAF | SECOND_LEAF) {
        AS_STARTED if leaves == Leaves::All => Turned::AsStarted,
        TOLD_OPEN => Turned::Open(leaves),
        TOLD_SHUT => Turned::Shut(leaves),
        SHUTTING => Turned::Shutting { until, leaves },
        SHUTTING_AT_ONCE => Turned::ShuttingAtOnce(leaves),
        REFUSED => Turned::Refused(leaves),
        _ => return None,
    };
    let (from, to) = (poses >> 4, poses & 0x0F);
    let step = match poses {
        0 if at == 0 => None,
        _ if from != to && from < Door::POSES && to < Door::POSES => Some(Step { from, to, at }),
        _ => return None,
    };
    let waits = matches!(turned, Turned::Shutting { .. });
    // only a door that opens or has opened is drawn
    let fits = (waits || until == 0) && (pace == Pace::Pushed || matches!(turned, Turned::Open(_)));
    fits.then_some(DoorState { turned, locked: how & LOCKED != 0, pace, step })
}

fn encode_music(music: Option<(Cue, u32)>) -> [u8; MUSIC] {
    let mut out = [0; MUSIC];
    if let Some((Cue { track, fading }, since)) = music {
        out[0] = track.map_or(SILENCE, |track| track.number() + FIRST_TRACK);
        out[1] = fading.get();
        out[2..].copy_from_slice(&since.to_le_bytes());
    }
    out
}

/// None for bytes that nobody writes.
fn decode_music(bytes: [u8; MUSIC]) -> Option<Option<(Cue, u32)>> {
    let [said, fading, a, b, c, d] = bytes;
    let track = match said {
        NOTHING_SAID => return (bytes == [0; MUSIC]).then_some(None),
        SILENCE => None,
        said => Some(Track::of(said - FIRST_TRACK)?),
    };
    Some(Some((Cue { track, fading: Fading::tenths(fading) }, u32::from_le_bytes([a, b, c, d]))))
}

fn encode_light(light: Option<TurnedSky>) -> [u8; LIGHT] {
    let mut out = [0; LIGHT];
    if let Some(TurnedSky { from, from_toward, from_part, relight, since }) = light {
        out[..5].copy_from_slice(&[relight.to.get() + 1, from.get(), from_toward.get(), from_part, relight.over_s]);
        out[5..].copy_from_slice(&since.to_le_bytes());
    }
    out
}

/// None for bytes that nobody writes.
fn decode_light(bytes: [u8; LIGHT]) -> Option<Option<TurnedSky>> {
    let [to, from, from_toward, from_part, over_s, a, b, c, d] = bytes;
    if to == 0 {
        return (bytes == [0; LIGHT]).then_some(None);
    }
    Some(Some(TurnedSky {
        from: LightIndex::new(from)?,
        from_toward: LightIndex::new(from_toward)?,
        from_part,
        relight: Relight { to: LightIndex::new(to - 1)?, over_s },
        since: u32::from_le_bytes([a, b, c, d]),
    }))
}

fn encode_held(held: Option<Held>) -> [u8; HOLDS] {
    let mut out = [0; HOLDS];
    if let Some(Held { begun, view, since }) = held {
        out[0] = 1;
        out[1..5].copy_from_slice(&begun.to_le_bytes());
        out[5..5 + VIEW].copy_from_slice(&view.bits().to_le_bytes());
        out[5 + VIEW..].copy_from_slice(&since.to_le_bytes());
    }
    out
}

/// None for bytes that nobody writes.
fn decode_held(bytes: [u8; HOLDS]) -> Option<Option<Held>> {
    let [holds, a, b, c, d, v, w, x, y, e, f, g, h] = bytes;
    match holds {
        0 => (bytes == [0; HOLDS]).then_some(None),
        1 => Some(Some(Held {
            begun: u32::from_le_bytes([a, b, c, d]),
            view: View::of(u32::from_le_bytes([v, w, x, y]))?,
            since: u32::from_le_bytes([e, f, g, h]),
        })),
        _ => None,
    }
}

fn encode_body(body: &Option<Body>) -> [u8; BODY] {
    let mut out = [0; BODY];
    let Some(body) = body else {
        return out;
    };
    let stage = match body.stage {
        Stage::Waits(Comes::New) => WAITS,
        Stage::Waits(Comes::Again) => WAITS_AGAIN,
        Stage::Begun => BEGUN,
    };
    let walks = matches!(body.calm, Some(CalmPace::Walk | CalmPace::Jog));
    let jogs = matches!(body.calm, Some(CalmPace::Jog | CalmPace::Exact));
    let marks = [(body.held, HELD), (walks, CALM), (jogs, JOGS)];
    let set = marks.iter().filter(|(is_so, _)| *is_so).map(|(_, mark)| mark);
    out[0] = stage + set.sum::<u8>();
    out[1..3].copy_from_slice(&body.life.bits().to_le_bytes());
    out[3..].copy_from_slice(&encode_told(body.told));
    out
}

fn encode_told(told: Option<Told>) -> [u8; TOLD] {
    let mut out = [0; TOLD];
    if let Some(told) = told {
        let (ends, since) = match told {
            Told::Plays { since, .. } => (0, since),
            Told::Ends { since, .. } => (ENDS, since),
        };
        out[0] = MotionRow::number(Some(told.motion())) | ends;
        out[1..].copy_from_slice(&since.to_le_bytes());
    }
    out
}

/// None for bytes that nothing told and no motion write.
fn decode_told([told, a, b, c, d]: [u8; TOLD]) -> Option<Option<Told>> {
    let since = u32::from_le_bytes([a, b, c, d]);
    match told {
        0 => (since == 0).then_some(None),
        told => {
            let motion = MotionRow::of_number(told & !ENDS)?;
            Some(Some(if told & ENDS == 0 { Told::Plays { motion, since } } else { Told::Ends { motion, since } }))
        }
    }
}

/// None for bytes that no body and no empty place writes.
fn decode_body(bytes: &[u8]) -> Option<Option<Body>> {
    let &[what, low, high, ref told @ ..] = bytes else {
        return None;
    };
    if what == NO_BODY {
        return bytes.iter().all(|&byte| byte == 0).then_some(None);
    }
    let stage = match what & !(HELD | CALM | JOGS) {
        WAITS => Stage::Waits(Comes::New),
        WAITS_AGAIN => Stage::Waits(Comes::Again),
        BEGUN => Stage::Begun,
        _ => return None,
    };
    let told = decode_told(told.try_into().ok()?)?;
    let calm = match (what & CALM != 0, what & JOGS != 0) {
        (false, false) => None,
        (true, false) => Some(CalmPace::Walk),
        (true, true) => Some(CalmPace::Jog),
        (false, true) => Some(CalmPace::Exact),
    };
    // Only a calm man is told a motion.
    if told.is_some() && calm.is_none() {
        return None;
    }
    Some(Some(Body {
        life: Life::of(u16::from_le_bytes([low, high])),
        held: what & HELD != 0,
        calm,
        stage,
        told,
    }))
}

fn encode_outcome(outcome: Outcome) -> u8 {
    match outcome {
        Outcome::Playing => 0,
        Outcome::Decided(verdict) => verdict.number(),
        Outcome::FightOver => FIGHT_OVER,
    }
}

fn decode_outcome(number: u8) -> Option<Outcome> {
    match number {
        0 => Some(Outcome::Playing),
        FIGHT_OVER => Some(Outcome::FightOver),
        number => Verdict::of(number).map(Outcome::Decided),
    }
}

fn encode_squad(squad: &Squad, out: &mut [u8]) {
    let (players, events) = out.split_at_mut(PLACES as usize * PLAYER);
    for (out, stance) in players.chunks_exact_mut(PLAYER).zip(&squad.stances) {
        out.copy_from_slice(&encode_stance(*stance));
    }
    let (hit, gave_up) = events.split_at_mut(Places::BYTES);
    hit.copy_from_slice(&squad.hit.encode());
    gave_up.copy_from_slice(&squad.gave_up.encode());
}

fn decode_squad(bytes: &[u8]) -> Option<Squad> {
    let (players, events) = bytes.split_at(PLACES as usize * PLAYER);
    let mut squad = Squad::EMPTY;
    for (stance, bytes) in squad.stances.iter_mut().zip(players.chunks_exact(PLAYER)) {
        *stance = decode_stance(bytes.try_into().ok()?)?;
    }
    let (hit, gave_up) = events.split_at(Places::BYTES);
    squad.hit = Places::decode(hit.try_into().ok()?)?;
    squad.gave_up = Places::decode(gave_up.try_into().ok()?)?;
    Some(squad)
}

fn encode_stance(stance: Stance) -> [u8; PLAYER] {
    let (tag, since, help) = match stance {
        Stance::Stands => (STANDS, 0, None),
        Stance::Down { since, help } => (DOWN, since, help),
        Stance::Rising { since, by } => (RISING, since, by.map(|by| Help { by, since: 0 })),
        Stance::Dying => (DYING, 0, None),
    };
    let mut out = [0; PLAYER];
    out[0] = tag;
    out[1..5].copy_from_slice(&since.to_le_bytes());
    if let Some(Help { by, since }) = help {
        out[5] = by.get() + 1;
        out[6..].copy_from_slice(&since.to_le_bytes());
    }
    out
}

fn decode_stance(bytes: [u8; PLAYER]) -> Option<Stance> {
    let [tag, a, b, c, d, by, e, f, g, h] = bytes;
    let since = u32::from_le_bytes([a, b, c, d]);
    let helped = u32::from_le_bytes([e, f, g, h]);
    let help = match by {
        0 if helped == 0 => None,
        0 => return None,
        by => Some(Help { by: Place::new(by - 1)?, since: helped }),
    };
    match (tag, help) {
        (STANDS, None) if since == 0 => Some(Stance::Stands),
        (DOWN, help) => Some(Stance::Down { since, help }),
        (RISING, None) => Some(Stance::Rising { since, by: None }),
        (RISING, Some(Help { by, since: 0 })) => Some(Stance::Rising { since, by: Some(by) }),
        (DYING, None) if since == 0 => Some(Stance::Dying),
        _ => None,
    }
}

fn encode_lane(lane: &Lane) -> [u8; LANE] {
    let mut out = [0; LANE];
    out[0] = lane.done;
    if let Some(Coming { code, got, payload }) = lane.coming {
        out[1] = Value::Code(code).byte();
        for (out, value) in out[2..].iter_mut().zip(payload.values(got)) {
            *out = value.byte();
        }
    }
    out
}

fn decode_lane(bytes: &[u8]) -> Option<Lane> {
    let [done, code, data @ ..] = bytes else {
        return None;
    };
    let got = data.iter().take_while(|&&byte| byte != 0).count();
    let (came, missing) = data.split_at(got);
    if missing.iter().any(|&byte| byte != 0) {
        return None;
    }
    let coming = match (Value::parse(*code), code) {
        (Some(Value::Code(code)), _) => {
            let mut coming = Coming::begun(code);
            for &byte in came {
                let Some(Value::Data(bits)) = Value::parse(byte) else {
                    return None;
                };
                coming = coming.with(bits);
            }
            if coming.is_whole() {
                return None;
            }
            Some(coming)
        }
        (None, 0) if came.is_empty() => None,
        _ => return None,
    };
    Some(Lane {
        done: *done,
        coming,
    })
}
