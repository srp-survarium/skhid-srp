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
    /// Whether its user can throw and strike with it in their hands.
    pub throws: bool,
    pub strikes: bool,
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
    /// How long one can go on choosing, ms.
    const TIME: u32 = 1000;

    pub const fn settled(&self) -> bool {
        self.now == self.next
    }

    /// Its user asks for the next kind they have. `has`: whether there is a stack of a kind, be it an empty one.
    pub fn ask(&mut self, now: GameTime, has: impl Fn(u8) -> bool) {
        if self.kinds < 2 {
            return;
        }
        loop {
            self.next = ((u32::from(self.next) + 1) % u32::from(self.kinds)) as u8;
            if has(self.next) {
                break;
            }
        }
        self.at = now.after(Choice::TIME);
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

/// A gun in its user's hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gun {
    pub make: Make,
    pub doing: Doing,
    /// Whether it has done that.
    pub done: bool,
    pub rounds: Rounds,
    /// What it is loaded from.
    pub ammunition: Option<Stack>,
    pub choice: Choice,
    /// It has a new kind of ammunition and is loaded with it unasked.
    pub loads_itself: bool,
    /// At the eye, or on its way there;
    pub aimed: bool,
    /// not wholly down from it.
    pub raised: bool,
    /// The arms are back from a sprint.
    pub at_hand: bool,
    pub user: User,
    pub mechanism: Mechanism,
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

impl User {
    /// Whether they sprint, their arms too, and want to go on.
    pub fn is_sprinting(&self, body: &impl Body) -> bool {
        self.sprints && self.movement != Movement::Jump && body.tries_to_sprint()
    }
}

impl Gun {
    /// What it goes on to do now, if not what it does.
    pub fn next(&self, body: &impl Body) -> Option<Doing> {
        self.doing.next().iter().copied().find(|&next| self.may(next, body))
    }

    fn may(&self, next: Doing, body: &impl Body) -> bool {
        use Doing::*;
        let (make, user) = (&self.make, &self.user);
        match (self.doing, next) {
            (_, Show) => !user.puts_away && self.done,
            (Show | Fire, Hide) => self.is_put_away() && self.done,
            (_, Hide) => self.is_put_away(),
            (_, Chamber) if !make.has_chamber => false,
            (Idle | Throw, Chamber) => self.chambers(body),
            // a new magazine has put a round there
            (Reload, Chamber) if make.chambers_itself => false,
            (_, Chamber) => self.chambers(body) && self.done,
            (Idle | Throw, Fire) => self.fires(),
            (_, Fire) => self.fires() && self.done,
            (Idle, Reload) => (self.is_to_load() || self.mechanism.pumped) && self.loads(body),
            (Chamber, Reload) => (self.is_to_load() || self.mechanism.pumped) && self.loads(body) && self.done,
            (_, Reload) => self.loads(body) && (self.is_to_load() || self.rounds.all() == 0) && self.done,
            (Hide, Idle) => !user.alive,
            (Show, Idle) => self.done || !user.alive,
            (Reload | Chamber, Idle) => self.done || self.jumps() || !user.alive,
            (Throw, Idle) => true,
            (_, Idle) => self.done,
            (_, Throw) => make.throws && !self.jumps() && self.at_hand && body.has_grenade() && user.broken_arms < BOTH,
            (_, Strike) => make.strikes && !self.jumps() && !self.aimed && user.keys.strike,
            (_, Preview) => false,
        }
    }

    fn jumps(&self) -> bool {
        self.user.movement == Movement::Jump
    }

    fn is_held(&self) -> bool {
        is_held(self.make.double_handed, self.user.broken_arms)
    }

    fn is_put_away(&self) -> bool {
        self.user.alive && !self.jumps() && self.at_hand && self.user.puts_away && !self.raised
    }

    fn chambers(&self, body: &impl Body) -> bool {
        self.user.alive
            && !self.jumps()
            && !self.is_to_jump(body)
            && !self.rounds.chambered
            && self.rounds.loaded > 0
            && self.choice.settled()
    }

    fn fires(&self) -> bool {
        let has_round = if self.make.has_chamber { self.rounds.chambered } else { self.rounds.loaded > 0 };
        self.is_held()
            && !self.jumps()
            && self.at_hand
            && self.user.keys.fire
            && has_round
            && self.choice.settled()
            && !self.mechanism.spent
    }

    fn is_to_load(&self) -> bool {
        self.user.keys.reload || (self.user.keys.fire && self.rounds.all() == 0) || self.loads_itself
    }

    fn loads(&self, body: &impl Body) -> bool {
        self.is_held()
            && self.user.alive
            && !self.jumps()
            && !self.is_to_jump(body)
            && !self.is_to_sprint(body)
            && (self.mechanism.pumped || self.takes_rounds())
    }

    fn takes_rounds(&self) -> bool {
        let most = u32::from(self.make.capacity) + u32::from(self.make.has_chamber && !self.make.chambers_itself);
        self.rounds.loaded < self.make.capacity
            && u32::from(self.rounds.all()) < most
            && self.ammunition.is_some_and(|stack| stack.left() != 0)
            && self.choice.settled()
    }

    /// Their legs are to jump, and the gun does not let them yet.
    fn is_to_jump(&self, body: &impl Body) -> bool {
        !self.jumps() && self.user.stance != Stance::Crouching && body.tries_to_jump()
    }

    fn is_to_sprint(&self, body: &impl Body) -> bool {
        !self.jumps() && body.tries_to_sprint() && !self.user.sprints
    }

    fn is_to_aim(&self) -> bool {
        self.user.stance.aims(self.user.movement) && self.user.keys.aim && self.user.broken_arms != BOTH
    }

    /// Whether its user may sprint with what it does,
    pub fn can_sprint(&self) -> bool {
        let idles = match self.doing {
            Doing::Idle => true,
            // a sprint goes on through a strike
            Doing::Strike => !self.at_hand,
            _ => false,
        };
        !self.mechanism.runs && self.make.sprints && !self.raised && !self.is_to_aim() && idles
    }

    /// jump,
    pub fn can_jump(&self) -> bool {
        matches!(self.doing, Doing::Idle | Doing::Reload | Doing::Chamber)
    }

    /// and aim.
    pub fn can_aim(&self) -> bool {
        let steady = match self.doing {
            Doing::Idle | Doing::Fire => true,
            Doing::Chamber => self.make.aims_while_chambering,
            _ => false,
        };
        !self.mechanism.hip_only && !self.user.puts_away && self.at_hand && steady
    }

    /// Whether what it does now lets its user go on to what they wait for, or stops them: `before` what it did till now.
    pub fn lets_go(&self, before: Doing, body: &impl Body) -> bool {
        (self.is_to_sprint(body) && self.can_sprint())
            || (self.is_to_jump(body) && self.can_jump())
            || (self.is_to_aim() && self.can_aim())
            || (self.aimed && !self.can_aim())
            || (before == Doing::Strike && self.doing != Doing::Strike)
    }

    /// Whether it has nothing to shoot, with a kind of ammunition to look for.
    pub fn wants_ammunition(&self) -> bool {
        self.choice.kinds >= 2
            && self.choice.settled()
            && self.rounds.all() == 0
            && self.ammunition.expect("gun: its ammunition").left() == 0
            && (self.user.keys.fire || self.user.keys.reload)
    }
}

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
        throws: true,
        strikes: true,
    };
    const FIRES: Keys = Keys { fire: true, reload: false, aim: false, strike: false };
    const GUN: Gun = Gun {
        make: MAKE,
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
        choice.ask(GameTime(50), |kind| kind != 1);
        assert_eq!((choice.next, choice.at), (2, GameTime(1050)));
        assert!(!choice.due(GameTime(1000)) && choice.due(GameTime(1050)) && !choice.due(GameTime(1100)));
        // none of it left, and the gun has some of its own yet
        assert_eq!((choice.swap(Stack { stacks: true, count: 0 }, 1), choice.next), (Swap::Stay, 0));
    }
}
