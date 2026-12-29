//! A player's animation tree as a world has it: the one description of its bytes (`snapshot_rules.md` 7.2.1).
//!
//! ```text
//! 16 bits, how many the tree takes; the tree; the times in it; the floats in it; nought up to a whole byte
//! ```
//!
//! One walk goes along a tree ([`pass`]), whoever asks: the world check counts what it takes ([`animation_validate`]),
//! the game's reader is told each part ([`read`], in place of 0x3A99C0), its writer says them ([`write`], in place of
//! 0x397250). What a part is made of, and what holds of it, stands once.

/// The lexemes a tree has at most, and the times, or the floats: their counts' six and ten bits.
pub const MAX_LEXEMES: usize = 63;
pub const MAX_VALUES: usize = 1023;

/// The memory a game reads a tree into (0x33FF3B), and keeps its own trees in (0x395BBD).
pub const TREE_ROOM: usize = 0x7000;

/// No saved tree is longer: 1,023 times of 31 bits and as many floats of 32, and the tree itself, in whose room no four
/// bits stand for fewer than 12 bytes of [`TREE_ROOM`].
pub const MAX_BYTES: usize = 0x2800;

/// Where a tree's bits come from or go to, with its times and floats, which stand behind it in tables of their own.
pub trait Stream {
    fn bits(&mut self, width: usize, value: &mut u32) -> Result<(), AnimFault>;
    fn time(&mut self, value: &mut u32) -> Result<(), AnimFault>;
    fn float(&mut self, value: &mut f32) -> Result<(), AnimFault>;
}

/// What a few bits say. Each of their values says something.
trait Field: Copy {
    const WIDTH: usize;
    fn of(bits: u32) -> Self;
    fn bits(self) -> u32;
}

const fn width_of<F: Field>(_: &F) -> usize {
    F::WIDTH
}

/// The lowest `width` bits, of fewer than 32.
const fn low(width: usize) -> u32 {
    1u32.wrapping_shl(width as u32).wrapping_sub(1)
}

/// Fields side by side, which go along as one.
macro_rules! fields {
    ($stream:expr, $($field:expr),+) => {{
        let width = 0usize$(.wrapping_add(width_of(&$field)))+;
        let mut word = 0u32;
        $(word = word.wrapping_shl(width_of(&$field) as u32) | $field.bits();)+
        $stream.bits(width, &mut word)?;
        let mut left = width;
        $(
            left = left.wrapping_sub(width_of(&$field));
            $field = Field::of(word.wrapping_shr(left as u32) & low(width_of(&$field)));
        )+
    }};
}

impl Field for bool {
    const WIDTH: usize = 1;

    fn of(bits: u32) -> Self {
        bits != 0
    }

    fn bits(self) -> u32 {
        self.into()
    }
}

/// A number of `W` bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Small<const W: usize>(u32);

impl<const W: usize> Small<W> {
    /// A number's lowest bits: what the game writes of a larger one.
    pub const fn low(value: u32) -> Self {
        Self(value & low(W))
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl<const W: usize> Field for Small<W> {
    const WIDTH: usize = W;

    fn of(bits: u32) -> Self {
        Self(bits)
    }

    fn bits(self) -> u32 {
        self.0
    }
}

/// A number of `W` bits or none, which is all of them set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Optional<const W: usize>(u32);

impl<const W: usize> Optional<W> {
    pub fn low(value: Option<u32>) -> Self {
        Self(value.map_or(low(W), |value| value & low(W)))
    }

    pub fn get(self) -> Option<u32> {
        (self.0 != low(W)).then_some(self.0)
    }
}

impl<const W: usize> Field for Optional<W> {
    const WIDTH: usize = W;

    fn of(bits: u32) -> Self {
        Self(bits)
    }

    fn bits(self) -> u32 {
        self.0
    }
}

/// How a change goes from one number to another, of the ways a world tells apart: at once or evenly. The game has a place
/// for a second one of a tenth of a second (0x39634D) and never writes it, for the first is asked for before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fade {
    #[default]
    AtOnce,
    Tenth,
    SameTenth,
    Slow,
}

impl Fade {
    const ALL: [Fade; 4] = [Fade::AtOnce, Fade::Tenth, Fade::SameTenth, Fade::Slow];

    /// An even one of so many seconds. A world has none but a tenth (0x396310); the rest are the slow one's.
    pub fn even(seconds: f32) -> Self {
        if seconds == 0.1 { Self::Tenth } else { Self::Slow }
    }

    /// How long an even one takes, none for one at once.
    pub const fn seconds(self) -> Option<f32> {
        match self {
            Self::AtOnce => None,
            Self::Tenth | Self::SameTenth => Some(0.1),
            Self::Slow => Some(0.3),
        }
    }

    const fn bit(self) -> u32 {
        1u32.wrapping_shl(self as u32)
    }

    /// What it takes of a game's memory: its vtable, and its seconds if it has any.
    pub const fn room(self) -> usize {
        if self.seconds().is_some() { 8 } else { 4 }
    }
}

/// The fades a tree has, a bit each, the first the lowest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fades(u32);

impl Fades {
    pub const fn with(self, fade: Fade) -> Self {
        Self(self.0 | fade.bit())
    }

    pub fn iter(self) -> impl Iterator<Item = Fade> {
        Fade::ALL.into_iter().filter(move |fade| self.0 & fade.bit() != 0)
    }

    pub const fn count(self) -> usize {
        self.0.count_ones() as usize
    }

    /// Which of the tree's one is (0x3A8EF0).
    fn pick<S: Stream>(self, stream: &mut S, fade: &mut Fade) -> Result<(), AnimFault> {
        let mut nth = (self.0 & fade.bit().wrapping_sub(1)).count_ones();
        let width = match self.count() {
            0 | 1 => 0,
            2 => 1,
            _ => 2,
        };
        stream.bits(width, &mut nth)?;
        *fade = self.iter().nth(nth as usize).ok_or(AnimFault::ChannelIndex)?;
        Ok(())
    }
}

impl Field for Fades {
    const WIDTH: usize = 4;

    fn of(bits: u32) -> Self {
        Self(bits)
    }

    fn bits(self) -> u32 {
        self.0
    }
}

/// What a tree starts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Head {
    /// The moment its times count from.
    pub clock: u32,
    pub lexemes: Small<6>,
    /// It moves another object besides its first: the one in its player's hands.
    pub second_object: bool,
    pub fades: Fades,
}

impl Head {
    fn pass<S: Stream>(&mut self, stream: &mut S) -> Result<(), AnimFault> {
        stream.time(&mut self.clock)?;
        fields!(stream, self.lexemes, self.second_object, self.fades);
        Ok(())
    }

    pub fn objects(self) -> usize {
        1usize.wrapping_add(self.second_object.into())
    }
}

/// Where a lexeme is (its record, 0x396410).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    /// Which of its intervals plays, and which one did before it.
    pub interval: Small<1>,
    pub before: Small<1>,
    /// How far into the interval.
    pub seconds: f32,
    pub weight: f32,
    /// The interval has gone past its clip's end.
    pub past: bool,
    /// It has come to its end and stays there.
    pub stays: bool,
}

impl State {
    fn pass<S: Stream>(&mut self, stream: &mut S) -> Result<(), AnimFault> {
        fields!(stream, self.interval, self.before, self.past, self.stays);
        stream.float(&mut self.seconds)?;
        stream.float(&mut self.weight)
    }
}

/// What a lexeme's clips come to next (0x396530, 0x3A8AF0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClipEvent {
    /// The game's bits of what happens but the lowest, the lexeme's start: that is never waited for. One of them is set.
    pub what: Small<6>,
    pub time: u32,
    /// The interval that plays from then on, and how far into it.
    pub interval: Small<1>,
    pub seconds: f32,
    /// Which of the clip's lists of marks have one there, a bit each, and the mark.
    pub lists: Small<8>,
    pub mark: Optional<4>,
}

/// When a lexeme's weights are at rest next (0x3A8BA0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeightEvent {
    pub time: u32,
    pub rests: bool,
    /// It weighs nothing then, and is over.
    pub ends: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Events {
    pub clips: Option<ClipEvent>,
    pub weights: Option<WeightEvent>,
}

impl Events {
    fn pass<S: Stream>(&mut self, stream: &mut S) -> Result<(), AnimFault> {
        let mut event = self.clips.unwrap_or_default();
        fields!(stream, event.what);
        self.clips = None;
        if event.what != Small(0) {
            stream.time(&mut event.time)?;
            stream.float(&mut event.seconds)?;
            fields!(stream, event.interval, event.lists, event.mark);
            self.clips = Some(event);
        }
        let mut event = self.weights.unwrap_or_default();
        fields!(stream, event.rests, event.ends);
        self.weights = None;
        if event.rests || event.ends {
            stream.time(&mut event.time)?;
            self.weights = Some(event);
        }
        Ok(())
    }
}

/// The bits of a clip's id in a node record: an animation interval's
/// (`animation_interval` +8), written by `n_ary_tree_serializer::visit`
/// (0x3968C0: at 0x396910, through `append` 0x396180) and read by
/// `anim_read_node_record` (0x3A8F76): the clip pair's rank among the pairs
/// the match's registry numbered ([`crate::Clips`]).
pub const CLIP_ID_BITS: usize = 10;

/// What plays in a lexeme: a clip by its number, and which of the clip's own intervals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interval {
    pub clip: Small<CLIP_ID_BITS>,
    pub nth: Small<1>,
}

/// The parts of the body a lexeme plays on: the game's masks of them, which a world tells apart (0x396A5F, 0x3A9338).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Parts {
    #[default]
    All,
    Second,
    AllButSecond,
    FirstTwo,
    Third,
}

impl Parts {
    /// The game writes any other mask below the third part's bit as the first two parts, and one above it as all.
    pub const fn of_mask(mask: u32) -> Self {
        match mask {
            2 => Self::Second,
            0..4 => Self::FirstTwo,
            4 => Self::Third,
            0xFFFF_FFFD => Self::AllButSecond,
            _ => Self::All,
        }
    }

    pub const fn mask(self) -> u32 {
        match self {
            Self::All => u32::MAX,
            Self::Second => 2,
            Self::AllButSecond => 0xFFFF_FFFD,
            Self::FirstTwo => 3,
            Self::Third => 4,
        }
    }
}

impl Field for Parts {
    const WIDTH: usize = 3;

    fn of(bits: u32) -> Self {
        match bits {
            0 => Self::All,
            1 => Self::Second,
            2 => Self::AllButSecond,
            3 => Self::FirstTwo,
            _ => Self::Third,
        }
    }

    fn bits(self) -> u32 {
        self as u32
    }
}

/// What a lexeme is (its node, 0x3968C0 and 0x3A8F40).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Node {
    /// Who else says its time and its weight: which of the drivers of what its player holds, nought for none.
    pub time_driver: Small<4>,
    pub weight_driver: Small<1>,
    pub first: Interval,
    pub second: Option<Interval>,
    /// It goes on before the others in step with it.
    pub leads: bool,
    pub weight_fade: Fade,
    pub speed_fade: Fade,
    /// It poses the tree's second object, not its first.
    pub of_second_object: bool,
    /// The lexemes in step with it, and those whose weight is one.
    pub group: Optional<5>,
    pub weight_group: Optional<2>,
    /// At the end of its last clip it stays there, and does not go round.
    pub stays_at_end: bool,
    pub layer: Small<3>,
    pub parts: Parts,
    pub unique_id: Optional<2>,
    pub is_heard: bool,
    pub moves_object: bool,
    /// How many operands it has: a speed and weights.
    pub operands: Small<2>,
}

impl Node {
    fn pass<S: Stream>(&mut self, stream: &mut S, fades: Fades) -> Result<(), AnimFault> {
        let mut second = self.second.unwrap_or_default();
        let mut has_second = self.second.is_some();
        fields!(stream, self.time_driver, self.weight_driver, has_second);
        fields!(stream, self.first.clip, self.first.nth);
        if has_second {
            fields!(stream, second.clip, second.nth);
        }
        self.second = has_second.then_some(second);
        fields!(stream, self.leads);
        fades.pick(stream, &mut self.weight_fade)?;
        fades.pick(stream, &mut self.speed_fade)?;
        fields!(
            stream,
            self.of_second_object,
            self.group,
            self.weight_group,
            self.stays_at_end,
            self.layer,
            self.parts,
            self.unique_id,
            self.is_heard,
            self.moves_object,
            self.operands
        );
        Ok(())
    }

    pub fn intervals(&self) -> impl Iterator<Item = Interval> + use<> {
        [Some(self.first), self.second].into_iter().flatten()
    }
}

/// A speed or a weight, or a change of one from another to a third: those two come next, one after the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operand {
    Speed { fade: Fade, speed: f32, at: f32, since: u32 },
    Weight { fade: Fade, weight: f32 },
    WeightChange { fade: Fade, starts: u32 },
    SpeedChange { fade: Fade, starts: u32 },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Speed,
    Weight,
    WeightChange,
    SpeedChange,
}

impl Field for Kind {
    const WIDTH: usize = 2;

    fn of(bits: u32) -> Self {
        match bits {
            0 => Self::Speed,
            1 => Self::Weight,
            2 => Self::WeightChange,
            _ => Self::SpeedChange,
        }
    }

    fn bits(self) -> u32 {
        self as u32
    }
}

impl Default for Operand {
    fn default() -> Self {
        Self::blank(Kind::Speed)
    }
}

impl Operand {
    fn kind(self) -> Kind {
        match self {
            Self::Speed { .. } => Kind::Speed,
            Self::Weight { .. } => Kind::Weight,
            Self::WeightChange { .. } => Kind::WeightChange,
            Self::SpeedChange { .. } => Kind::SpeedChange,
        }
    }

    fn blank(kind: Kind) -> Self {
        let fade = Fade::AtOnce;
        match kind {
            Kind::Speed => Self::Speed { fade, speed: 0.0, at: 0.0, since: 0 },
            Kind::Weight => Self::Weight { fade, weight: 0.0 },
            Kind::WeightChange => Self::WeightChange { fade, starts: 0 },
            Kind::SpeedChange => Self::SpeedChange { fade, starts: 0 },
        }
    }

    fn pass<S: Stream>(&mut self, stream: &mut S, fades: Fades) -> Result<(), AnimFault> {
        let mut kind = self.kind();
        fields!(stream, kind);
        if kind != self.kind() {
            *self = Self::blank(kind);
        }
        match self {
            Self::Speed { fade, speed, at, since } => {
                fades.pick(stream, fade)?;
                stream.float(speed)?;
                stream.float(at)?;
                stream.time(since)
            }
            Self::Weight { fade, weight } => {
                fades.pick(stream, fade)?;
                stream.float(weight)
            }
            Self::WeightChange { fade, starts } | Self::SpeedChange { fade, starts } => {
                fades.pick(stream, fade)?;
                stream.time(starts)
            }
        }
    }

    pub fn is_change(self) -> bool {
        matches!(self, Self::WeightChange { .. } | Self::SpeedChange { .. })
    }

    pub fn is_of_speed(self) -> bool {
        matches!(self, Self::Speed { .. } | Self::SpeedChange { .. })
    }

    /// What it takes of a game's memory (0x3A9121, 0x3A9175, 0x3A91B5, 0x3A920B).
    pub fn room(self) -> usize {
        if matches!(self, Self::Weight { .. }) { 0xC } else { 0x14 }
    }
}

/// Whose tree goes along. A writer says what each part is, as the bytes come to it; a reader is told.
pub trait Parted {
    fn head(&mut self) -> Head {
        Head::default()
    }
    fn set_head(&mut self, _: Head) {}

    fn state(&mut self, _lexeme: usize) -> State {
        State::default()
    }
    fn set_state(&mut self, _lexeme: usize, _: State) {}

    fn events(&mut self, _lexeme: usize) -> Events {
        Events::default()
    }
    fn set_events(&mut self, _lexeme: usize, _: Events) {}

    /// Where the first object stands: three axes and a place.
    fn stands(&mut self) -> [f32; 12] {
        [0.0; 12]
    }
    fn set_stands(&mut self, _: [f32; 12]) {}

    fn node(&mut self, _lexeme: usize) -> Node {
        Node::default()
    }
    fn set_node(&mut self, _lexeme: usize, _: Node) {}

    /// The operands of a lexeme come next, each before what it changes from and what to.
    fn operands_of(&mut self, _lexeme: usize) {}
    fn operand(&mut self) -> Operand {
        Operand::default()
    }
    fn set_operand(&mut self, _: Operand) {}

    /// Where a lexeme's clip had its first bone, or how far it has moved its object.
    fn moved(&mut self, _lexeme: usize) -> [f32; 3] {
        [0.0; 3]
    }
    fn set_moved(&mut self, _lexeme: usize, _: [f32; 3]) {}
}

/// What is left of [`TREE_ROOM`]: whatever a tree is made of is taken from it.
struct Room(usize);

impl Room {
    fn take(&mut self, bytes: usize) -> Result<(), AnimFault> {
        self.0 = self.0.checked_sub(bytes).ok_or(AnimFault::TooLarge)?;
        Ok(())
    }
}

/// The size of the block and the tree itself; a lexeme's record, its place among the events and its node; an interval; an
/// object; an operand's place in its node, or a fade's in the tree (0x3A9A24..0x3A9B22, 0x3A9268, 0x3A92EC, 0x3A954A).
pub const HEAD_ROOM: usize = 8 + 0x34;
pub const LEXEME_ROOM: usize = 0xB0 + 4 + 0x68;
pub const INTERVAL_ROOM: usize = 0x14;
pub const OBJECT_ROOM: usize = 0x88;
pub const PLACE_ROOM: usize = 4;

/// Goes along a tree. What it says fits a game's memory, each lexeme plays one of its own intervals for one of the tree's
/// objects, and its operands are a speed, if it has one, and weights: a change is from and to its own kind.
fn pass<S: Stream>(stream: &mut S, tree: &mut impl Parted) -> Result<Tree, AnimFault> {
    let mut room = Room(TREE_ROOM);
    let mut head = tree.head();
    head.pass(stream)?;
    let lexemes = head.lexemes.get() as usize;
    room.take(HEAD_ROOM)?;
    for fade in head.fades.iter() {
        room.take(fade.room().wrapping_add(PLACE_ROOM))?;
    }
    room.take(lexemes.wrapping_mul(LEXEME_ROOM))?;
    room.take(head.objects().wrapping_mul(OBJECT_ROOM))?;
    tree.set_head(head);

    // the lexemes that name their second interval, a bit each
    let mut seconds = 0u64;
    let mut names_second = |lexeme: usize, interval: Small<1>| {
        seconds |= u64::from(interval.get()).wrapping_shl(lexeme as u32);
    };
    for lexeme in 0..lexemes {
        let mut state = tree.state(lexeme);
        state.pass(stream)?;
        names_second(lexeme, state.interval);
        names_second(lexeme, state.before);
        tree.set_state(lexeme, state);
    }
    for lexeme in 0..lexemes {
        let mut events = tree.events(lexeme);
        events.pass(stream)?;
        if let Some(event) = events.clips {
            names_second(lexeme, event.interval);
        }
        tree.set_events(lexeme, events);
    }

    let mut stands = tree.stands();
    for float in &mut stands {
        stream.float(float)?;
    }
    tree.set_stands(stands);

    let mut highest_clip = None;
    let mut operands = [0u8; MAX_LEXEMES];
    for (lexeme, count) in operands.iter_mut().enumerate().take(lexemes) {
        let mut node = tree.node(lexeme);
        node.pass(stream, head.fades)?;
        if node.second.is_none() && seconds.wrapping_shr(lexeme as u32) & 1 != 0 {
            return Err(AnimFault::Interval);
        }
        if node.of_second_object && !head.second_object {
            return Err(AnimFault::Object);
        }
        for interval in node.intervals() {
            highest_clip = highest_clip.max(Some(interval.clip.get() as u16));
            room.take(INTERVAL_ROOM)?;
        }
        *count = node.operands.get() as u8;
        room.take(usize::from(*count).wrapping_mul(PLACE_ROOM))?;
        tree.set_node(lexeme, node);
    }

    for (lexeme, &count) in operands.iter().enumerate().take(lexemes) {
        tree.operands_of(lexeme);
        for nth in 0..count {
            pass_operand(stream, tree, head.fades, &mut room, nth == 0)?;
        }
    }
    for lexeme in 0..lexemes {
        let mut moved = tree.moved(lexeme);
        for float in &mut moved {
            stream.float(float)?;
        }
        tree.set_moved(lexeme, moved);
    }
    Ok(Tree { highest_clip })
}

/// One of a lexeme's operands with all that it changes from and to. Those come one after another, so a count of the ones
/// still to come is enough: no tree is too deep.
fn pass_operand<S: Stream>(
    stream: &mut S,
    tree: &mut impl Parted,
    fades: Fades,
    room: &mut Room,
    may_be_speed: bool,
) -> Result<(), AnimFault> {
    let mut of_speed = None;
    let mut to_come = 1usize;
    while to_come > 0 {
        let mut operand = tree.operand();
        operand.pass(stream, fades)?;
        if *of_speed.get_or_insert(operand.is_of_speed()) != operand.is_of_speed()
            || operand.is_of_speed() && !may_be_speed
        {
            return Err(AnimFault::OperandKind);
        }
        room.take(operand.room())?;
        tree.set_operand(operand);
        to_come = if operand.is_change() { to_come.wrapping_add(1) } else { to_come.wrapping_sub(1) };
    }
    Ok(())
}

/// Reads bits most significant first, as the animation encoder writes them
/// (0x3A8980).
pub(crate) struct Bits<'a> {
    pub(crate) bytes: &'a [u8],
    /// In bits from the start.
    pub(crate) at: usize,
}

impl Bits<'_> {
    pub(crate) fn read(&mut self, bits: usize) -> Option<u32> {
        let end = self.at.checked_add(bits)?;
        if bits > 32 || end > self.bytes.len().checked_mul(8)? {
            return None;
        }
        let tail = self.bytes.get(self.at / 8..)?;
        // One contiguous window covers even a 32-bit field starting at bit seven.
        // Only the last few bytes of the slice need padding. The end check above
        // ensures that no padding bit can become part of the result.
        let window = match tail.first_chunk::<8>() {
            Some(bytes) => u64::from_be_bytes(*bytes),
            None => {
                let mut padded = [0; 8];
                padded.get_mut(..tail.len())?.copy_from_slice(tail);
                u64::from_be_bytes(padded)
            }
        };
        let aligned = window << (self.at % 8);
        self.at = end;
        Some(aligned.checked_shr(64u32.checked_sub(bits as u32)?).unwrap_or(0) as u32)
    }

    fn skip(&mut self, bits: usize) -> Option<()> {
        self.at = self.at.checked_add(bits)?;
        (self.at <= self.bytes.len().checked_mul(8)?).then_some(())
    }
}

/// The bits an index below `count` takes (0x3A961E, 0x396120).
fn width(count: u32) -> usize {
    (u32::BITS.saturating_sub(count.leading_zeros())).max(1) as usize
}

/// How many bytes the animation state at the start of `bytes` takes
/// (`decode_data` 0x3A9900): 16 bits `T`, the tree part of `T` bits, the
/// times table (0x3A9580), the floats table (0x3A9720), padded to a byte.
/// `None`: the bytes end first.
pub fn animation_len(bytes: &[u8]) -> Option<usize> {
    let mut bits = Bits { bytes, at: 0 };
    let tree = bits.read(16)? as usize;
    bits.skip(tree)?;
    // Times: a count, then either each time or a table of the different
    // ones and an index for each.
    let count = bits.read(10)?;
    if count != 0 {
        let indexed = bits.read(1)? != 0;
        bits.skip(32)?;
        if count > 1 {
            let each = bits.read(5)? as usize;
            if indexed {
                let unique = bits.read(width(count))?;
                bits.skip((unique.saturating_sub(1) as usize).checked_mul(each)?)?;
                bits.skip((count as usize).checked_mul(width(unique))?)?;
            } else {
                bits.skip((count as usize).checked_mul(each)?)?;
            }
        }
    }
    // Floats: the same two forms, 32 bits each.
    let indexed = bits.read(1)? != 0;
    let count = bits.read(10)?;
    if indexed {
        let unique = bits.read(width(count))?;
        bits.skip((unique as usize).checked_mul(32)?)?;
        bits.skip((count as usize).checked_mul(width(unique))?)?;
    } else {
        bits.skip((count as usize).checked_mul(32)?)?;
    }
    Some(bits.at.div_ceil(8))
}

/// Why the animation state is refused: a value a native client reads as a
/// count or index without bounding it (`snapshot_rules.md` 7.2.1). The length
/// walk ([`animation_len`]) does not catch these; [`animation_validate`] does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimFault {
    /// The bytes end inside the state.
    Short,
    /// A times-table index is at or past the table's unique count (0x3A96F2).
    TimesIndex,
    /// A floats-table index is at or past the table's unique count (0x3A9895).
    FloatsIndex,
    /// A channel pick is at or past the channel count (0x3A8EF0).
    ChannelIndex,
    /// The tree takes more than the memory a game reads it into ([`TREE_ROOM`]),
    /// or more than a saved one can say.
    TooLarge,
    /// A lexeme of one interval names a second.
    Interval,
    /// A lexeme poses a second object in a tree of one.
    Object,
    /// A speed among the weights, or a weight in a change of speed.
    OperandKind,
    /// The structural tree does not end exactly at the `T`-bit mark.
    TreeLength,
    /// The tree pops more times or floats than the two tables hold.
    TableUnderrun,
    /// A floats-table value is infinity or NaN: a plain one, or an indexed
    /// table's entry. The native decoder feeds the floats to bone transforms
    /// that a ragdoll and a bounding box then read.
    FloatNotNumber,
}

/// A native client decodes far more of the animation state than the length
/// walk: the whole `T`-bit tree part (`anim_state_deserialize` 0x3A99C0). It
/// reads several values as a count or index against a sized buffer without a
/// bound, so a crafted stream over-reads. Walk the tree the way the client
/// does ([`pass`]), counting what it takes from the two tables, and refuse on
/// any breach (`snapshot_rules.md` 7.2.1). `Ok` means a native
/// client decodes it within its buffers; what it names that only the match
/// bounds is the [`Tree`] (its clip ids: [`crate::Frame::clips_within`]).
pub fn animation_validate(bytes: &[u8]) -> Result<Tree, AnimFault> {
    struct Any;
    impl Parted for Any {}

    let mut bits = Bits { bytes, at: 0 };
    let end = tree_end(&mut bits)?;
    let mut stream = Counted { bits, times: 0, floats: 0 };
    let tree = pass(&mut stream, &mut Any)?;
    let Counted { mut bits, times, floats } = stream;
    // The client decodes the tree structurally and ignores `T`; a stream whose
    // structure is not exactly `T` bits desyncs its cursor from the framing.
    if bits.at != end {
        return Err(AnimFault::TreeLength);
    }
    let (of_times, of_floats) = (Table::of_times(&mut bits)?, Table::of_floats(&mut bits)?);
    if times > of_times.count || floats > of_floats.count {
        return Err(AnimFault::TableUnderrun);
    }
    Ok(tree)
}

/// Tells `tree` each part of the saved one at the start of `bytes` (0x3A99C0), and how many bytes that takes.
pub fn read(bytes: &[u8], tree: &mut impl Parted) -> Result<usize, AnimFault> {
    let mut bits = Bits { bytes, at: 0 };
    let end = tree_end(&mut bits)?;
    let mut tables = Bits { bytes, at: end };
    let times = Table::of_times(&mut tables)?.values(bytes)?;
    let floats = Table::of_floats(&mut tables)?.values(bytes)?;
    let mut stream = Read { bits, times: times.values().iter(), floats: floats.values().iter() };
    pass(&mut stream, tree)?;
    if stream.bits.at != end {
        return Err(AnimFault::TreeLength);
    }
    Ok(tables.at.div_ceil(8))
}

/// Writes a tree to the start of `bytes`, as the game does (0x397250), and says how many it took.
pub fn write(tree: &mut impl Parted, bytes: &mut [u8]) -> Result<usize, AnimFault> {
    let mut out = Out { bytes, at: 0, held: 0, waiting: 0 };
    out.put(TREE_BITS, 0)?;
    let mut stream = Written { out, times: Column::EMPTY, floats: Column::EMPTY };
    pass(&mut stream, tree)?;
    let Written { mut out, times, floats } = stream;
    let bits = out.at.wrapping_mul(8).wrapping_add(out.waiting).wrapping_sub(TREE_BITS);
    write_times(&mut out, &times)?;
    write_floats(&mut out, &floats)?;
    let end = out.waiting.wrapping_neg() % 8;
    out.put(end, 0)?;
    let Out { bytes, at, .. } = out;
    let length = u16::try_from(bits).map_err(|_| AnimFault::TooLarge)?;
    *bytes.first_chunk_mut().ok_or(AnimFault::TooLarge)? = length.to_be_bytes();
    Ok(at)
}

/// What a tree names that only its match bounds, kept by [`animation_validate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tree {
    /// The highest clip id of its nodes' intervals; `None` without a node.
    pub highest_clip: Option<u16>,
}

/// The first bits, which say how many the tree behind them takes.
const TREE_BITS: usize = 16;

/// Where the tree ends, its length just read.
fn tree_end(bits: &mut Bits<'_>) -> Result<usize, AnimFault> {
    let length = bits.read(TREE_BITS).ok_or(AnimFault::Short)?;
    Ok(TREE_BITS.wrapping_add(length as usize))
}

/// A tree whose times and floats are only counted: they stand behind it.
struct Counted<'a> {
    bits: Bits<'a>,
    times: u32,
    floats: u32,
}

impl Stream for Counted<'_> {
    fn bits(&mut self, width: usize, value: &mut u32) -> Result<(), AnimFault> {
        *value = self.bits.read(width).ok_or(AnimFault::Short)?;
        Ok(())
    }

    fn time(&mut self, _: &mut u32) -> Result<(), AnimFault> {
        self.times = self.times.saturating_add(1);
        Ok(())
    }

    fn float(&mut self, _: &mut f32) -> Result<(), AnimFault> {
        self.floats = self.floats.saturating_add(1);
        Ok(())
    }
}

/// A tree that is read, with what its tables have for it.
struct Read<'a> {
    bits: Bits<'a>,
    times: core::slice::Iter<'a, u32>,
    floats: core::slice::Iter<'a, u32>,
}

impl Stream for Read<'_> {
    fn bits(&mut self, width: usize, value: &mut u32) -> Result<(), AnimFault> {
        *value = self.bits.read(width).ok_or(AnimFault::Short)?;
        Ok(())
    }

    fn time(&mut self, value: &mut u32) -> Result<(), AnimFault> {
        *value = *self.times.next().ok_or(AnimFault::TableUnderrun)?;
        Ok(())
    }

    fn float(&mut self, value: &mut f32) -> Result<(), AnimFault> {
        *value = f32::from_bits(*self.floats.next().ok_or(AnimFault::TableUnderrun)?);
        Ok(())
    }
}

/// A tree that is written, its times and floats kept until it is over.
struct Written<'a> {
    out: Out<'a>,
    times: Column,
    floats: Column,
}

impl Stream for Written<'_> {
    fn bits(&mut self, width: usize, value: &mut u32) -> Result<(), AnimFault> {
        self.out.put(width, *value)
    }

    fn time(&mut self, value: &mut u32) -> Result<(), AnimFault> {
        self.times.push(*value)
    }

    /// The game writes nought for less than nothing's nought, and for what its processor takes for nought: a number
    /// too small to be a normal one (`ucomiss` with denormals as zeros, 0x396441).
    fn float(&mut self, value: &mut f32) -> Result<(), AnimFault> {
        let bits = value.to_bits();
        self.floats.push(ordered(if bits & 0x7F80_0000 == 0 { 0 } else { bits }))
    }
}

/// Bits put one behind the other, each number's highest first (0x396180).
struct Out<'a> {
    bytes: &'a mut [u8],
    /// How many bytes are whole; the bits past them are the lowest `waiting` of `held`.
    at: usize,
    held: u64,
    waiting: usize,
}

impl Out<'_> {
    fn put(&mut self, width: usize, value: u32) -> Result<(), AnimFault> {
        let mask = 1u64.wrapping_shl(width as u32).wrapping_sub(1);
        self.held = self.held.wrapping_shl(width as u32) | u64::from(value) & mask;
        self.waiting = self.waiting.wrapping_add(width);
        while let Some(waiting) = self.waiting.checked_sub(8) {
            self.waiting = waiting;
            *self.bytes.get_mut(self.at).ok_or(AnimFault::TooLarge)? = self.held.wrapping_shr(waiting as u32) as u8;
            self.at = self.at.wrapping_add(1);
        }
        Ok(())
    }
}

/// A table's values, in the order the tree comes to them.
#[derive(Clone)]
struct Column {
    values: [u32; MAX_VALUES],
    count: usize,
}

impl Column {
    const EMPTY: Self = Self { values: [0; MAX_VALUES], count: 0 };

    fn push(&mut self, value: u32) -> Result<(), AnimFault> {
        *self.values.get_mut(self.count).ok_or(AnimFault::TooLarge)? = value;
        self.count = self.count.wrapping_add(1);
        Ok(())
    }

    fn values(&self) -> &[u32] {
        self.values.get(..self.count).unwrap_or_default()
    }

    /// Each value once, from the lowest.
    fn different(&self) -> Self {
        let mut sorted = self.clone();
        sorted.values.get_mut(..self.count).unwrap_or_default().sort_unstable();
        sorted.count = 0;
        for at in 0..self.count {
            let value = sorted.values.get(at).copied();
            let last = sorted.values().last().copied();
            if let Some(value) = value.filter(|_| value != last) {
                // never past the place it was read from
                let _ = sorted.push(value);
            }
        }
        sorted
    }

    /// How many bits it takes to say these `different` ones, `each` wide but for `said` of them, and which `count` values are.
    fn cost(&self, count: usize, each: usize, said: usize) -> usize {
        let listed = self.count.saturating_sub(said).wrapping_mul(each);
        let picks = width(self.count as u32).wrapping_mul(count);
        listed.wrapping_add(picks).wrapping_add(width(count as u32))
    }

    /// For each value which of the different ones it is.
    fn write_picks(&self, different: &Self, out: &mut Out<'_>) -> Result<(), AnimFault> {
        let each = width(different.count as u32);
        for value in self.values() {
            let pick = different.values().binary_search(value).unwrap_or_default();
            out.put(each, pick as u32)?;
        }
        Ok(())
    }
}

/// A float's bits as a number that grows as it does, and the bits of such a number.
fn ordered(bits: u32) -> u32 {
    if bits & SIGN == 0 { bits | SIGN } else { !bits }
}

fn unordered(number: u32) -> u32 {
    if number & SIGN == 0 { !number } else { number & !SIGN }
}

const SIGN: u32 = 1 << 31;

/// The bits of a table's count, and of how wide its times are.
const COUNT_BITS: usize = 10;
const WIDTH_BITS: usize = 5;

/// Writes the times (0x396D40): what each is past the least, or, where that is shorter, the different ones and which of
/// them each is.
fn write_times(out: &mut Out<'_>, times: &Column) -> Result<(), AnimFault> {
    let different = times.different();
    let count = times.count;
    out.put(COUNT_BITS, count as u32)?;
    let (Some(&first), Some(&last)) = (different.values().first(), different.values().last()) else {
        return Ok(());
    };
    let range = last.wrapping_sub(first);
    // the game gives a plain time room for one more than the last (0x396DC2)
    let (plain, step) = (width(range.saturating_add(1)), width(range));
    let shorter = different.cost(count, step, 1) < plain.wrapping_mul(count);
    let picks = count > 1 && shorter;
    out.put(1, picks.into())?;
    out.put(32, first)?;
    if count <= 1 {
        return Ok(());
    }
    let each = if picks { step } else { plain };
    if each > low(WIDTH_BITS) as usize {
        return Err(AnimFault::TooLarge);
    }
    out.put(WIDTH_BITS, each as u32)?;
    if !picks {
        return times.values().iter().try_for_each(|time| out.put(plain, time.wrapping_sub(first)));
    }
    out.put(width(count as u32), different.count as u32)?;
    for pair in different.values().array_windows::<2>() {
        let [before, time] = pair;
        out.put(step, time.wrapping_sub(*before).wrapping_sub(1))?;
    }
    times.write_picks(&different, out)
}

/// Writes the floats (0x397040): each as it is, or, where that is shorter, the different ones and which of them each is.
fn write_floats(out: &mut Out<'_>, floats: &Column) -> Result<(), AnimFault> {
    let different = floats.different();
    let count = floats.count;
    let picks = different.cost(count, 32, 0) < count.wrapping_mul(32);
    out.put(1, picks.into())?;
    out.put(COUNT_BITS, count as u32)?;
    let plain = if picks {
        out.put(width(count as u32), different.count as u32)?;
        &different
    } else {
        floats
    };
    plain.values().iter().try_for_each(|&float| out.put(32, unordered(float)))?;
    if picks { floats.write_picks(&different, out) } else { Ok(()) }
}

/// Where a table's values are: each one for itself, or the different ones and which of them each is.
struct Table {
    of: Of,
    count: u32,
    /// The values, or the different ones, `width` bits each.
    at: usize,
    width: usize,
    picks: Option<Picks>,
}

/// What a table's bits say: how much a time is past the least one, or a float.
#[derive(Clone, Copy)]
enum Of {
    Times { least: u32 },
    Floats,
}

struct Picks {
    different: u32,
    at: usize,
}

impl Picks {
    /// Which of the `different` ones each value is, every one held below their count.
    ///
    /// The encoders (`save_times_in_ms` 0x396D40, `save_floats` 0x397040) sort
    /// the values into a stack copy, keep the unique ones (`unique` 0x397810 for
    /// the floats: `ucomiss` equality) and write for each value the position
    /// `find` (0x397880, linear, the same equality) gives it, so every index is
    /// below the unique count and every entry is some value's. Only a NaN is not
    /// found (it equals nothing: its index would be the count, `table[unique]`
    /// the dword past the reader's `_alloca_probe_16` table, 0x3A97D1), and a
    /// game with exe patch 117 has no NaN to save (`snapshot_rules.md` 7.2.1): a
    /// floats table holds numbers only and its indexes are below the count, as a
    /// times table's are.
    fn of(b: &mut Bits<'_>, count: u32, different: u32, fault: AnimFault) -> Result<Self, AnimFault> {
        let at = b.at;
        for _ in 0..count {
            if b.read(width(different)).ok_or(AnimFault::Short)? >= different {
                return Err(fault);
            }
        }
        Ok(Self { different, at })
    }
}

impl Table {
    /// `decode_times_in_ms_impl` 0x3A9580.
    fn of_times(b: &mut Bits<'_>) -> Result<Self, AnimFault> {
        use AnimFault::Short;
        let count = b.read(COUNT_BITS).ok_or(Short)?;
        let mut table = Self { of: Of::Times { least: 0 }, count, at: b.at, width: 0, picks: None };
        if count == 0 {
            return Ok(table);
        }
        let picks = b.read(1).ok_or(Short)? != 0;
        table.of = Of::Times { least: b.read(32).ok_or(Short)? };
        if count > 1 {
            table.width = b.read(WIDTH_BITS).ok_or(Short)? as usize;
            let different = if picks { Some(b.read(width(count)).ok_or(Short)?) } else { None };
            table.at = b.at;
            // the least of the different ones has been said
            let each = different.map_or(count, |different| different.saturating_sub(1));
            b.skip((each as usize).checked_mul(table.width).ok_or(Short)?).ok_or(Short)?;
            table.picks = different.map(|different| Picks::of(b, count, different, AnimFault::TimesIndex)).transpose()?;
        }
        Ok(table)
    }

    /// `decode_floats_impl` 0x3A9720, which has its count and what kind it is the other way round.
    fn of_floats(b: &mut Bits<'_>) -> Result<Self, AnimFault> {
        use AnimFault::Short;
        let picks = b.read(1).ok_or(Short)? != 0;
        let count = b.read(COUNT_BITS).ok_or(Short)?;
        let different = if picks { Some(b.read(width(count)).ok_or(Short)?) } else { None };
        let at = b.at;
        finite_floats(b, different.unwrap_or(count))?;
        let picks = different.map(|different| Picks::of(b, count, different, AnimFault::FloatsIndex)).transpose()?;
        Ok(Self { of: Of::Floats, count, at, width: 32, picks })
    }

    /// Its values, of the same bytes.
    fn values(&self, bytes: &[u8]) -> Result<Column, AnimFault> {
        use AnimFault::Short;
        let mut b = Bits { bytes, at: self.at };
        let mut listed = Column::EMPTY;
        if let (Of::Times { least }, Some(_)) = (self.of, &self.picks) {
            listed.push(least)?;
        }
        let count = self.picks.as_ref().map_or(self.count, |picks| picks.different) as usize;
        while listed.count < count {
            let said = b.read(self.width).ok_or(Short)?;
            listed.push(match (self.of, &self.picks) {
                (Of::Floats, _) => said,
                (Of::Times { least }, None) => least.wrapping_add(said),
                (Of::Times { .. }, Some(_)) => {
                    let before = listed.values().last().copied().unwrap_or_default();
                    before.wrapping_add(said).wrapping_add(1)
                }
            })?;
        }
        let Some(Picks { different, at }) = self.picks else { return Ok(listed) };
        let mut b = Bits { bytes, at };
        let mut values = Column::EMPTY;
        for _ in 0..self.count {
            let pick = b.read(width(different)).ok_or(Short)? as usize;
            values.push(*listed.values().get(pick).ok_or(Short)?)?;
        }
        Ok(values)
    }
}


/// Every float starts at the same bit offset in successive four-byte words.
/// Its exponent fits in the first word even when its mantissa ends in the next.
/// Scan complete values together so the compiler can compare several per load.
pub(crate) fn finite_floats(b: &mut Bits<'_>, count: u32) -> Result<(), AnimFault> {
    let remaining = b.bytes.len().checked_mul(8)
        .and_then(|len| len.checked_sub(b.at))
        .ok_or(AnimFault::Short)?;
    let complete = (count as usize).min(remaining / 32);
    let offset = b.at % 8;
    let length = complete.checked_mul(4).ok_or(AnimFault::Short)?;
    let bytes = b.bytes.get(b.at / 8..)
        .and_then(|tail| tail.get(..length))
        .ok_or(AnimFault::Short)?;
    let exponent = (0x7f80_0000u32 >> offset).to_be();
    let (words, _) = bytes.as_chunks::<4>();
    let invalid = words.iter().fold(false, |found, &word| {
        found | (u32::from_ne_bytes(word) & exponent == exponent)
    });
    b.skip(complete.checked_mul(32).ok_or(AnimFault::Short)?).ok_or(AnimFault::Short)?;
    // A non-finite complete value precedes any truncated final value.
    if invalid {
        Err(AnimFault::FloatNotNumber)
    } else if complete < count as usize {
        Err(AnimFault::Short)
    } else {
        Ok(())
    }
}

