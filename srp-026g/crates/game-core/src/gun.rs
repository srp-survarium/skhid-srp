//! What a gun does in its user's hands (0.26g `weapon_core`, 0x2DF780 to 0x2E41C0): it is shown, idles, fires, chambers a
//! round, is loaded, and is hidden again for the next one, one thing at a time; what goes from its ammunition into it and out
//! again with a shot; what of its user's running, jumping and aiming goes on meanwhile; and how it wears.

use engine_math::GameTime;

use crate::modifiers::{Modifier, Modifiers};
use crate::spread::{Movement, Stance};

/// What a gun does now. The numbers are the game's own, which others ask for and a world keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Doing {
    Show = 1,
    Hide,
    Idle,
    Reload,
    Fire,
    Chamber,
    /// Its user throws a grenade past it,
    Throw,
    /// or strikes with its stock.
    Strike,
    /// It is looked at, in the lobby: a gun there has this alone, and goes on to nothing (the game's weapon_preview_state,
    /// 0x2ADD20).
    Preview,
}

impl Doing {
    pub const ALL: [Doing; 9] = {
        use Doing::*;
        [Show, Hide, Idle, Reload, Fire, Chamber, Throw, Strike, Preview]
    };

    /// What can come after it: the first of these that may.
    const fn next(self) -> &'static [Doing] {
        use Doing::*;
        match self {
            Show => &[Hide, Chamber, Fire, Reload, Idle],
            Hide => &[Show, Idle],
            Idle => &[Hide, Chamber, Fire, Reload, Throw, Strike],
            Reload => &[Hide, Chamber, Fire, Idle, Throw, Strike],
            Fire => &[Hide, Chamber, Reload, Idle, Throw, Strike],
            Chamber => &[Hide, Fire, Reload, Idle, Throw, Strike],
            Throw => &[Chamber, Throw, Fire, Idle],
            Strike => &[Chamber, Fire, Idle],
            Preview => &[],
        }
    }
}

// Each of them stands at its number less one: who has a number finds it so.
const _: () = {
    let mut at = 0;
    while at < Doing::ALL.len() {
        assert!(Doing::ALL[at] as usize == at + 1);
        at += 1;
    }
};

/// What a gun is: its config's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Make {
    pub capacity: u8,
    /// A round goes from its magazine into its chamber before a shot,
    pub has_chamber: bool,
    /// and a new magazine puts one there by itself.
    pub chambers_itself: bool,
    pub aims_while_chambering: bool,
    pub sprints: bool,
    pub double_handed: bool,
}

/// What is in a gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rounds {
    pub loaded: u8,
    pub chambered: bool,
}

/// An item: a stack of so many, or one thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub stacks: bool,
    pub count: u16,
}

impl Stack {
    pub const fn left(self) -> u16 {
        if self.stacks { self.count } else { 1 }
    }
}

impl Rounds {
    pub const fn all(self) -> u8 {
        self.loaded.wrapping_add(self.chambered as u8)
    }

    /// A magazine is filled with what is left.
    pub fn fill(&mut self, make: &Make, from: &mut Stack) {
        let room = u16::from(make.capacity).wrapping_sub(u16::from(self.loaded));
        let taken = from.left().min(room) as u8;
        from.count = from.left().wrapping_sub(u16::from(taken));
        self.loaded = self.loaded.wrapping_add(taken);
        if make.chambers_itself {
            self.chamber();
        }
    }

    /// Of a gun that chambers one by itself, the one in its chamber goes back into the magazine, to be loaded.
    pub fn unchamber(&mut self, make: &Make) {
        if make.chambers_itself && self.chambered {
            *self = Rounds { loaded: self.loaded.wrapping_add(1), chambered: false };
        }
    }

    /// The next one of its magazine goes into its chamber.
    pub fn chamber(&mut self) {
        *self = Rounds { loaded: self.loaded.wrapping_sub(1), chambered: true };
    }

    /// One more round, if there is one and room for it.
    pub fn push(&mut self, make: &Make, from: &mut Stack) {
        if self.loaded != make.capacity && from.left() != 0 {
            self.loaded = self.loaded.wrapping_add(1);
            from.count = from.left().wrapping_sub(1);
        }
    }

    /// A gun as it is taken up for the first time: full, with a round in its chamber.
    pub fn ready(&mut self, make: &Make, from: &mut Stack) {
        if from.left() == 0 {
            return;
        }
        if self.loaded == 0 {
            self.fill(make, from);
        }
        if !make.has_chamber || make.chambers_itself {
            return;
        }
        if from.left() != 0 {
            self.chambered = true;
            from.count = from.left().wrapping_sub(1);
        } else if self.loaded > 0 {
            *self = Rounds { loaded: self.loaded - 1, chambered: true };
        }
    }

    /// A shot takes the one in its chamber, or the next of a gun without one.
    pub fn shoot(&mut self, make: &Make) {
        if make.has_chamber {
            self.chambered = false;
        } else {
            self.loaded = self.loaded.wrapping_sub(1);
        }
    }

    /// All of it goes back.
    pub fn empty(&mut self, into: &mut Stack) {
        into.count = into.left().wrapping_add(u16::from(self.all()));
        *self = Rounds { loaded: 0, chambered: false };
    }
}

/// What is left of a condition that wears by so much, nothing at least.
pub fn worn(condition: f32, by: f32) -> f32 {
    condition - if by > condition { condition } else { by }
}

/// One of so many, as a world has it: the first, for none of them.
pub const fn one_of(index: u8, count: u8) -> u8 {
    if index < count { index } else { 0 }
}

/// Whether what a gun does to its user's speed counts: a skill lets one carry it as if it were nothing.
pub fn burdens(kit: &impl Modifiers, speed: f32) -> bool {
    !kit.has(Modifier::MoveSpeedWeaponPenalty) || speed > 0.0
}

/// Which of the kinds of ammunition it takes a gun has, and which it is to have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub kinds: u8,
    pub now: u8,
    pub next: u8,
    /// When the next one goes in; [`GameTime::NEVER`] if nobody asked.
    pub at: GameTime,
}

/// What a gun does about its ammunition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swap {
    /// What it has goes out for the next kind.
    ToNext,
    /// There is nothing of the next kind.
    Stay,
}

impl Choice {
    pub const fn settled(&self) -> bool {
        self.now == self.next
    }

    /// Its user asks for the next kind they have. `has`: whether there is a stack of a kind, be it an empty one; `delay`:
    /// how long one can go on choosing, ms (the game's setting `ammo_switch_delay`, which it reads at each press: 1000, as
    /// its exe and its startup.cfg have it).
    pub fn ask(&mut self, now: GameTime, delay: u32, has: impl Fn(u8) -> bool) {
        if self.kinds < 2 {
            return;
        }
        loop {
            self.next = ((u32::from(self.next) + 1) % u32::from(self.kinds)) as u8;
            if has(self.next) {
                break;
            }
        }
        self.at = now.after(delay);
    }

    /// Whether the time to choose is over with another kind chosen.
    pub fn due(&mut self, now: GameTime) -> bool {
        if now.0 < self.at.0 {
            return false;
        }
        self.at = GameTime::NEVER;
        !self.settled()
    }

    /// It is: `next` the chosen stack, `left` how much there is in the gun and of what it has.
    pub fn swap(&mut self, next: Stack, left: u32) -> Swap {
        if next.left() == 0 && left != 0 {
            self.next = self.now;
            Swap::Stay
        } else {
            self.now = self.next;
            Swap::ToNext
        }
    }

    /// A gun with nothing left, in it or for it, takes the first kind there is something of.
    pub fn first_of(&mut self, stack: impl Fn(u8) -> Option<Stack>) -> bool {
        let Some(kind) = (0..self.kinds).find(|&kind| stack(kind).is_some_and(|stack| stack.left() != 0)) else { return false };
        (self.now, self.next) = (kind, kind);
        true
    }
}

/// The keys its user holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    pub fire: bool,
    pub reload: bool,
    pub aim: bool,
    pub strike: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct User {
    pub alive: bool,
    pub keys: Keys,
    pub stance: Stance,
    pub movement: Movement,
    /// Whether their arms go with the sprint already.
    pub sprints: bool,
    pub broken_arms: u8,
    /// Another thing is to be in their hands, and nothing they do keeps this one there.
    pub puts_away: bool,
}

/// What a gun's own mechanism says (patch 420): nothing, for most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mechanism {
    pub hip_only: bool,
    /// It turns, or burns: nobody sprints with it.
    pub runs: bool,
    /// Its user pumps it: what a reload does, with whatever is in it.
    pub pumped: bool,
    /// There is nothing to drive a shot.
    pub spent: bool,
}

/// A gun in its user's hands, as its rule asks about it: each thing where it counts, and no more of it. Who answers reads what
/// is asked for and nothing else, so a question that hangs on one thing costs that one. Nothing here changes the gun.
///
/// A gun is asked several times a tick by each player: what it does (always), what its user holds and how they stand (most
/// times), what is in it (when a key asks for a shot or a load), whether it can throw or strike (when a key asks for that).
pub trait Facts {
    fn make(&self) -> Make;
    /// Whether its user can throw with it in their hands, and strike with it: so for as long as there is the gun.
    fn throws(&self) -> bool;
    fn strikes(&self) -> bool;
    fn doing(&self) -> Doing;
    /// Whether it has done that.
    fn done(&self) -> bool;
    fn rounds(&self) -> Rounds;
    /// What it is loaded from.
    fn ammunition(&self) -> Option<Stack>;
    fn choice(&self) -> Choice;
    /// It has a new kind of ammunition and is loaded with it unasked.
    fn loads_itself(&self) -> bool;
    /// At the eye, or on its way there;
    fn aimed(&self) -> bool;
    /// not wholly down from it.
    fn raised(&self) -> bool;
    /// The arms are back from a sprint.
    fn at_hand(&self) -> bool;
    fn alive(&self) -> bool;
    fn keys(&self) -> Keys;
    fn stance(&self) -> Stance;
    fn movement(&self) -> Movement;
    /// Whether their arms go with the sprint already.
    fn arms_sprint(&self) -> bool;
    fn broken_arms(&self) -> u8;
    /// Another thing is to be in their hands, and nothing they do keeps this one there.
    fn puts_away(&self) -> bool;
    fn mechanism(&self) -> Mechanism;
}

/// A gun in its user's hands, all of it at once: for what has it so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gun {
    pub make: Make,
    pub throws: bool,
    pub strikes: bool,
    pub doing: Doing,
    pub done: bool,
    pub rounds: Rounds,
    pub ammunition: Option<Stack>,
    pub choice: Choice,
    pub loads_itself: bool,
    pub aimed: bool,
    pub raised: bool,
    pub at_hand: bool,
    pub user: User,
    pub mechanism: Mechanism,
}

impl Facts for Gun {
    fn make(&self) -> Make {
        self.make
    }
    fn throws(&self) -> bool {
        self.throws
    }
    fn strikes(&self) -> bool {
        self.strikes
    }
    fn doing(&self) -> Doing {
        self.doing
    }
    fn done(&self) -> bool {
        self.done
    }
    fn rounds(&self) -> Rounds {
        self.rounds
    }
    fn ammunition(&self) -> Option<Stack> {
        self.ammunition
    }
    fn choice(&self) -> Choice {
        self.choice
    }
    fn loads_itself(&self) -> bool {
        self.loads_itself
    }
    fn aimed(&self) -> bool {
        self.aimed
    }
    fn raised(&self) -> bool {
        self.raised
    }
    fn at_hand(&self) -> bool {
        self.at_hand
    }
    fn alive(&self) -> bool {
        self.user.alive
    }
    fn keys(&self) -> Keys {
        self.user.keys
    }
    fn stance(&self) -> Stance {
        self.user.stance
    }
    fn movement(&self) -> Movement {
        self.user.movement
    }
    fn arms_sprint(&self) -> bool {
        self.user.sprints
    }
    fn broken_arms(&self) -> u8 {
        self.user.broken_arms
    }
    fn puts_away(&self) -> bool {
        self.user.puts_away
    }
    fn mechanism(&self) -> Mechanism {
        self.mechanism
    }
}

/// What its user could do, asked only when it counts: the kit that answers puts its numbers in order then, as the game's.
pub trait Body {
    /// They want to, and can.
    fn tries_to_jump(&self) -> bool;
    fn tries_to_sprint(&self) -> bool;
    fn has_grenade(&self) -> bool;
}

/// Broken: none of their arms holds a gun that takes both, or throws.
pub(crate) const BOTH: u8 = 2;

/// Whether somebody's arms hold a gun, so many of them broken.
pub const fn is_held(double_handed: bool, broken_arms: u8) -> bool {
    !(double_handed && broken_arms == BOTH)
}

/// Whether one whose arms go with a sprint, and who moves so, sprints and wants to go on.
pub fn is_sprinting(arms_sprint: bool, movement: Movement, body: &impl Body) -> bool {
    arms_sprint && movement != Movement::Jump && body.tries_to_sprint()
}

impl User {
    /// Whether they sprint, their arms too, and want to go on.
    pub fn is_sprinting(&self, body: &impl Body) -> bool {
        is_sprinting(self.sprints, self.movement, body)
    }
}

/// The rule of a gun, over whatever answers for one. What its user's body is asked ([`Body`]) is asked where it was and as
/// often: the rest is in the order that costs least, which changes no answer.
pub trait Rule: Facts {
    /// What it goes on to do now, if not what it does.
    fn next(&self, body: &impl Body) -> Option<Doing> {
        // how its user moves is asked by most of what may come next: once
        let (doing, jumps) = (self.doing(), self.jumps());
        doing.next().iter().copied().find(|&next| self.may(doing, next, jumps, body))
    }

    #[doc(hidden)]
    fn may(&self, doing: Doing, next: Doing, jumps: bool, body: &impl Body) -> bool {
        use Doing::*;
        match (doing, next) {
            (_, Show) => !self.puts_away() && self.done(),
            (Show | Fire, Hide) => self.is_put_away(jumps) && self.done(),
            (_, Hide) => self.is_put_away(jumps),
            (_, Chamber) if !self.make().has_chamber => false,
            (Idle | Throw, Chamber) => self.chambers(jumps, body),
            // a new magazine has put a round there
            (Reload, Chamber) if self.make().chambers_itself => false,
            (_, Chamber) => self.chambers(jumps, body) && self.done(),
            (Idle | Throw, Fire) => self.fires(jumps),
            (_, Fire) => self.fires(jumps) && self.done(),
            (Idle, Reload) => (self.is_to_load() || self.mechanism().pumped) && self.loads(jumps, body),
            (Chamber, Reload) => (self.is_to_load() || self.mechanism().pumped) && self.loads(jumps, body) && self.done(),
            (_, Reload) => self.loads(jumps, body) && (self.is_to_load() || self.rounds().all() == 0) && self.done(),
            (Hide, Idle) => !self.alive(),
            (Show, Idle) => self.done() || !self.alive(),
            (Reload | Chamber, Idle) => self.done() || jumps || !self.alive(),
            (Throw, Idle) => true,
            (_, Idle) => self.done(),
            // whether it can at all is asked last: that is looked up, and a key asks for it seldom
            (_, Throw) => !jumps && self.at_hand() && self.throws_with(body) && self.broken_arms() < BOTH,
            (_, Strike) => self.keys().strike && !jumps && !self.aimed() && self.strikes(),
            (_, Preview) => false,
        }
    }

    #[doc(hidden)]
    fn throws_with(&self, body: &impl Body) -> bool {
        body.has_grenade() && self.throws()
    }

    #[doc(hidden)]
    fn jumps(&self) -> bool {
        self.movement() == Movement::Jump
    }

    #[doc(hidden)]
    fn held(&self) -> bool {
        is_held(self.make().double_handed, self.broken_arms())
    }

    #[doc(hidden)]
    fn is_put_away(&self, jumps: bool) -> bool {
        self.alive() && !jumps && self.at_hand() && self.puts_away() && !self.raised()
    }

    #[doc(hidden)]
    fn chambers(&self, jumps: bool, body: &impl Body) -> bool {
        self.alive() && !jumps && !self.to_jump(jumps, body) && {
            let rounds = self.rounds();
            !rounds.chambered && rounds.loaded > 0 && self.choice().settled()
        }
    }

    #[doc(hidden)]
    fn fires(&self, jumps: bool) -> bool {
        self.held() && !jumps && self.at_hand() && self.keys().fire && {
            let rounds = self.rounds();
            let has_round = if self.make().has_chamber { rounds.chambered } else { rounds.loaded > 0 };
            has_round && self.choice().settled() && !self.mechanism().spent
        }
    }

    #[doc(hidden)]
    fn is_to_load(&self) -> bool {
        let keys = self.keys();
        keys.reload || (keys.fire && self.rounds().all() == 0) || self.loads_itself()
    }

    #[doc(hidden)]
    fn loads(&self, jumps: bool, body: &impl Body) -> bool {
        self.held()
            && self.alive()
            && !jumps
            && !self.to_jump(jumps, body)
            && !self.to_sprint(jumps, body)
            && (self.mechanism().pumped || self.takes_rounds())
    }

    #[doc(hidden)]
    fn takes_rounds(&self) -> bool {
        let (make, rounds) = (self.make(), self.rounds());
        let most = u32::from(make.capacity) + u32::from(make.has_chamber && !make.chambers_itself);
        rounds.loaded < make.capacity
            && u32::from(rounds.all()) < most
            && self.ammunition().is_some_and(|stack| stack.left() != 0)
            && self.choice().settled()
    }

    /// Their legs are to jump, and the gun does not let them yet.
    #[doc(hidden)]
    fn to_jump(&self, jumps: bool, body: &impl Body) -> bool {
        !jumps && self.stance() != Stance::Crouching && body.tries_to_jump()
    }

    #[doc(hidden)]
    fn to_sprint(&self, jumps: bool, body: &impl Body) -> bool {
        !jumps && body.tries_to_sprint() && !self.arms_sprint()
    }

    #[doc(hidden)]
    fn is_to_aim(&self) -> bool {
        self.keys().aim && self.stance().aims(self.movement()) && self.broken_arms() != BOTH
    }

    /// Whether its user may sprint with what it does,
    fn can_sprint(&self) -> bool {
        let idles = match self.doing() {
            Doing::Idle => true,
            // a sprint goes on through a strike
            Doing::Strike => !self.at_hand(),
            _ => false,
        };
        idles && self.make().sprints && !self.raised() && !self.is_to_aim() && !self.mechanism().runs
    }

    /// jump,
    fn can_jump(&self) -> bool {
        matches!(self.doing(), Doing::Idle | Doing::Reload | Doing::Chamber)
    }

    /// and aim.
    fn can_aim(&self) -> bool {
        let steady = match self.doing() {
            Doing::Idle | Doing::Fire => true,
            Doing::Chamber => self.make().aims_while_chambering,
            _ => false,
        };
        steady && self.at_hand() && !self.puts_away() && !self.mechanism().hip_only
    }

    /// Whether what it does now lets its user go on to what they wait for, or stops them: `before` what it did till now.
    fn lets_go(&self, before: Doing, body: &impl Body) -> bool {
        let jumps = self.jumps();
        (self.to_sprint(jumps, body) && self.can_sprint())
            || (self.to_jump(jumps, body) && self.can_jump())
            || (self.is_to_aim() && self.can_aim())
            || (self.aimed() && !self.can_aim())
            || (before == Doing::Strike && self.doing() != Doing::Strike)
    }

    /// Whether it has nothing to shoot, with a kind of ammunition to look for.
    fn wants_ammunition(&self) -> bool {
        let choice = self.choice();
        choice.kinds >= 2
            && choice.settled()
            && self.rounds().all() == 0
            && self.ammunition().expect("gun: its ammunition").left() == 0
            && {
                let keys = self.keys();
                keys.fire || keys.reload
            }
    }
}

impl<F: Facts + ?Sized> Rule for F {}

#[cfg(test)]
mod tests {
    use super::*;

    const MAKE: Make = Make {
        capacity: 5,
        has_chamber: true,
        chambers_itself: false,
        aims_while_chambering: false,
        sprints: true,
        double_handed: true,
    };
    const FIRES: Keys = Keys { fire: true, reload: false, aim: false, strike: false };
    const GUN: Gun = Gun {
        make: MAKE,
        throws: true,
        strikes: true,
        doing: Doing::Show,
        done: false,
        rounds: Rounds { loaded: 0, chambered: false },
        ammunition: None,
        choice: Choice { kinds: 1, now: 0, next: 0, at: GameTime::NEVER },
        loads_itself: false,
        aimed: false,
        raised: false,
        at_hand: true,
        user: User {
            alive: true,
            keys: FIRES,
            stance: Stance::Standing,
            movement: Movement::Idle,
            sprints: false,
            broken_arms: 0,
            puts_away: false,
        },
        mechanism: Mechanism { hip_only: false, runs: false, pumped: false, spent: false },
    };

    /// One who does nothing but shoot.
    struct Still;

    impl Body for Still {
        fn tries_to_jump(&self) -> bool {
            false
        }
        fn tries_to_sprint(&self) -> bool {
            false
        }
        fn has_grenade(&self) -> bool {
            false
        }
    }

    #[test]
    fn a_trigger_held_empties_a_gun_and_what_it_is_loaded_from() {
        let mut stack = Stack { stacks: true, count: 8 };
        let mut gun = GUN;
        gun.rounds.ready(&MAKE, &mut stack);
        assert_eq!((gun.rounds, stack.count), (Rounds { loaded: 5, chambered: true }, 2));
        let (mut shots, mut did) = (0, [None; 40]);
        for at in &mut did {
            gun.ammunition = Some(stack);
            assert_eq!(gun.next(&Still), None);
            match gun.doing {
                Doing::Fire => {
                    shots += 1;
                    gun.rounds.shoot(&MAKE);
                }
                Doing::Chamber => gun.rounds = Rounds { loaded: gun.rounds.loaded - 1, chambered: true },
                Doing::Reload => gun.rounds.fill(&MAKE, &mut stack),
                _ => {}
            }
            gun.ammunition = Some(stack);
            gun.done = true;
            let Some(next) = gun.next(&Still) else { break };
            (gun.doing, gun.done) = (next, false);
            *at = Some(next);
        }
        use Doing::*;
        assert_eq!(did[..5], [Fire, Chamber, Fire, Chamber, Fire].map(Some));
        assert_eq!((shots, gun.doing, gun.rounds.all(), stack.count), (8, Idle, 0, 0));
    }

    #[test]
    fn a_gun_wears_out_and_no_further() {
        assert_eq!((worn(0.5, 0.125), worn(0.1, 0.125)), (0.375, 0.0));
    }

    #[test]
    fn one_past_the_last_is_the_first() {
        assert_eq!((one_of(1, 2), one_of(2, 2), one_of(u8::MAX, 0)), (1, 0, 0));
    }

    #[test]
    fn who_is_shot_down_drops_what_they_do() {
        let dead = |doing| Gun { doing, user: User { alive: false, ..GUN.user }, ..GUN }.next(&Still);
        assert_eq!(Doing::ALL.map(dead)[..6], [Some(Doing::Idle), Some(Doing::Idle), None, Some(Doing::Idle), None, Some(Doing::Idle)]);
    }

    #[test]
    fn the_next_kind_of_ammunition_is_one_there_is() {
        let mut choice = Choice { kinds: 3, now: 0, next: 0, at: GameTime::NEVER };
        choice.ask(GameTime(50), 1000, |kind| kind != 1);
        assert_eq!((choice.next, choice.at), (2, GameTime(1050)));
        assert!(!choice.due(GameTime(1000)) && choice.due(GameTime(1050)) && !choice.due(GameTime(1100)));
        // none of it left, and the gun has some of its own yet
        assert_eq!((choice.swap(Stack { stacks: true, count: 0 }, 1), choice.next), (Swap::Stay, 0));
    }
}
