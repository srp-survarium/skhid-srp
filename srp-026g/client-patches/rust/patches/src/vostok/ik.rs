//! The hands on a gun and the fingers around it (patches 570 to 572), where the game keeps them: a solver and a corrector in
//! what a gun is to who holds it, and in a figure that stands about with one. What they say of a body's bones is asked by
//! the picture alone, on the thread that draws the body.

use core::array;

use animation::detail;
use animation::ik::fingers::{self, JOINTS, Set};
use animation::ik::hands::{self, OnGun, Reach};
use animation::ik::{Change, Grip, Hold, Name, Pace, Part, Stage, Target};
use animation::matrix::Matrix;
use animation::skeleton::BoneSet;
use engine_math::GameTime;

use super::artefact_hunt::RuleReader;
use super::baker::Model;
use super::context::{Context, Reg};
use super::pose::room;
use super::saving::Saving;
use super::world::{Skeleton, read};
use crate::raw::{self, site};

/// The left hand and the right one, by their numbers.
const HANDS: usize = 2;
/// A locator's bone that is none.
const NO_BONE: u16 = u16::MAX;
const GUN_BONE: &str = "Weapon";
const HAND_BONES: [&str; HANDS] = ["LeftHand", "RightHand"];
/// The bones a gun's clips move for its hands.
const LED_BONES: [&str; HANDS] = ["left_hand_cont", "right_hand_cont"];

/// The number of a skeleton's bone in its pose, whose first matrix is the root's first child's. For a bone it does not have,
/// a number past them all.
fn matrix_of(skeleton: &Skeleton<'_>, name: &str) -> u32 {
    skeleton.bone_index(name).unwrap_or(skeleton.bone_count()) - 1
}

/// The gun's locators that hold a hand or a finger, in its model's order.
///
/// # Safety
/// The instance is alive, and its model with it.
unsafe fn holds<T>(
    instance: raw::LocatedInstance, of: impl Fn(&Name) -> Option<T>,
) -> impl Iterator<Item = (T, raw::WeaponLocator)> {
    // SAFETY: the caller's; a model never changes, and its locators lie side by side.
    unsafe {
        let model = match read(instance.vtable()) {
            raw::image::SKELETON_INSTANCE_VTABLE => instance.skeleton_original(),
            raw::image::STATIC_INSTANCE_VTABLE => instance.static_original(),
            class => panic!("ik: a model of class {class:#x}"),
        };
        let model = model.expect("ik: the model of an instance");
        let (first, count) = (model.locators(), usize::from(read(model.locator_count())));
        (0..count).filter_map(move |at| {
            let locator = first.expect("ik: a model's locators").at(at);
            Some((of(&*locator.name().cast::<Name>())?, locator))
        })
    }
}

/// Where a hand's or its fingers' change is kept.
#[derive(Clone, Copy)]
struct Kept {
    to: *mut u32,
    from: *mut u32,
    ends: *mut u32,
    takes: *mut u32,
}

impl Kept {
    /// # Safety
    /// What it is of is alive, on the thread that has its body.
    unsafe fn read<T: Target>(self) -> Change<T> {
        // SAFETY: the caller's.
        unsafe {
            let target = |number| T::of(number).expect("ik: what a hand does");
            Change { to: target(read(self.to)), from: target(read(self.from)), ends: GameTime(read(self.ends)), takes: read(self.takes) }
        }
    }

    /// # Safety
    /// As [`Self::read`]'s.
    unsafe fn write<T: Target>(self, change: Change<T>) {
        // SAFETY: the caller's.
        unsafe {
            self.to.write(change.to.number());
            self.from.write(change.from.number());
            self.ends.write(change.ends.0);
            self.takes.write(change.takes);
        }
    }

    /// # Safety
    /// As [`Self::read`]'s.
    unsafe fn go<T: Target>(self, (to, pace): (T, Pace), now: GameTime) {
        // SAFETY: the caller's.
        unsafe { self.write(self.read::<T>().goes(to, pace, now)) };
    }
}

fn pace(quick: u8) -> Pace {
    if quick != 0 { Pace::Quick } else { Pace::Slow }
}

/// What the hands do goes with a world, in what this game keeps for itself.
///
/// # Safety
/// As [`Kept::read`]'s.
unsafe fn save<T: Target>(kept: [Kept; HANDS], out: &Saving<'_>) {
    for kept in kept {
        // SAFETY: the caller's.
        let Change { to, from, ends, takes } = unsafe { kept.read::<T>() };
        out.time(c"ends", ends);
        out.u8(c"to", to.number() as u8);
        out.u8(c"from", from.number() as u8);
        out.u32(c"takes", takes);
    }
}

/// # Safety
/// As [`Kept::read`]'s.
unsafe fn load<T: Target>(kept: [Kept; HANDS], from: &RuleReader<'_>) {
    for kept in kept {
        let change = from.parse(|from| {
            let ends = GameTime(from.u32()?);
            let mut target = || T::of(u32::from(from.u8()?));
            Some(Change { to: target()?, from: target()?, ends, takes: from.u32()? })
        });
        // SAFETY: the caller's.
        unsafe { kept.write(change.expect("ik: what the hands did")) };
    }
}

// ---- the hands ----

/// # Safety
/// `solver` is alive and `side` one of its two hands.
unsafe fn hand(solver: raw::HandSolver, side: usize) -> (raw::HandIk, Kept) {
    assert!(side < HANDS, "ik: which hand");
    // SAFETY: the caller's.
    unsafe {
        let hand = solver.hands().at(side);
        (hand, kept_of_hand(hand))
    }
}

/// # Safety
/// `hand` has its room.
unsafe fn kept_of_hand(hand: raw::HandIk) -> Kept {
    // SAFETY: the caller's.
    unsafe { Kept { to: hand.target(), from: hand.previous(), ends: hand.blend_end(), takes: hand.blend_length() } }
}

/// `hand::hand`: on no locator, led by the gun.
pub fn hand_made(ctx: &mut Context<'_>) {
    // SAFETY: at the constructor's start ECX is the room for a hand, nobody else's yet.
    let hand = unsafe {
        let hand = site::hand_ik_made::hand(ctx).expect("ik: a hand");
        for at in 0..Grip::ALL.len() {
            hand.locators().at(at).bone().write(NO_BONE);
        }
        kept_of_hand(hand).write(Change::at(hands::Target::Led, hands::Target::Own));
        hand
    };
    ctx.set_reg(Reg::Eax, hand.address());
}

/// Who holds the gun.
pub fn hands_user(ctx: &mut Context<'_>) {
    use site::hand_ik_user as at;
    // SAFETY: at set_user_skeleton's start EDI is a live solver and EAX its user's skeleton, which outlives its use of it.
    unsafe {
        let (solver, user) = (at::solver(ctx).expect("ik: a solver"), at::skeleton(ctx).expect("ik: a user's skeleton"));
        solver.set_user_skeleton(Some(user));
        solver.gun_bone().write(Skeleton::at(ctx, user).bone_index(GUN_BONE).expect("ik: the bone a gun hangs on"));
    }
}

/// Which gun it is, and which bones the hands are.
pub fn hands_gun(ctx: &mut Context<'_>) {
    use site::hand_ik_gun as at;
    // SAFETY: at set_weapon_skeleton's start EDI is a live solver that has its user, and the gun's skeleton is on the stack.
    unsafe {
        let solver = at::solver(ctx).expect("ik: a solver");
        let gun = at::arguments(ctx).expect("ik: the arguments").skeleton();
        solver.set_gun_skeleton(gun);
        let gun = Skeleton::at(ctx, gun.expect("ik: a gun's skeleton"));
        let user = Skeleton::at(ctx, solver.user_skeleton().expect("ik: a user's skeleton"));
        for (side, (own, led)) in HAND_BONES.into_iter().zip(LED_BONES).enumerate() {
            let (hand, _) = hand(solver, side);
            hand.hand_bone().write(user.bone_index(own).expect("ik: a hand"));
            hand.led_bone().write(matrix_of(&gun, led));
        }
    }
}

/// The hands' places on the gun, from its model: a hand without an idle one keeps what it has, and one without another has
/// the idle one there.
pub fn hands_locators(ctx: &mut Context<'_>) {
    // SAFETY: at set_weapon_locators' start: a live solver and the live instance of the gun's model.
    unsafe {
        let told = site::hand_ik_locators::arguments(ctx).expect("ik: the arguments");
        let (solver, instance) = (told.solver().expect("ik: a solver"), told.instance().expect("ik: a gun's model"));
        let mut found = [[None; Grip::ALL.len()]; HANDS];
        for ((side, grip), locator) in holds(instance, Hold::of_a_hand) {
            found[side as usize][grip as usize].get_or_insert(locator);
        }
        for (side, found) in found.into_iter().enumerate() {
            let Some(idle) = found[Grip::Idle as usize] else { continue };
            for (at, place) in found.into_iter().enumerate() {
                let from = place.unwrap_or(idle).name();
                let to = hand(solver, side).0.locators().at(at).name();
                core::ptr::copy_nonoverlapping(from, to, raw::WeaponLocator::SIZE);
            }
        }
    }
}

/// A hand goes somewhere else.
pub fn hand_goes_to(ctx: &mut Context<'_>) {
    use site::hand_ik_goes as at;
    // SAFETY: at set_target's start: ECX a live solver, EAX the hand, EDI the time, the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("ik: the arguments");
        let target = hands::Target::of(read(told.target())).expect("ik: where a hand goes");
        let (_, kept) = hand(at::solver(ctx).expect("ik: a solver"), at::hand(ctx) as usize);
        kept.go((target, pace(read(told.quick()))), GameTime(at::now(ctx)));
    }
}

/// A clip's mark tells a hand where to go.
pub fn hand_told(ctx: &mut Context<'_>) {
    use site::hand_ik_told as at;
    // SAFETY: at on_ik_event's start: EAX the mark, a live solver, the hand and the time on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("ik: the arguments");
        let goes: (hands::Target, _) = Target::told(at::mark(ctx)).expect("ik: a mark of a hand");
        let (_, kept) = hand(told.solver().expect("ik: a solver"), read(told.hand()) as usize);
        kept.go(goes, GameTime(read(told.time())));
    }
}

/// Puts the hands of a body on its gun.
pub fn place_hands(ctx: &mut Context<'_>) {
    use site::hand_ik_placed as at;
    // SAFETY: at process' start: ESI a live solver with its user and its gun, whose skeletons say how many matrices the user
    // has room for and the gun has; they are this body's alone while it is drawn.
    unsafe {
        let solver = at::solver(ctx).expect("ik: a solver");
        let told = at::arguments(ctx).expect("ik: the arguments");
        let now = GameTime(read(told.time()));
        let skeleton = Skeleton::at(ctx, solver.user_skeleton().expect("ik: a user's skeleton"));
        let gun = Skeleton::at(ctx, solver.gun_skeleton().expect("ik: a gun's skeleton"));
        let gun = &*room(told.gun_bones(), &gun);
        let reaches = array::from_fn::<_, HANDS, _>(|side| {
            let (hand, kept) = hand(solver, side);
            Reach { hand: read(hand.hand_bone()) as usize, goal: kept.read().stage(now).map(|to| goal(hand, to, gun)) }
        });
        hands::place(&skeleton, room(told.bones(), &skeleton), read(solver.gun_bone()) as usize, reaches);
    }
}

/// Where a target has a hand; a gun without such a place or bone leaves it to the clips.
///
/// # Safety
/// The hand is alive and its places are not written for `'t`.
unsafe fn goal<'t>(hand: raw::HandIk, target: hands::Target, gun: &'t [Matrix]) -> Option<OnGun<'t>> {
    match target {
        hands::Target::Own => None,
        hands::Target::Led => {
            // SAFETY: the caller's.
            let bone = unsafe { read(hand.led_bone()) };
            Some(OnGun { bone: gun.get(bone as usize)?, place: None })
        }
        hands::Target::On(grip) => {
            // SAFETY: the caller's; a hand has a record for each grip, and one on a bone was filled.
            unsafe {
                let locator = hand.locators().at(grip as usize);
                let bone = Some(read(locator.bone())).filter(|&bone| bone != NO_BONE)?;
                Some(OnGun { bone: gun.get(usize::from(bone))?, place: Some(&*locator.offset().cast()) })
            }
        }
    }
}

pub fn save_hands(ctx: &mut Context<'_>) {
    use site::hand_ik_saved as at;
    // SAFETY: at serialize's start: EDI a live solver, ESI the live writer of the world this thread saves.
    unsafe {
        let solver = at::solver(ctx).expect("ik: a solver");
        save::<hands::Target>(array::from_fn(|side| hand(solver, side).1), &Saving::of(at::writer(ctx), c"hand_ik", ctx.thread()));
    }
}

pub fn load_hands(ctx: &mut Context<'_>) {
    use site::hand_ik_loaded as at;
    // SAFETY: at deserialize's start: ECX a live solver, EAX the live reader of what this game kept.
    unsafe {
        let solver = at::solver(ctx).expect("ik: a solver");
        let from = RuleReader::from_raw(ctx.thread(), at::reader(ctx));
        load::<hands::Target>(array::from_fn(|side| hand(solver, side).1), &from);
    }
}

// ---- the fingers ----

/// # Safety
/// `corrector` is alive and `side` one of its two hands.
unsafe fn fingers_of(corrector: raw::FingersCorrector, side: usize) -> (raw::FingerHand, Kept) {
    assert!(side < HANDS, "ik: which hand");
    // SAFETY: the caller's.
    unsafe {
        let hand = corrector.hands().at(side);
        (hand, kept_of_fingers(hand))
    }
}

/// # Safety
/// `hand` has its room.
unsafe fn kept_of_fingers(hand: raw::FingerHand) -> Kept {
    // SAFETY: the caller's.
    unsafe { Kept { to: hand.target(), from: hand.previous(), ends: hand.blend_end(), takes: hand.blend_length() } }
}

/// `hand::hand`: the fingers around the gun, of which nothing is known yet.
pub fn fingers_made(ctx: &mut Context<'_>) {
    // SAFETY: at the constructor's start ECX is the room for a hand, nobody else's yet.
    let hand = unsafe {
        let hand = site::finger_ik_made::hand(ctx).expect("ik: a hand");
        for at in 0..Grip::ALL.len() {
            write_set(hand.sets().at(at), None);
        }
        kept_of_fingers(hand).write(Change::at(fingers::Target::Around(Grip::Idle), fingers::Target::Own));
        hand
    };
    ctx.set_reg(Reg::Eax, hand.address());
}

/// Where a set has its first matrix's last number: 1 in every matrix, nought in a set there is none of.
const WHOLE: usize = 15;

/// # Safety
/// A set of a live hand, which outlives `'t` and is not written meanwhile.
unsafe fn read_set<'t>(set: raw::FingerSet) -> Option<&'t Set> {
    // SAFETY: the caller's; a set is fifteen matrices, and one that is whole was filled.
    unsafe { (read(set.matrices().add(WHOLE)) == 1.0).then(|| &*set.matrices().cast::<Set>()) }
}

/// # Safety
/// A set of a live hand, on the thread that has its gun.
unsafe fn write_set(set: raw::FingerSet, made: Option<&Set>) {
    // SAFETY: the caller's.
    unsafe {
        match made {
            Some(made) => set.matrices().cast::<Set>().write_unaligned(*made),
            None => set.matrices().add(WHOLE).write(0.0),
        }
    }
}

/// Which bones of who holds the gun are the fingers.
pub fn fingers_user(ctx: &mut Context<'_>) {
    // SAFETY: at set_user_skeleton's start: a live corrector and its user's skeleton.
    unsafe {
        let told = site::finger_ik_user::arguments(ctx).expect("ik: the arguments");
        let corrector = told.corrector().expect("ik: a corrector");
        let user = Skeleton::at(ctx, told.skeleton().expect("ik: a user's skeleton"));
        for (side, names) in fingers::NAMES.into_iter().enumerate() {
            let bones = fingers_of(corrector, side).0.bones();
            for (at, name) in names.into_iter().enumerate() {
                bones.add(at).write(user.bone_index(name).expect("ik: a finger") - 1);
            }
        }
    }
}

/// The gun's sets of a hand's fingers, from the places its model has for them.
pub fn fingers_gun(ctx: &mut Context<'_>) {
    /// The hand itself, after its joints.
    const HAND: usize = JOINTS;
    // SAFETY: at set_weapon_model's start: a live corrector, and where its gun's model instance is, held there. The corrector
    // takes a reference of the new one before it lets the old one go: they may be one.
    unsafe {
        let told = site::finger_ik_gun::arguments(ctx).expect("ik: the arguments");
        let corrector = told.corrector().expect("ik: a corrector");
        let instance = told.model().and_then(|slot| slot.instance()).expect("ik: a gun's model");
        Model::of(instance.render()).hold();
        let old = corrector.instance();
        corrector.set_instance(Some(instance));
        if let Some(old) = old {
            Model::of(old.render()).release();
        }
        let mut found = [[[None; JOINTS + 1]; Grip::ALL.len()]; HANDS];
        for (Hold { side, part, grip }, locator) in holds(instance, Hold::named) {
            let part = match part {
                Part::Finger(joint) => joint,
                Part::Hand => HAND,
            };
            found[side as usize][grip as usize][part].get_or_insert(locator);
        }
        for (side, grips) in found.iter().enumerate() {
            // a grip the gun has whole; the idle one for one it does not have
            let whole = grips.map(|places| places.iter().all(Option::is_some));
            for grip in Grip::ALL {
                let set = fingers_of(corrector, side).0.sets().at(grip as usize);
                let from = [grip, Grip::Idle].into_iter().find(|&grip| whole[grip as usize]);
                let made = from.map(|grip| {
                    let place = |at: usize| {
                        let locator = grips[grip as usize][at].expect("ik: a whole grip");
                        locator.offset().cast::<Matrix>().read_unaligned()
                    };
                    fingers::set(&place(HAND), &array::from_fn(place))
                });
                write_set(set, made.as_ref());
            }
        }
    }
}

/// The fingers do something else.
pub fn fingers_go_to(ctx: &mut Context<'_>) {
    use site::finger_ik_goes as at;
    // SAFETY: at set_target's start: EAX the hand, EDI the time, a live corrector and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("ik: the arguments");
        let target = fingers::Target::of(read(told.target())).expect("ik: what fingers do");
        let (_, kept) = fingers_of(told.corrector().expect("ik: a corrector"), at::hand(ctx) as usize);
        kept.go((target, pace(read(told.quick()))), GameTime(at::now(ctx)));
    }
}

/// A clip's mark tells the fingers what to do.
pub fn fingers_told(ctx: &mut Context<'_>) {
    use site::finger_ik_told as at;
    // SAFETY: at on_event's start: EAX the mark, a live corrector, the hand and the time on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("ik: the arguments");
        let does: (fingers::Target, _) = Target::told(at::mark(ctx)).expect("ik: a mark of fingers");
        let (_, kept) = fingers_of(told.corrector().expect("ik: a corrector"), read(told.hand()) as usize);
        kept.go(does, GameTime(read(told.time())));
    }
}

/// The fingers of who holds a gun, at a moment.
pub struct Fingers<'t>([Around<'t>; HANDS]);

/// The fingers of one hand.
struct Around<'t> {
    /// Their places among the matrices of who has the hand.
    joints: &'t [u32; JOINTS],
    stage: Stage<Option<&'t Set>>,
}

impl<'t> Fingers<'t> {
    /// # Safety
    /// `corrector` is alive and has its user, who is drawn on this thread: nobody makes the gun's sets meanwhile.
    unsafe fn of(corrector: raw::FingersCorrector, now: GameTime) -> Self {
        Self(array::from_fn(|side| {
            // SAFETY: the caller's.
            unsafe {
                let (hand, kept) = fingers_of(corrector, side);
                let stage = kept.read().stage(now).map(|target| match target {
                    fingers::Target::Around(grip) => read_set(hand.sets().at(grip as usize)),
                    fingers::Target::Own => None,
                });
                Around { joints: &*hand.bones().cast(), stage }
            }
        }))
    }

    /// Of who holds this; None for what has no corrector of fingers.
    ///
    /// # Safety
    /// As [`Self::of`]'s, for what is held.
    pub(super) unsafe fn around(held: raw::UserAnimations, now: GameTime) -> Option<Self> {
        // SAFETY: the caller's; only what has these methods has a corrector.
        unsafe {
            (read(held.vtable()) == raw::image::FINGER_CORRECTION_VTABLE).then(|| Self::of(held.fingers(), now))
        }
    }

    /// Which bones they are, and which of them are on the gun.
    pub fn bones(&self) -> detail::Fingers {
        let bones = |hand: &Around<'_>| -> BoneSet { hand.joints.iter().map(|&joint| joint as usize + 1).collect() };
        let mut all = detail::Fingers::default();
        for hand in &self.0 {
            let joints = bones(hand);
            all.led = all.led.with(&joints);
            if fingers::on_the_gun(hand.stage).is_some() {
                all.on_the_gun = all.on_the_gun.with(&joints);
            }
        }
        all
    }

    /// Each joint that is on the gun, by the number of its matrix.
    pub fn each_on_the_gun(&self, mut visit: impl FnMut(usize, &Matrix)) {
        for Around { joints, stage } in &self.0 {
            if let Some(stage) = fingers::on_the_gun(*stage) {
                fingers::each_on_the_gun(stage, |at, joint| visit(joints[at] as usize, joint));
            }
        }
    }

    /// Puts them where they are.
    ///
    /// # Safety
    /// `bones` are the matrices of who has them, this thread's alone.
    unsafe fn place(&self, bones: *mut f32) {
        for Around { joints, stage } in &self.0 {
            // SAFETY: the caller's; the joints are the user's (`fingers_user`), so the pose has a matrix for each, no two the same.
            let joints = joints.map(|joint| unsafe { &mut *bones.cast::<Matrix>().add(joint as usize) });
            fingers::place(joints, *stage);
        }
    }
}

/// Puts a figure's fingers around its gun.
pub fn place_fingers(ctx: &mut Context<'_>) {
    // SAFETY: at tick's start: a live corrector, the time and the matrices of its body.
    unsafe {
        let told = site::finger_ik_placed::arguments(ctx).expect("ik: the arguments");
        Fingers::of(told.corrector().expect("ik: a corrector"), GameTime(read(told.time()))).place(told.bones());
    }
}

/// Puts a player's fingers around their gun. Its sets are the same from both views, so none is made anew here. Those on the
/// gun are there since the pose was asked for ([`Fingers::each_on_the_gun`]) and are written once more.
pub fn correct_fingers(ctx: &mut Context<'_>) {
    use site::finger_ik_corrected as at;
    // SAFETY: at correct_fingers' start: ECX what a gun is to who holds it, which has a corrector; the time and the matrices of
    // the player on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("ik: the arguments");
        let corrector = at::clips(ctx).expect("ik: whose fingers").fingers();
        Fingers::of(corrector, GameTime(read(told.time()))).place(told.bones());
    }
}

/// The original leaves out how long a change takes: one that a world brought back went on by the last one's length.
pub fn save_fingers(ctx: &mut Context<'_>) {
    use site::finger_ik_saved as at;
    // SAFETY: at serialize's start: EDI a live corrector, ESI the live writer of the world this thread saves.
    unsafe {
        let corrector = at::corrector(ctx).expect("ik: a corrector");
        let out = Saving::of(at::writer(ctx), c"finger_ik", ctx.thread());
        save::<fingers::Target>(array::from_fn(|side| fingers_of(corrector, side).1), &out);
    }
}

pub fn load_fingers(ctx: &mut Context<'_>) {
    use site::finger_ik_loaded as at;
    // SAFETY: at deserialize's start: ECX a live corrector, EAX the live reader of what this game kept.
    unsafe {
        let corrector = at::corrector(ctx).expect("ik: a corrector");
        let from = RuleReader::from_raw(ctx.thread(), at::reader(ctx));
        load::<fingers::Target>(array::from_fn(|side| fingers_of(corrector, side).1), &from);
    }
}

// ---- the feet ----

/// The clips tell which heel and which toe is on the ground: only the game's own legs asked.
pub fn feet_told(ctx: &mut Context<'_>) {
    // SAFETY: at the listener's start: the event it hears is on the stack.
    unsafe {
        let told = site::leg_ik_told::arguments(ctx).expect("ik: the arguments");
        told.event().expect("ik: a mark of a foot").stop().write(0);
    }
    ctx.set_reg(Reg::Eax, 0);
}
