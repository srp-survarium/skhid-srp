//! An expression of game code becomes a tree (patch 564), by the rules of `animation::build`: the lexemes, weights and
//! sums game code has put on its stack are read here, and the tree's memory is filled.

use alloc::boxed::Box;
use core::ffi::c_void;
use core::ptr::NonNull;

use animation::blend::Blend;
use animation::build::{Classes, Cut, Driver, Expression, Fades, Fading, Manner, Mix, Name, Pace, Says, Share, Wanted};
use animation::lexeme::Interval;
use animation::order;
use animation::tree::{ObjectId, Tree as _};
use engine_math::GameTime;

use super::context::{Context, Reg};
use super::lexemes::{self, Rank, Tree};
use super::world::read;
use crate::raw::{self, image, site};

/// What a player says of its clips, its objects and what drives them. An empty functor says nothing.
#[derive(Clone, Copy)]
pub(super) struct Functors {
    /// A clip's number in a world.
    pub clips: Option<raw::EventFunctor>,
    /// Whose an object is, which also puts them in order.
    pub order: Option<raw::EventFunctor>,
    pub time_drivers: Option<raw::EventFunctor>,
    pub weight_drivers: Option<raw::EventFunctor>,
}

/// What a world has where nobody says a number.
const NO_NUMBER: u32 = 0xFFFF;
const NO_ROLE: u8 = 0xFF;

/// # Safety
/// The functor is its owner's, which outlives the call.
unsafe fn filled(functor: Option<raw::EventFunctor>) -> Option<raw::EventFunctor> {
    // SAFETY: the caller's; an empty one has no manager.
    functor.filter(|functor| unsafe { read(functor.manager()) != 0 })
}

/// A node of an expression, while who hands the expression over waits.
#[derive(Clone, Copy)]
struct Said<'e> {
    node: raw::ExpressionNode,
    functors: &'e Functors,
}

/// The intervals of a clip.
struct Cuts<'e> {
    said: Said<'e>,
    at: u32,
}

impl Iterator for Cuts<'_> {
    type Item = Cut;

    fn next(&mut self) -> Option<Cut> {
        let Said { node, functors } = self.said;
        // SAFETY: a clip of a live expression has `interval_count` intervals side by side.
        let cut = unsafe {
            if self.at == read(node.interval_count()) {
                return None;
            }
            let interval = node.intervals().expect("mix: a lexeme's intervals").at(self.at as usize);
            Cut {
                clip: interval.clip().expect("mix: the clip of an interval").address(),
                id: clip_number(interval, functors.clips),
                interval: Interval { start: read(interval.start()), length: read(interval.length()) },
            }
        };
        self.at += 1;
        Some(cut)
    }
}

/// # Safety
/// The interval is of a live expression, and `clips` one of its player's functors.
unsafe fn clip_number(interval: raw::AnimationInterval, clips: Option<raw::EventFunctor>) -> u32 {
    // SAFETY: the caller's. A functor's table, whose address has its lowest bit set when it is copied as bytes, has the
    // invoker after the manager; it is asked with the interval's two clips, as at 0x3997B0.
    unsafe {
        let Some(clips) = filled(clips) else { return NO_NUMBER };
        let table = (read(clips.manager()) & !1) as usize as *const *mut c_void;
        let invoker = NonNull::new(table.add(1).read()).expect("mix: a functor's invoker");
        let resources = interval.resources();
        u32::from(raw::engine_clip_number(
            invoker,
            clips.payload().cast(),
            resources.cast(),
            resources.add(1).cast(),
        ))
    }
}

/// # Safety
/// The blend is of a live expression.
unsafe fn blend(blend: Option<raw::AnimationBlend>) -> Option<Blend> {
    // SAFETY: the caller's.
    blend.map(|blend| unsafe { lexemes::read_blend(blend) })
}

fn group(group: u32) -> Option<u32> {
    (group != u32::MAX).then_some(group)
}

impl<'e> Said<'e> {
    fn with(self, node: Option<raw::ExpressionNode>) -> Self {
        Self { node: node.expect("mix: an operand of an expression"), ..self }
    }

    /// Who a lexeme names, or who that one names, and so on.
    fn leader(
        self,
        named: impl Fn(raw::ExpressionNode) -> Option<raw::ExpressionNode>,
    ) -> Option<raw::ExpressionNode> {
        core::iter::successors(named(self.node), |&leader| named(leader)).last()
    }

    /// Which of its owner's a driver is.
    ///
    /// # Safety
    /// `at` is the address of a delegate of this node, and `drivers` one of its player's functors.
    unsafe fn driver(self, object: u32, method: u32, at: u32, drivers: Option<raw::EventFunctor>) -> Driver {
        // SAFETY: the caller's.
        let role = unsafe { filled(drivers).map_or(NO_ROLE, |drivers| raw::engine_animation_rank(Some(drivers), at)) };
        Driver { object, method, role }
    }

    fn wanted(self) -> Wanted<Cuts<'e>> {
        let Self { node, functors } = self;
        // SAFETY: a clip of a live expression; its fields are its class's, and who it names is of the same.
        unsafe {
            let fades = |of: raw::ExpressionNode| {
                Some(Fades { comes: blend(of.comes())?, goes: blend(of.goes())? })
            };
            let object = read(node.object());
            let rank = Rank::of(functors.order).get(ObjectId(object));
            let time = (read(node.time_driver_object()), read(node.time_driver_method()));
            let weight = (read(node.weight_driver_object()), read(node.weight_driver_method()));
            Wanted {
                name: Name(node.address()),
                cuts: Cuts { said: self, at: 0 },
                manner: Manner {
                    object: ObjectId(object),
                    object_role: if filled(functors.order).is_some() { rank as u8 } else { NO_ROLE },
                    playback: lexemes::playback(read(node.playback())),
                    repeats_from: read(node.repeats_from()),
                    time_driver: self.driver(time.0, time.1, node.time_driver_object() as u32, functors.time_drivers),
                    weight_driver: self.driver(
                        weight.0,
                        weight.1,
                        node.weight_driver_object() as u32,
                        functors.weight_drivers,
                    ),
                    group: group(read(node.time_group())),
                    layer: read(node.layer()),
                    parts: read(node.parts()),
                    unique_id: read(node.unique_id()),
                    overrides: read(node.overrides()) != 0,
                    forwards: read(node.forwards()) != 0,
                    is_heard: read(node.is_heard()) != 0,
                    moves_object: read(node.moves_object()) != 0,
                    user_data: read(node.user_data()),
                },
                rank,
                starts: (read(node.start_interval()), read(node.start_seconds())),
                pace: match self.leader(|node| node.time_leader()) {
                    Some(leader) => Pace::With(Name(leader.address())),
                    None => Pace::Own {
                        speed: read(node.speed()),
                        blend: blend(node.speed_blend()).expect("mix: how a lexeme's speed changes"),
                    },
                },
                fading: match self.leader(|node| node.weight_leader()) {
                    Some(leader) => {
                        Fading::With(Name(leader.address()), fades(leader).expect("mix: how a leader comes and goes"))
                    }
                    None => Fading::Own(fades(node).expect("mix: how a lexeme comes and goes")),
                },
                weight_group: group(read(node.weight_group())),
            }
        }
    }

    /// The weight a product has on its right.
    fn share(self) -> Share {
        // SAFETY: a node of a live expression; a weight's fields are its class's.
        unsafe {
            assert!(read(self.node.class()) == image::EXPRESSION_WEIGHT, "mix: a lexeme is multiplied by a weight");
            let blend = blend(self.node.blend()).expect("mix: how a weight changes");
            Share::new(read(self.node.weight()), blend).expect("mix: a weight is a number of nought or more")
        }
    }
}

impl<'e> Expression for Said<'e> {
    type Cuts = Cuts<'e>;

    fn says(self) -> Says<Self> {
        // SAFETY: a node of a live expression: its class says what it has.
        unsafe {
            match read(self.node.class()) {
                image::EXPRESSION_CLIP => Says::Plays(self.wanted()),
                image::EXPRESSION_PRODUCT => {
                    Says::Weighed(self.with(self.node.left()), self.with(self.node.right()).share())
                }
                image::EXPRESSION_SUM => Says::Both(self.with(self.node.left()), self.with(self.node.right())),
                class => panic!("mix: an expression of class {class:#x}"),
            }
        }
    }
}

pub(super) const CLASSES: Classes = Classes {
    lexeme: image::ANIMATION_LEXEME,
    steady_speed: image::STEADY_SPEED,
    steady_weight: image::STEADY_WEIGHT,
    at_once: image::BLEND_AT_ONCE,
    even: image::BLEND_EVEN,
    soft: image::BLEND_SOFT,
};

/// What a player is to play, ready to become a tree. It holds nothing of the game's: who made the expression keeps its
/// clips until the tree has them.
pub(super) struct Target(Mix);

impl Target {
    /// Reads an expression (0x397EC0), which stays as it is.
    ///
    /// # Safety
    /// The expression is live, and so are its player's functors.
    pub unsafe fn of(expression: raw::MixExpression, functors: Functors) -> Self {
        // SAFETY: the caller's.
        let node = unsafe { expression.node() }.expect("mix: an expression");
        Self(Mix::of(Said { node, functors: &functors }))
    }

    /// How much memory its tree takes.
    pub fn bytes(&self) -> usize {
        4 * self.0.words()
    }

    /// Its tree (0x399410), with one reference.
    ///
    /// # Safety
    /// `room` is `bytes` of nobody's memory, and the expression it was read from is still live. `order` is its player's,
    /// and outlives the tree.
    pub unsafe fn lay_out<'t>(
        &self,
        ctx: &'t Context<'_>,
        room: raw::TreeRoom,
        order: Option<raw::EventFunctor>,
        now: GameTime,
    ) -> Tree<'t> {
        // SAFETY: the caller's.
        let words = unsafe { core::slice::from_raw_parts_mut(room.words(), self.0.words()) };
        self.0.lay(words, room.address(), &CLASSES, order.map_or(0, |order| order.address()), now);
        // SAFETY: a whole tree but for its records, nobody else's yet; its clips are the expression's too.
        let mut tree = unsafe { Tree::of(ctx, room.tree()) };
        for lexeme in tree.lexemes() {
            // SAFETY: a new lexeme, whose intervals have no references of their own yet.
            unsafe { lexeme.hold_clips() };
        }
        // SAFETY: every record is new.
        self.0.begin(tree.lexemes(), now, |lexeme, begins| unsafe { lexeme.begin(begins) });
        order::sort(&mut tree.queue());
        tree
    }
}

/// 0x397EC0, for the only caller there is (0x391194).
pub fn convert(ctx: &mut Context<'_>) {
    use site::mix_convert as at;
    // SAFETY: at the constructor's start: room for a converter, a live expression and its player's functors.
    let converter = unsafe {
        let args = at::arguments(ctx).expect("mix: the arguments");
        let functors = Functors {
            clips: at::clips(ctx),
            order: args.order(),
            time_drivers: args.time_drivers(),
            weight_drivers: args.weight_drivers(),
        };
        let target = Target::of(args.expression().expect("mix: an expression"), functors);
        let converter = at::converter(ctx).expect("mix: a converter");
        converter.bytes().write(target.bytes() as u32);
        converter.set_order(args.order());
        converter.mix().write(Box::into_raw(Box::new(target)) as u32);
        converter
    };
    ctx.set_reg(Reg::Eax, converter.address());
}

/// 0x399410.
pub fn lay_out(ctx: &mut Context<'_>) {
    // SAFETY: at create_tree's start: a converter `convert` has filled, the memory its size asked for and where the tree
    // goes. The expression is live until the converter is released.
    let slot = unsafe {
        let args = site::mix_lay_out::arguments(ctx).expect("mix: the arguments");
        let converter = args.converter().expect("mix: a converter");
        let target = &*(read(converter.mix()) as usize as *const Target);
        let buffer = args.buffer().expect("mix: a tree's memory");
        assert!(read(buffer.left()) as usize >= target.bytes(), "mix: a tree fits its memory");
        let room = buffer.room().expect("mix: a tree's memory");
        target.lay_out(ctx, room, converter.order(), GameTime(read(args.time())));
        let slot = args.slot().expect("mix: where the tree goes");
        slot.set_tree(Some(room.tree()));
        slot
    };
    ctx.set_reg(Reg::Eax, slot.address());
}

/// 0x398030, once for each converter.
pub fn release(ctx: &mut Context<'_>) {
    // SAFETY: at the destructor's start: a converter `convert` has filled, and nobody asks of it any more.
    unsafe {
        let converter = site::mix_release::converter(ctx).expect("mix: a converter");
        drop(Box::from_raw(read(converter.mix()) as usize as *mut Target));
    }
}
