//! One step of the controller: `player_step` 0x7BDA0 and what it calls, each function in the order of the executable's
//! float operations.

// The exe's comparisons are ported as written: `!(a > b)` and `a > b` differ on NaN, as `comiss` branches do.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use engine_math::Vec3;

use super::world::{Footing, Frame, Hit, Shape, SmallRound, Sweep, Taken, WalkerBehaviour, World};
use super::{Controller, Landing, LandingGround, MoveTest, Settings, StepNotes, TINY, TickInput, UP, WallNormal, dims_of, len2};
use crate::{floor, sqrt};

/// The normalisation inlined in `step_jump_forward` (0x7CC93..0x7CDCB): the vector over the size of its largest
/// component first (the first of equal ones in the order x, y, z by the exe's compares), then over its length; (1, 0, 0)
/// only for a vector with no component over 0. There is no least length: a contact the body stands on, whose normal is
/// up but for rounding, gives its rounding's direction (counted: 27 of 155 first air steps of a replayed match differed
/// from the game with the least length of `normalized_safe` here).
fn normalized_by_largest(v: Vec3) -> Vec3 {
    let (ax, ay, az) = (v.x.abs(), v.y.abs(), v.z.abs());
    // 0x7CCD0..0x7CD01: `fcomip` |y| against |x|, then `comiss` |z| against the larger.
    let largest = if ay > ax {
        if az > ay { az } else { ay }
    } else if az > ax {
        az
    } else {
        ax
    };
    // 0x7CD07: `comiss largest, 0; jna` to the fallback (0x7CDB7).
    if !(largest > 0.0) {
        return Vec3::new(1.0, 0.0, 0.0);
    }
    // 0x7CD10..0x7CD35: each component times 1 / largest.
    let s = 1.0 / largest;
    let (x, y, z) = (s * v.x, v.y * s, v.z * s);
    // ORDER (asm 0x7CD39..0x7CD59): (z*z + y*y) + x*x; then 1 / sqrt in x87 at 24 bits, stored as f32 (0x7CD7A).
    let r = 1.0 / sqrt((z * z + y * y) + x * x);
    Vec3::new(r * x, y * r, z * r)
}

/// `normalized_safe` 0x7AA50.
fn normalized_safe(v: Vec3, fallback: Vec3) -> Vec3 {
    let l2 = len2(v);
    if l2.abs() < TINY {
        return fallback;
    }
    let inv = 1.0 / sqrt(l2);
    Vec3::new(v.x * inv, inv * v.y, inv * v.z)
}

/// 0x89B80 for a map face (the root shape no sphere, capsule or multisphere): `n2` the horizontal unit wall normal, `dir` the
/// move's unit direction, `from` the sweep's start, `hp` the hit point, `off` the console's `cc_wall_normal_via_ray_offset`
/// (read at 0x89DCC, 0x89F24 and 0x8A013). Not head-on: one ray shifted `off` toward where the move meets the hit point's
/// height; head-on: two rays shifted `off` either way along the wall, the second against the first's result. Each ray starts
/// 0.5 `dir` before its point and is `dir` long.
fn wall_normal_via_ray<W: World>(world: &W, met: W::Met, n2: Vec3, dir: Vec3, from: Vec3, hp: Vec3, off: f32) -> Vec3 {
    let c = (dir.z * -n2.z + dir.y * -n2.y) + dir.x * -n2.x;
    let start = |u: Vec3, sign: f32| {
        Vec3::new((hp.x + u.x * off * sign) - dir.x * 0.5, (hp.y + u.y * off * sign) - dir.y * 0.5, (hp.z + u.z * off * sign) - dir.z * 0.5)
    };
    let end = |s: Vec3| Vec3::new(dir.x + s.x, dir.y + s.y, dir.z + s.z);
    if !(0.001 > (c - 1.0).abs()) {
        let (dx, dy, dz) = (hp.x - from.x, hp.y - from.y, hp.z - from.z);
        let k = (UP.z * dz + UP.y * dy) + UP.x * dx;
        let p = Vec3::new(UP.x * k + from.x, from.y + UP.y * k, from.z + UP.z * k);
        let e = Vec3::new(hp.x - p.x, hp.y - p.y, hp.z - p.z);
        let l = sqrt((e.z * e.z + e.y * e.y) + e.x * e.x);
        let si = 1.0 / c;
        let v = Vec3::new(((l * dir.x) * si + p.x) - hp.x, ((dir.y * l) * si + p.y) - hp.y, ((dir.z * l) * si + p.z) - hp.z);
        let s = start(normalized_safe(v, Vec3::ZERO), 1.0);
        ray_pick(world, met, s, end(s), n2, dir)
    } else {
        let w = Vec3::new(n2.z * UP.y - n2.y * UP.z, UP.z * n2.x - UP.x * n2.z, UP.x * n2.y - UP.y * n2.x);
        let u = normalized_safe(w, Vec3::ZERO);
        let s1 = start(u, 1.0);
        let r1 = ray_pick(world, met, s1, end(s1), n2, dir);
        let s2 = start(u, -1.0);
        ray_pick(world, met, s2, end(s2), r1, dir)
    }
}

/// `ray_pick` 0x898C0: the ray's face normal made horizontal when it is less head-on than `prev`; a miss keeps `prev`.
fn ray_pick<W: World>(world: &W, met: W::Met, a: Vec3, b: Vec3, prev: Vec3, dir: Vec3) -> Vec3 {
    let Some(rn) = world.look(met, a, b) else { return prev };
    let k = (UP.z * rn.z + UP.y * rn.y) + UP.x * rn.x;
    let m = normalized_safe(Vec3::new(rn.x - UP.x * k, rn.y - UP.y * k, rn.z - UP.z * k), -dir);
    let before = (dir.z * prev.z + dir.y * prev.y) + prev.x * dir.x;
    let now = (dir.y * m.y + dir.z * m.z) + dir.x * m.x;
    if now > before { m } else { prev }
}

/// 0x84E20: `n` tilted about the horizontal to just walkable (`cos_max + 0.001`); a normal along up as it is.
fn limit_walkable(n: Vec3, s: &Settings) -> Vec3 {
    let h = Vec3::new(n.x, 0.0, n.z);
    let hl2 = h.dot(h);
    if hl2 < 1e-12 {
        return n;
    }
    let c = s.max_slope_cos + 0.001;
    UP * c + h * sqrt((1.0 - c * c) / hl2)
}

/// 0x7B7F0: `floor(x * 1000 + 0.5) * 0.001` (proven against the exe in Unicorn).
fn mm(x: f32) -> f32 {
    floor(x * 1000.0 + 0.5) * 0.001
}

/// [`mm`] on each component as the executable holds it. The rounding is not odd (a component at an exact half rounds up),
/// so a world whose z is the executable's negated rounds `-mm(-z)`.
fn to_mm(v: Vec3, frame: Frame) -> Vec3 {
    let z = match frame {
        Frame::Physics => mm(v.z),
        Frame::Map => -mm(-v.z),
    };
    Vec3::new(mm(v.x), mm(v.y), z)
}

/// `get_wall_slide_vector` 0x7AC50 with the live factors.
fn wall_slide(m: Vec3, n: Vec3, s: &Settings) -> Vec3 {
    let l2 = (m.y * m.y + m.z * m.z) + m.x * m.x;
    let inv = 1.0 / sqrt(l2);
    let u = Vec3::new(m.x * inv, inv * m.y, inv * m.z);
    let bf = s.wall_slide_bouncing_factor;
    let c = (n.z * u.z + n.y * u.y) + n.x * u.x;
    let r = Vec3::new((u.x - n.x * c) + n.x * bf, (u.y - n.y * c) + n.y * bf, (u.z - n.z * c) + n.z * bf);
    let inv2 = 1.0 / sqrt((r.z * r.z + r.y * r.y) + r.x * r.x);
    let a = c.abs();
    let t = s.wall_full_slide_dot;
    let k = if t > a { 1.0 } else { (1.0 - a) / (1.0 - t) };
    let l = sqrt(l2);
    Vec3::new(((r.x * inv2) * l) * k, ((r.y * inv2) * l) * k, ((r.z * inv2) * l) * k)
}

/// How a contact under the body carries it (0x84561..0x846A8): by what it is on, and by its slope.
fn footing<W: World>(world: &W, hit: &Hit<W::Met>, s: &Settings) -> Footing {
    let n = hit.normal;
    let surface = world.surface(hit.met);
    match surface.walker {
        WalkerBehaviour::Walk => Footing { normal: UP, firm: true },
        WalkerBehaviour::DontWalk => {
            // 0x84C60: tilted to just too steep; a normal along up as it is.
            let c = s.max_slope_cos - 0.001;
            let h = Vec3::new(n.x, 0.0, n.z);
            let hl2 = h.dot(h);
            let along_up = (n.y - 1.0).abs() < TINY || hl2 < 1e-12;
            Footing { normal: if along_up { n } else { UP * c + h * sqrt((1.0 - c * c) / hl2) }, firm: false }
        }
        WalkerBehaviour::BySlope => {
            let steep = |n: Vec3| s.max_slope_cos > (UP.y * n.y + UP.z * n.z) + UP.x * n.x;
            let normal = if steep(n) { steep_ground(world, hit, surface.round, s) } else { n };
            Footing { normal, firm: !steep(normal) }
        }
    }
}

/// 0x84810: the normal of a steep by-slope hit, looked at again. On a small round primitive (0x8482F..0x8499A: a sphere,
/// a capsule or a cylinder under 0.8 m of radius, [`SmallRound`]) it is tilted to just walkable (0x84E20) for a sphere and
/// for a capsule or a cylinder that lies (`1 - upright` over the callback's +94h, which 0x85176 hands the slope limit's
/// cosine); a capsule that stands keeps it (steep), a cylinder that stands gets the ray's look. Anything else (a face, a
/// box, a larger round shape) gets the ray's look ([`ground_relook`]).
fn steep_ground<W: World>(world: &W, hit: &Hit<W::Met>, round: Option<SmallRound>, s: &Settings) -> Vec3 {
    let n = hit.normal;
    match round {
        Some(SmallRound::Sphere) => limit_walkable(n, s),
        Some(SmallRound::Capsule { upright } | SmallRound::Cylinder { upright }) if 1.0 - upright > s.max_slope_cos => limit_walkable(n, s),
        Some(SmallRound::Capsule { .. }) => n,
        Some(SmallRound::Cylinder { .. }) | None => ground_relook(world, hit, s),
    }
}

/// 0x849BB (0x84810's ray look): a steep hit looked at again by a ray along `-n`, from 0.5 m out along
/// `n` and the ground offset over the hit point, 1 m long. No face met: the ground counts as flat (up). A face flatter than
/// `n` and walkable: `n` tilted to just walkable (0x84E20). Else `n` as it is (steep).
fn ground_relook<W: World>(world: &W, hit: &Hit<W::Met>, s: &Settings) -> Vec3 {
    let n = hit.normal;
    let start = (hit.point + UP * s.ground_normal_via_ray_offset) + n * 0.5;
    let Some(rn) = world.look(hit.met, start, start - n) else { return UP };
    let (ry, ny) = (rn.dot(UP), n.dot(UP));
    if ry > ny && ry > s.max_slope_cos { limit_walkable(n, s) } else { n }
}

impl Controller {
    /// The controller's own capsule (+0x1D0), as its sweeps cast it.
    fn capsule(&self) -> Shape {
        let (radius, half_height) = self.dims;
        Shape::Capsule { radius, half_height }
    }

    /// `need_slide_on_supporting_surface` 0x7BC20.
    fn need_slide(&self, s: &Settings) -> bool {
        let c = (self.contact_normal.y * UP.y + self.contact_normal.z * UP.z) + self.contact_normal.x * UP.x;
        s.max_slope_cos > c || (s.idle_max_slope_cos > c && len2(self.walk).abs() < TINY)
    }

    /// `get_slide_acceleration` 0x7BA30 with `get_slope_slide_vector` 0x7AF00.
    fn slide_acceleration(&self, s: &Settings) -> Vec3 {
        if !self.need_slide(s) {
            return Vec3::ZERO;
        }
        let n = self.contact_normal;
        let dn = -UP;
        let e = (n.y * dn.y + n.z * dn.z) + n.x * dn.x;
        let dh = normalized_safe(Vec3::new(dn.x - n.x * e, dn.y - n.y * e, dn.z - n.z * e), dn);
        let inv = 1.0 / ((dh.z * UP.z + dh.y * UP.y) + dh.x * UP.x).abs();
        let c = (n.y * UP.y + n.z * UP.z) + n.x * UP.x;
        let eh = normalized_safe(Vec3::new(n.x - UP.x * c, n.y - UP.y * c, n.z - UP.z * c), Vec3::ZERO);
        let (g, bf) = (self.gravity, s.slope_slide_bouncing_factor);
        Vec3::new((dh.x * inv + eh.x * bf) * g, (dh.y * inv + eh.y * bf) * g, (dh.z * inv + eh.z * bf) * g) * s.slide_coefficient
    }

    /// `get_corrected_walk_vector` 0x7B840.
    fn corrected_walk(&self, s: &Settings) -> Vec3 {
        let w = self.walk;
        if len2(w).abs() < TINY {
            return w;
        }
        let n = self.contact_normal;
        if !(s.max_slope_cos > (n.y * UP.y + n.z * UP.z) + n.x * UP.x) {
            return w;
        }
        let dn = ((n.x * UP.x) + (n.z * UP.z)) + n.y * UP.y;
        let nh = Vec3::new(n.x - UP.x * dn, n.y - UP.y * dn, n.z - UP.z * dn);
        let inv = 1.0 / sqrt((nh.x * nh.x + nh.z * nh.z) + nh.y * nh.y);
        let hn = nh * inv;
        if 0.0 > ((w.z * hn.z) + (w.y * hn.y)) + (hn.x * w.x) { wall_slide(w, hn, s) } else { w }
    }

    /// One `player_step` of `dt` seconds of a body that does not sprint (the walk branch; a body in a jump is not
    /// handled). Returns what it did. A sprinting body: [`Self::step_as`].
    pub fn step(&mut self, world: &impl World, dt: f32, s: &Settings) -> StepNotes {
        self.step_as(world, dt, s, false)
    }

    /// One `player_step` of `dt` seconds with the controller's sprint byte (+204h, [`TickInput::sprinting`]) as given.
    pub fn step_as<W: World>(&mut self, world: &W, dt: f32, s: &Settings, sprinting: bool) -> StepNotes {
        let mut notes = StepNotes::default();
        if let Some(crouched) = self.new_stance() {
            self.set_crouched(crouched);
        }
        let v = self.velocity;
        let vy = (v.y * UP.y + v.z * UP.z) + v.x * UP.x;
        let slow = s.on_ground_max_vertical_speed > vy.abs();
        let start = self.origin;
        notes.start = start;
        self.pos = start;
        let foot = start - UP * self.d();
        if self.jumping {
            self.air_step(world, dt, s);
            self.stay_somewhere(start);
            notes.airborne = true;
            return notes;
        }
        // can_skip_player_step 0x7C7E0. A part of a tick is asked a part of the tick's walk, and is at rest when its whole
        // tick would be (`docs/notes/fall_damage.md`, "A part of a tick: its least walk and the speed read from it").
        let share = if dt > 0.0 && dt < self.tick { dt / self.tick } else { 1.0 };
        if (len2(self.walk) / (share * share)).abs() < TINY
            && len2(v) == 0.0
            && !self.need_slide(s)
            && !self.ceiling_push_due(s)
            && !self.colliding_with_player
            && self.crouched == self.input_crouch
            && self.slide == Vec3::ZERO
        {
            notes.skipped = true;
            self.walk = Vec3::ZERO;
            return notes;
        }
        let vv = ((v.x * UP.x) + (v.z * UP.z)) + v.y * UP.y;
        let vh = Vec3::new(v.x - vv * UP.x, v.y - vv * UP.y, v.z - vv * UP.z);
        let w = self.walk;
        let wv = ((w.x * UP.x) + (w.z * UP.z)) + w.y * UP.y;
        self.walk = Vec3::new(w.x - wv * UP.x, w.y - wv * UP.y, w.z - wv * UP.z);
        let w = self.walk;
        let s2 = ((w.x * w.x + w.y * w.y) + w.z * w.z) / (dt * dt);
        let mut k = 1.0f32;
        if !(s2.abs() < TINY) && (s.min_walk_speed * s.min_walk_speed > s2) {
            let kk = s.min_walk_speed / sqrt(s2);
            k = kk;
            self.walk = Vec3::new(w.x * kk, w.y * kk, w.z * kk);
        }
        let cw = self.corrected_walk(s);
        let acc = self.slide_acceleration(s);
        let tick = self.tick;
        let a1 = Vec3::new(acc.x * tick, acc.y * tick, acc.z * tick);
        let av = ((a1.y * UP.y) + (a1.z * UP.z)) + a1.x * UP.x;
        let ah = Vec3::new(a1.x - av * UP.x, a1.y - av * UP.y, a1.z - av * UP.z);
        let iv = 1.0 / dt;
        let sl = self.slide;
        let m = Vec3::new(
            tick * ((((cw.x * iv) + vh.x) + ah.x) + sl.x),
            (sl.y + (((cw.y * iv) + vh.y) + ah.y)) * tick,
            (sl.z + (((cw.z * iv) + vh.z) + ah.z)) * tick,
        );
        let rise = self.step_up(s);
        let p0 = self.pos;
        self.step_forward(world, m, self.forward_move_test(s, sprinting), s);
        self.step_down(world, rise, slow, foot, m, p0, a1, dt, s, &mut notes);
        // The origin from the step's share of the tick.
        let al = dt / tick;
        let p = self.pos;
        if k == 1.0 {
            let be = 1.0 - al;
            self.origin = Vec3::new((al * p.x) + (be * start.x), (p.y * al) + (start.y * be), (p.z * al) + (start.z * be));
        } else {
            let pv = ((p.x * UP.x) + (p.z * UP.z)) + p.y * UP.y;
            let ph = p - UP * pv;
            let sv = ((start.y * UP.y) + (start.z * UP.z)) + start.x * UP.x;
            let sh = start - UP * sv;
            let ahk = al / k;
            let bh = 1.0 - ahk;
            let h = Vec3::new(sh.x * bh + ph.x * ahk, sh.y * bh + ph.y * ahk, sh.z * bh + ph.z * ahk);
            let pv2 = ((p.y * UP.y) + (p.z * UP.z)) + UP.x * p.x;
            let be = 1.0 - al;
            self.origin = Vec3::new(
                (((sv * UP.x) * be) + ((pv2 * UP.x) * al)) + h.x,
                (((sv * UP.y) * be) + ((pv2 * UP.y) * al)) + h.y,
                (((sv * UP.z) * be) + ((pv2 * UP.z) * al)) + h.z,
            );
        }
        if let Some(landing) = &mut notes.landing {
            landing.normal = self.contact_normal;
        }
        self.round_to_mm(W::FRAME);
        self.stay_somewhere(start);
        self.walk = Vec3::ZERO;
        notes
    }

    /// The stance the body takes at the start of its next step, if it is another (0x7BDAC..0x7BDE2): down when its logic
    /// asks for the crouch, up when it does not and the body may stand.
    pub fn new_stance(&self) -> Option<bool> {
        match (self.want_crouch, self.crouched) {
            (true, false) => Some(true),
            (false, true) if self.can_stand => Some(false),
            _ => None,
        }
    }

    /// A step that ends nowhere (an infinity or a NaN in the place) did not move the body (`docs/notes/client_patch.md`
    /// section 3.71: a body that went NaN fell for ever in the one game that simulated it).
    fn stay_somewhere(&mut self, start: Vec3) {
        if !self.origin.is_finite() && start.is_finite() {
            self.origin = start;
            self.pos = start;
        }
    }

    /// One step of a body kept across ticks, as the game runs it: the key and the vectors its logic writes before the
    /// step ([`TickInput`]), then [`Self::step`]. Everything else the step reads is what the last step left, so a
    /// reckoning that keeps one `Controller` for a body and calls this each tick walks the game's body: over every traced
    /// whole step of a match in order (8,993 steps in 50 chains of up to 17 s; only what the game's logic wrote between
    /// two steps taken from the trace) the body is the game's to the bit in 42 chains from end to end and within 6 cm in
    /// all (`docs/notes/exactness_rig.md` section 3f). A jump's start (`jumping`, the clip's walk vector) and a
    /// correction of the place stay the caller's writes.
    pub fn tick(&mut self, world: &impl World, dt: f32, s: &Settings, input: TickInput) -> StepNotes {
        self.crouch(input.crouch);
        self.walk = input.walk;
        self.air_control = input.air_control;
        self.step_as(world, dt, s, input.sprinting)
    }

    /// 0x7BD10 (and the same test inline in `step_down`'s tail 0x7E88A and at the head of the push 0x7BAD0): a crouched
    /// body with the key released that may not stand, under a ceiling whose normal is less than
    /// `cc_blocking_ceiling_normal_max_dot` along straight down (0.5 in the game's `startup.cfg`: over 60 degrees off it),
    /// is pushed out from under it. The three places add the products in different orders; with up = (0, 1, 0) each sum
    /// is the same bits.
    fn ceiling_push_due(&self, s: &Settings) -> bool {
        let c = self.ceiling_normal;
        self.crouched
            && !self.input_crouch
            && !self.can_stand
            && s.blocking_ceiling_normal_max_dot > (-c.y * UP.y + -c.z * UP.z) + -c.x * UP.x
    }

    /// `setup_crouch_state` 0x7F1A0: the crouched or standing capsule, its feet kept (the origin moves).
    pub fn set_crouched(&mut self, crouched: bool) {
        let feet = self.origin - UP * self.d();
        self.crouched = crouched;
        self.dims = dims_of(if crouched { self.crouching } else { self.standing });
        self.can_stand = !crouched;
        self.origin = feet + UP * self.d();
    }

    /// The tail's stand test `can_straighten` 0x7F7B0 (read whole: a crouched capsule is tested by the stand tester at
    /// +0x144A0, sweep 0x873C0 read whole, from the collision object's origin +0xB0; its cache 0x87640 keys on `from`): the
    /// crouched capsule swept up by what standing adds; a face met is the ceiling, its normal kept.
    fn stand_test(&mut self, world: &impl World) -> bool {
        // From the origin (where the body was at the tick's start), proven in Unicorn; a miss leaves -up.
        let rise = self.standing.1 - self.crouching.1;
        match self.up_sweep(world, self.origin, rise) {
            Some(n) => {
                self.ceiling_normal = n;
                false
            }
            None => {
                self.ceiling_normal = -UP;
                true
            }
        }
    }

    /// `side_slide_on_low_ceiling` 0x7DF20 (PROVEN in the reading): the walk move turned off the ceiling or the ground, the
    /// less vertical of the two, and slid as on an impassable slope. `n` in/out.
    #[allow(clippy::too_many_arguments)]
    fn low_ceiling_slide(&mut self, world: &impl World, w: Vec3, p1: Vec3, sb: Vec3, dist: f32, step: f32, n: &mut Vec3, cn: Vec3, s: &Settings) -> bool {
        if !s.low_ceiling_slide || ((w.y * w.y + w.z * w.z) + w.x * w.x).abs() < TINY {
            return false;
        }
        let a = ((cn.y * UP.y + cn.z * UP.z) + cn.x * UP.x).abs();
        let b = ((n.y * UP.y + n.z * UP.z) + n.x * UP.x).abs();
        if (a - 1.0).abs() < 1e-5 && (b - 1.0).abs() < 1e-5 {
            return false;
        }
        let m = if b > a { cn } else { *n };
        let inv = 1.0 / sqrt((w.y * w.y + w.z * w.z) + w.x * w.x);
        let bf = s.low_ceiling_slide_bouncing_factor;
        let q = Vec3::new(m.x - (w.x * inv) * bf, m.y - (w.y * inv) * bf, m.z - (w.z * inv) * bf);
        let mut n2 = normalized_safe(q, m);
        let r = self.side_slide_core(world, w, p1, sb, dist, step, &mut n2, s);
        *n = n2;
        r
    }


    /// The air sweepers (proven in Unicorn, 2026-11-05): the full capsule from `from` by `by`, up and down (0x885C0) or
    /// across (0x87B60). The closest contact's fraction and normal.
    fn air_sweep(&self, world: &impl World, from: Vec3, by: Vec3, taken: Taken) -> Option<(f32, Vec3)> {
        world.closest(&Sweep { shape: self.capsule(), from, to: from + by, taken }).map(|hit| (hit.t, hit.normal))
    }

    /// The AIR branch of `player_step` (0x7BF2C): no gravity; the vertical part of the walk vector (the jump clip's root
    /// motion) and the air control move the body: up, then across (sliding on walls), then down.
    fn air_step<W: World>(&mut self, world: &W, dt: f32, s: &Settings) {
        let start = self.origin;
        let tick = self.tick;
        let inv = 1.0 / dt;
        let w = self.walk;
        let a = self.air_control;
        let sv = ((w.y * UP.y + w.z * UP.z) + w.x * UP.x) * inv;
        self.velocity = UP * sv;
        let m = Vec3::new(tick * ((inv * w.x) + a.x), (a.y + w.y * inv) * tick, (a.z + w.z * inv) * tick);
        let vert = (m.y * UP.y + m.z * UP.z) + m.x * UP.x;
        let mut hm = Vec3::new(m.x - vert * UP.x, m.y - vert * UP.y, m.z - vert * UP.z);
        if vert > 0.0 && !(vert.abs() < TINY) {
            // step_jump_up 0x7CFC0.
            let pos = self.pos;
            let t = pos + UP * vert;
            self.pos = match self.air_sweep(world, pos, UP * vert, Taken::Upright) {
                Some((f, _)) => Vec3::new(pos.x * (1.0 - f) + t.x * f, pos.y * (1.0 - f) + t.y * f, pos.z * (1.0 - f) + t.z * f),
                None => t,
            };
        }
        if !(((hm.x * hm.x + hm.z * hm.z) + hm.y * hm.y).abs() < TINY) {
            // step_jump_forward 0x7CB90.
            let pos = self.pos;
            let t = Vec3::new(hm.x + pos.x, pos.y + hm.y, pos.z + hm.z);
            match self.air_sweep(world, pos, hm, Taken::Any) {
                None => self.pos = t,
                Some((f, n)) => {
                    let dn = (n.y * UP.y + n.z * UP.z) + UP.x * n.x;
                    let h = Vec3::new(n.x - UP.x * dn, n.y - UP.y * dn, n.z - UP.z * dn);
                    let h = normalized_by_largest(h);
                    if !s.wall_slide {
                        self.pos = Vec3::new(pos.x * (1.0 - f) + t.x * f, pos.y * (1.0 - f) + t.y * f, pos.z * (1.0 - f) + t.z * f);
                    } else {
                        hm = wall_slide(hm, h, s);
                        if !(((hm.z * hm.z + hm.y * hm.y) + hm.x * hm.x).abs() < TINY) {
                            let t2 = pos + hm;
                            self.pos = match self.air_sweep(world, pos, hm, Taken::Any) {
                                Some((f2, _)) => Vec3::new(pos.x * (1.0 - f2) + t2.x * f2, pos.y * (1.0 - f2) + t2.y * f2, pos.z * (1.0 - f2) + t2.z * f2),
                                None => t2,
                            };
                        }
                    }
                }
            }
        }
        if 0.0 > vert && !(vert.abs() < TINY) {
            // step_jump_down 0x7D0F0.
            let pos = self.pos;
            let t = pos + UP * vert;
            match self.air_sweep(world, pos, UP * vert, Taken::Upright) {
                Some((f, n)) => {
                    self.pos = Vec3::new((t.x * f) + ((1.0 - f) * pos.x), (t.y * f) + (pos.y * (1.0 - f)), (t.z * f) + (pos.z * (1.0 - f)));
                    self.contact_normal = n;
                }
                None => {
                    self.pos = t;
                    self.contact_normal = -UP;
                }
            }
        }
        let al = dt / tick;
        let be = 1.0 - al;
        let p = self.pos;
        self.origin = Vec3::new((be * start.x) + (p.x * al), (p.y * al) + (start.y * be), (p.z * al) + (start.z * be));
        self.round_to_mm(W::FRAME);
        self.walk = Vec3::ZERO;
        self.air_control = Vec3::ZERO;
    }

    /// The step's end rounding of the position and the contact normal ([`to_mm`]).
    fn round_to_mm(&mut self, frame: Frame) {
        self.pos = to_mm(self.pos, frame);
        self.contact_normal = to_mm(self.contact_normal, frame);
    }

    /// `step_up` 0x7C900: the capsule cut from below by the step, its top kept; the rise of its bottom.
    fn step_up(&mut self, s: &Settings) -> f32 {
        let c = self.origin;
        let sum = self.d();
        let top = Vec3::new(UP.x * sum + c.x, c.y + UP.y * sum, c.z + UP.z * sum);
        let half = s.step_height * 0.5;
        let bot = Vec3::new(c.x - UP.x * sum, c.y - UP.y * sum, c.z - UP.z * sum);
        let nh = (self.dims.1 - half).max(0.0);
        let (r, _) = self.dims;
        self.dims = dims_of((r * 2.0, (r + nh) * 2.0));
        let s2 = self.d();
        self.pos = Vec3::new(top.x - s2 * UP.x, top.y - UP.y * s2, top.z - UP.z * s2);
        let b = self.pos - UP * s2 - bot;
        (b.y * UP.y + b.z * UP.z) + b.x * UP.x
    }

    /// The console's move test for the body's stance (+203h): [`MoveTest`].
    pub fn console_move_test(&self, s: &Settings) -> MoveTest {
        let complex = if self.crouched { s.crouch_move_complex_test } else { s.stand_move_complex_test };
        if complex { MoveTest::Complex } else { MoveTest::Simple }
    }

    /// `step_forward_impl`'s move test (0x7D33D): the simple one while the body sprints, else the console's.
    pub fn forward_move_test(&self, s: &Settings, sprinting: bool) -> MoveTest {
        if sprinting { MoveTest::Simple } else { self.console_move_test(s) }
    }

    /// The move sweep `test` from `from` to `to`, through the callback 0x895F0: contacts behind the move at 0 are ignored,
    /// the normal is made horizontal. The fraction and normal.
    pub fn move_sweep(&self, world: &impl World, from: Vec3, to: Vec3, test: MoveTest, s: &Settings) -> Option<(f32, Vec3)> {
        let d = to - from;
        // each test sums the length its own way (0x8655B..0x86581, 0x85C44..0x85C6A)
        let l2 = match test {
            MoveTest::Simple => (d.z * d.z + d.x * d.x) + d.y * d.y,
            MoveTest::Complex => (d.z * d.z + d.y * d.y) + d.x * d.x,
        };
        let inv = 1.0 / sqrt(l2);
        let dir = Vec3::new(d.x * inv, inv * d.y, inv * d.z);
        let (r, hh) = self.dims;
        // Every callback is made with the MAIN start (+70h of 0x894D0: `[ebp+8]` at 0x85F78 / 0x860BD and 0x8632F for the
        // top check's two), which its fraction-0 test (0x896EA..0x8972A) and its wall ray (0x89B80: 0x89C53..0x89CBA) read:
        // `from` below, whatever the shape's own start.
        let sweep = |shape: Shape, own: Vec3, end: Vec3| -> Option<(f32, Vec3, Vec3)> {
            let taken = Taken::Ahead { start: from, ahead: dir };
            let hit = world.closest(&Sweep { shape, from: own, to: end, taken })?;
            let k = (UP.z * hit.normal.z + UP.y * hit.normal.y) + UP.x * hit.normal.x;
            let h = Vec3::new(hit.normal.x - UP.x * k, hit.normal.y - UP.y * k, hit.normal.z - UP.z * k);
            let mut n = normalized_safe(h, -dir);
            let head_on = (dir.z * -n.z + dir.y * -n.y) + dir.x * -n.x;
            if head_on > s.wall_full_slide_dot {
                n = match s.wall_normal {
                    WallNormal::FaceMadeHorizontal => match world.face_normal(hit.met) {
                        Some(normal) => {
                            let face = if normal.dot(hit.normal) < 0.0 { -normal } else { normal };
                            normalized_safe(Vec3::new(face.x, 0.0, face.z), n)
                        }
                        // A primitive has no face: the contact's own normal stays.
                        None => n,
                    },
                    WallNormal::Contact => n,
                    WallNormal::Rays { .. } if world.is_ball(hit.met) => n,
                    WallNormal::Rays { offset } => wall_normal_via_ray(world, hit.met, n, dir, from, hit.point, offset),
                };
            }
            Some((hit.t, n, hit.point))
        };
        if test == MoveTest::Simple {
            return sweep(self.capsule(), from, to).map(|(t, n, _)| (t, n));
        }
        let m = s.move_step_margin;
        // `btCylinderShape::setMargin` (0xA9040, called at 0x85C23) puts the margin on the core and takes it off again,
        // which rounds; the top check's lower cylinder has none of it (0x86234..0x86242).
        let core = |size: f32| (size + m) - m;
        let main = Shape::Cylinder { half_height: core(r + hh), radius: core(r), margin: m };
        let (fmain, nmain, pmain) = sweep(main, from, to)?;
        let hgt = (UP.z * (pmain.z - from.z) + UP.y * (pmain.y - from.y)) + UP.x * (pmain.x - from.x);
        if !(hgt > hh) {
            return Some((fmain, nmain));
        }
        // The top check 0x85F50: the top sphere, then a lower cylinder. Each from the start and to the end moved alike: the
        // sphere's up by the half height (0x85FF4..0x860B1: `(up * hh) + from`, `to + (up * hh)`), the cylinder's down by half
        // the radius (0x8627B..0x86316: `from - ((r * up) * 0.5)`, `to - ((r * up) * 0.5)`).
        let top = sweep(Shape::Sphere { radius: r }, from + UP * hh, to + UP * hh);
        if let Some((f1, _, _)) = top
            && f1 < 1.0
            && !(f1 > fmain)
        {
            return Some((fmain, nmain));
        }
        let lo = from - (UP * r) * 0.5;
        let lo_end = to - (UP * r) * 0.5;
        let low = sweep(Shape::Cylinder { half_height: r * 0.5 + hh, radius: r, margin: m }, lo, lo_end);
        let best = match (top, low) {
            (Some(a), Some(b)) => Some(if b.0 > a.0 { a } else { b }),
            (a, b) => a.or(b),
        };
        match best {
            Some((f, n, _)) if f < 1.0 && f > fmain => Some((f, n)),
            Some((f, _, _)) if f < 1.0 => Some((fmain, nmain)),
            _ => None,
        }
    }

    /// `step_forward` 0x7D590 and `step_forward_impl` 0x7D2A0.
    fn step_forward(&mut self, world: &impl World, m: Vec3, test: MoveTest, s: &Settings) {
        let l2 = (m.y * m.y + m.z * m.z) + m.x * m.x;
        if l2.abs() < TINY {
            return;
        }
        let inv = 1.0 / sqrt(l2);
        let dir0 = Vec3::new(m.x * inv, inv * m.y, inv * m.z);
        let mut m = m;
        for depth in 0..3 {
            let pos = self.pos;
            let t = Vec3::new(pos.x + m.x, pos.y + m.y, pos.z + m.z);
            let d = t - pos;
            if ((d.z * d.z + d.y * d.y) + d.x * d.x).abs() < TINY {
                return;
            }
            let Some((f, n)) = self.move_sweep(world, pos, t, test, s) else {
                self.pos = t;
                return;
            };
            let g = 1.0 - f;
            self.pos = Vec3::new(pos.x * g + t.x * f, pos.y * g + t.y * f, pos.z * g + t.z * f);
            let sv = wall_slide(m, n, s);
            let mut r = Vec3::new(sv.x * g, sv.y * g, sv.z * g);
            let dd = (dir0.y * r.y + dir0.z * r.z) + dir0.x * r.x;
            if 0.0 > dd {
                r = Vec3::new(r.x - dir0.x * dd, r.y - dir0.y * dd, r.z - dir0.z * dd);
            }
            if !s.wall_slide || depth == 2 || ((r.z * r.z + r.y * r.y) + r.x * r.x).abs() < TINY {
                return;
            }
            m = r;
        }
    }

    /// The down sweep 0x84FE0 with its callback 0x84420: the cut capsule from `from` along up by `dist` (negative: down).
    /// The fraction, point and normal of the ground it ends on.
    pub fn down_sweep(&self, world: &impl World, from: Vec3, dist: f32, s: &Settings) -> Option<(f32, Vec3, Vec3)> {
        let to = Vec3::new(UP.x * dist + from.x, UP.y * dist + from.y, UP.z * dist + from.z);
        // 0x85103..0x85125: the start's height along up less the swept capsule's half height along its up axis.
        let floor = ((UP.y * from.y + UP.z * from.z) + UP.x * from.x) - self.dims.1;
        let sweep = Sweep { shape: self.capsule(), from, to, taken: Taken::Ground { floor } };
        let landed = world.ground(&sweep, |hit| footing(world, hit, s))?;
        Some((landed.hit.t, landed.hit.point, landed.footing.normal))
    }

    /// `step_down_sweep_test_impl` 0x7EA80: moves `pos`; what it reports and what it left in the caller's point and normal
    /// ([`DownTest`]).
    #[allow(clippy::too_many_arguments)]
    fn step_down_test(&mut self, world: &impl World, dist: f32, sb: Vec3, w2: f32, p1: Vec3, s: &Settings) -> DownTest {
        let from = self.pos;
        let Some((f, hp, n)) = self.down_sweep(world, from, dist, s) else {
            self.pos = Vec3::new(UP.x * dist + from.x, UP.y * dist + from.y, UP.z * dist + from.z);
            return DownTest::Missed;
        };
        let to = from + UP * dist;
        let g = 1.0 - f;
        let h = Vec3::new(g * from.x + to.x * f, (from.y * g) + to.y * f, (from.z * g) + to.z * f);
        let d = self.d();
        let bh = h - UP * d - sb;
        let rose = (h.y - d * UP.y) > sb.y && ((bh.z * bh.z + bh.y * bh.y) + bh.x * bh.x) > w2;
        if s.prevent_slope_acceleration && rose {
            let k = sqrt(w2 / ((bh.z * bh.z + bh.y * bh.y) + bh.x * bh.x));
            let f2 = Vec3::new(p1.x * (1.0 - k) + from.x * k, p1.y * (1.0 - k) + from.y * k, p1.z * (1.0 - k) + from.z * k);
            return match self.down_sweep(world, f2, dist, s) {
                Some((f, hp, n)) => {
                    let g = 1.0 - f;
                    self.pos = Vec3::new(
                        g * f2.x + (f2.x + UP.x * dist) * f,
                        f2.y * g + (UP.y * dist + f2.y) * f,
                        f2.z * g + (UP.z * dist + f2.z) * f,
                    );
                    DownTest::Hit { point: hp, normal: n }
                }
                None => {
                    self.pos = Vec3::new(UP.x * dist + f2.x, UP.y * dist + f2.y, UP.z * dist + f2.z);
                    // 0x7ED91: the retry's 0x84FE0 wrote nothing (it writes its outs on a hit only, 0x85207..0x852A5) and
                    // its AL is the answer; the first sweep's point and normal stay in the caller's.
                    DownTest::RetryMissed { normal: n }
                }
            };
        }
        self.pos = Vec3::new(g * from.x + (UP.x * dist + from.x) * f, from.y * g + (UP.y * dist + from.y) * f, from.z * g + (UP.z * dist + from.z) * f);
        DownTest::Hit { point: hp, normal: n }
    }

    /// `impassable_slope` 0x7DE10: steeper than the limit and the feet ended higher than at the start.
    fn impassable(&self, n: Vec3, sb: Vec3, s: &Settings) -> bool {
        let c = (n.y * UP.y + n.z * UP.z) + n.x * UP.x;
        if !(s.max_slope_cos > c) {
            return false;
        }
        let d = self.d();
        let p = self.pos;
        let h = (((p.y - d * UP.y) - sb.y) * UP.y + ((p.z - d * UP.z) - sb.z) * UP.z) + ((p.x - d * UP.x) - sb.x) * UP.x;
        if h.abs() < 1e-5 {
            return false;
        }
        h > 0.0
    }

    /// `can_straighten` 0x7EEB0 with the stand-up sweep 0x86BF0 (read whole: the step-cut capsule from `pos` swept up by
    /// the step; its cache 0x86E80 keys on (from, dist, hh) by equality, so it returns what the sweep would).
    fn can_straighten(&self, world: &impl World, sb: Vec3, step: f32) -> bool {
        self.straighten(world, sb, step).is_none()
    }

    /// [`Self::can_straighten`]'s ceiling: the normal of what the rise meets, if anything.
    fn straighten(&self, world: &impl World, sb: Vec3, step: f32) -> Option<Vec3> {
        let d = self.d();
        let p = self.pos;
        let h = (((p.z - d * UP.z) - sb.z) * UP.z + ((p.x - d * UP.x) - sb.x) * UP.x) + UP.y * ((p.y - d * UP.y) - sb.y);
        // `comiss 0, d; jnc`: a NaN goes on to the sweep, as in the exe.
        if 0.0 >= h {
            return None;
        }
        self.up_sweep(world, p, step)
    }

    /// The up sweeps 0x86BF0 / 0x873C0 (read whole) with their callback 0x869D0 (read whole; the exe's own callback judged
    /// 20,162 of 20,162 made hits as this does): the capsule at `from` swept up by `rise`. A hit counts when its point is
    /// not under the top sphere's centre at the sweep's start (the threshold `up . from + hh` is built once, at 0x86CA8 /
    /// 0x87425) and its distance from the axis through `from` is under the radius by 1e-5 or more (an f32 root, compared
    /// with `comiss`). Its normal.
    fn up_sweep(&self, world: &impl World, from: Vec3, rise: f32) -> Option<Vec3> {
        // With up = (0, 1, 0) both wrappers' sums give these bits: the other terms are signed zeros.
        let floor = from.y + self.dims.1;
        world.closest(&Sweep { shape: self.capsule(), from, to: from + UP * rise, taken: Taken::Ceiling { floor } }).map(|hit| hit.normal)
    }

    /// `slide_in_impassable_case_impl` 0x7D660 (the side slide). `n` in/out.
    #[allow(clippy::too_many_arguments)]
    fn side_slide(&mut self, world: &impl World, w: Vec3, p1: Vec3, sb: Vec3, dist: f32, step: f32, n: &mut Vec3, s: &Settings) -> bool {
        if !s.impassable_slope_side_slide || ((w.x * w.x + w.y * w.y) + w.z * w.z).abs() < TINY {
            return false;
        }
        self.side_slide_core(world, w, p1, sb, dist, step, n, s)
    }

    /// `slide_in_impassable_case_impl` 0x7D660.
    #[allow(clippy::too_many_arguments)]
    fn side_slide_core(&mut self, world: &impl World, w: Vec3, p1: Vec3, sb: Vec3, dist: f32, step: f32, n: &mut Vec3, s: &Settings) -> bool {
        let c = (n.x * UP.x + n.z * UP.z) + n.y * UP.y;
        let t = Vec3::new(n.x - UP.x * c, n.y - UP.y * c, n.z - UP.z * c);
        let inv = 1.0 / sqrt((t.z * t.z + t.y * t.y) + t.x * t.x);
        let nh = t * inv;
        let sv = wall_slide(w, nh, s);
        let s2 = (sv.x * sv.x + sv.y * sv.y) + sv.z * sv.z;
        if s2.abs() < TINY {
            return false;
        }
        let q = p1 + sv;
        if len2(q - p1).abs() < TINY {
            self.pos = p1;
            return false;
        }
        // 0x7D864..0x7D88A: the console's test whatever the sprint byte.
        match self.move_sweep(world, p1, q, self.console_move_test(s), s) {
            Some((f, wall)) => {
                // A step down that finds ground below replaces this normal.
                *n = world.slide_normal(*n, wall);
                self.pos = Vec3::new(p1.x * (1.0 - f) + q.x * f, p1.y * (1.0 - f) + q.y * f, p1.z * (1.0 - f) + q.z * f);
            }
            None => self.pos = q,
        }
        // 0x7D96C: the step down writes this slide's own normal (its +20h); with no hit reported (0x7D973) the slide ends
        // there, slid (0x7D9A8), the normal whatever the wall and the step down left in it.
        match self.step_down_test(world, dist, sb, s2, p1, s) {
            DownTest::Missed => return true,
            DownTest::RetryMissed { normal } => {
                *n = normal;
                return true;
            }
            DownTest::Hit { normal, .. } => *n = normal,
        }
        if self.impassable(*n, sb, s) || !self.can_straighten(world, sb, step) {
            return false;
        }
        true
    }

    /// `impassable_slope_down_slide` 0x7DA50. `n` in/out.
    #[allow(clippy::too_many_arguments)]
    fn down_slide(&mut self, world: &impl World, w: Vec3, sb: Vec3, dist: f32, n: &mut Vec3, p1: Vec3, s: &Settings) -> bool {
        if !s.impassable_slope_down_slide {
            return false;
        }
        let c = (n.x * UP.x + n.z * UP.z) + n.y * UP.y;
        let sn = sqrt(1.0 - c * c);
        if sn.abs() < 1e-5 {
            return false;
        }
        let p = self.pos;
        let h = (((p1.y - p.y) * UP.y + (p1.z - p.z) * UP.z) + (p1.x - p.x) * UP.x) + dist;
        let off = s.impassable_slope_down_slide_offset;
        let l = (off - h) / sn;
        let bs = p + *n * off;
        let dn = -UP;
        let e = (n.z * dn.z + n.y * dn.y) + n.x * dn.x;
        let g = normalized_safe(Vec3::new(dn.x - n.x * e, dn.y - n.y * e, dn.z - n.z * e), dn);
        let de = Vec3::new(g.x * l + bs.x, g.y * l + bs.y, g.z * l + bs.z);
        let Some(c2) = world.closest(&Sweep { shape: self.capsule(), from: bs, to: de, taken: Taken::Any }) else { return false };
        let n2 = c2.normal;
        if self.impassable(n2, sb, s) {
            return false;
        }
        let f = c2.t;
        let e = Vec3::new((1.0 - f) * bs.x + de.x * f, bs.y * (1.0 - f) + de.y * f, bs.z * (1.0 - f) + de.z * f);
        let eb = e - UP * self.d();
        if !(((w.z * (eb.z - sb.z) + w.y * (eb.y - sb.y)) + w.x * (eb.x - sb.x)) > 0.0) {
            return false;
        }
        self.pos = e;
        *n = n2;
        true
    }

    /// `step_down` 0x7E1B0 (the live exe's airborne gravity: patch 72, `g * min(dt, tick)`).
    #[allow(clippy::too_many_arguments)]
    fn step_down(&mut self, world: &impl World, step: f32, slow: bool, sb: Vec3, w: Vec3, p1: Vec3, adt: Vec3, dt: f32, s: &Settings, notes: &mut StepNotes) {
        let v = self.velocity;
        // 0x7E4F9 and 0x7E660, in two orders of the products; with up = (0, 1, 0) both are these bits.
        let landing = |on| Some(Landing { on, speed: -((v.y * UP.y + v.z * UP.z) + v.x * UP.x), normal: Vec3::ZERO });
        let tick = self.tick;
        let d0 = if slow {
            -s.additional_down_speed
        } else {
            (((((v.y * UP.y + v.z * UP.z) + adt.y * UP.y) + adt.z * UP.z) + v.x * UP.x) + adt.x * UP.x) * tick
        };
        let dist = d0 - step;
        let w2 = (w.x * w.x + w.y * w.y) + w.z * w.z;
        // 0x7E2BF: its own point and normal are locals the airborne path (0x7E6E6) does not read.
        match self.step_down_test(world, dist, sb, w2, p1, s).hit() {
            None => {
                notes.airborne = true;
                let g = self.gravity;
                let t = dt.min(tick);
                self.velocity = Vec3::new(v.x - (g * UP.x) * t, v.y - (g * UP.y) * t, v.z - (g * UP.z) * t);
            }
            Some((_, mut n)) => {
                let ceiling = self.straighten(world, sb, step);
                let slid = match ceiling {
                    Some(cn) => {
                        self.low_ceiling_slide(world, w, p1, sb, dist, step, &mut n, cn, s)
                    }
                    None => true,
                };
                if !slid {
                    notes.refused = true;
                    notes.ceiling = true;
                    self.pos = sb + UP * self.d();
                } else if self.impassable(n, sb, s)
                    && !{
                        notes.side_slide = self.side_slide(world, w, p1, sb, dist, step, &mut n, s);
                        notes.side_slide
                    }
                    && !{
                        notes.down_slide = self.down_slide(world, w, sb, dist, &mut n, p1, s);
                        notes.down_slide
                    }
                {
                    notes.refused = true;
                    notes.landing = landing(LandingGround::Stopped);
                    self.pos = sb + UP * self.d();
                    self.velocity = Vec3::ZERO;
                } else {
                    self.contact_normal = n;
                    let c = (n.y * UP.y + n.z * UP.z) + n.x * UP.x;
                    if c > s.max_slope_cos {
                        notes.landing = landing(LandingGround::Walkable);
                        self.velocity = Vec3::ZERO;
                    } else {
                        let vh = normalized_safe(v, -UP);
                        if -((n.y * vh.y + n.z * vh.z) + vh.x * n.x) < s.already_sliding_on_slope_dp || len2(v).abs() < 1e-5 {
                            self.update_slide_velocity(adt, sb);
                        } else {
                            notes.landing = landing(LandingGround::Steep);
                            let k = (v.x * n.x + v.y * n.y) + v.z * n.z;
                            self.velocity = Vec3::new(v.x - k * n.x, v.y - k * n.y, v.z - k * n.z);
                        }
                    }
                }
            }
        }
        // The tail: the full capsule again, its bottom kept.
        let b = self.pos - UP * self.d();
        self.dims = dims_of(if self.crouched { self.crouching } else { self.standing });
        let d2 = self.d();
        self.pos = Vec3::new(d2 * UP.x + b.x, d2 * UP.y + b.y, d2 * UP.z + b.z);
        if self.crouched {
            // 0x7E871: the stand test only with the key released; with it held +0x202 stays as the crouch left it (0).
            if !self.input_crouch {
                self.can_stand = self.stand_test(world);
            }
            if self.ceiling_push_due(s) {
                // 0x7BAD0: the horizontal part of the ceiling's normal, times `cc_blocking_ceiling_slide_acceleration`
                // (0x7BBAC); no decay this tick.
                let c = self.ceiling_normal;
                let k = (c.x * UP.x + c.z * UP.z) + c.y * UP.y;
                let push = s.blocking_ceiling_slide_acceleration;
                self.slide = self.slide + Vec3::new(c.x - UP.x * k, c.y - UP.y * k, c.z - UP.z * k) * push;
                return;
            }
        }
        let sl = self.slide;
        if sl != Vec3::ZERO {
            let len = sqrt((sl.x * sl.x + sl.y * sl.y) + sl.z * sl.z);
            // 0x7E9E5: `cc_blocking_ceiling_slide_slowdown` off the speed.
            let slower = len - s.blocking_ceiling_slide_slowdown;
            let k = if slower > 0.0 { slower / len } else { 0.0 };
            self.slide = sl * k;
        }
    }

    /// `update_slide_velocity` 0x7FEA0.
    fn update_slide_velocity(&mut self, a: Vec3, sb: Vec3) {
        let v = self.velocity;
        let a2 = (a.y * a.y + a.z * a.z) + a.x * a.x;
        if !(a2 > 1e-5) && !(len2(v) > 1e-5) {
            return;
        }
        let inv_dt = 1.0 / self.tick;
        let d = self.d();
        let p = self.pos;
        let m = Vec3::new(((p.x - d * UP.x) - sb.x) * inv_dt, ((p.y - d * UP.y) - sb.y) * inv_dt, ((p.z - d * UP.z) - sb.z) * inv_dt);
        let vh = normalized_safe(v, -UP);
        let k = (vh.y * m.y + vh.x * m.x) + vh.z * m.z;
        let pp = vh * k;
        let mh = normalized_safe(m, Vec3::ZERO);
        let n = self.contact_normal;
        if len2(v).abs() >= 1e-5 && !(len2(pp) > len2(v)) {
            if !(0.0 < (mh.x * vh.x + mh.y * vh.y) + mh.z * vh.z) {
                self.velocity = Vec3::ZERO;
            } else {
                let kk = (n.y * pp.y + n.z * pp.z) + n.x * pp.x;
                self.velocity = Vec3::new(pp.x - n.x * kk, pp.y - n.y * kk, pp.z - n.z * kk);
            }
        } else if a2 > 1e-5 {
            let dh = normalized_safe(m - v, Vec3::ZERO);
            let sdot = (a.x * dh.x + dh.y * a.y) + dh.z * a.z;
            if sdot > 0.0 {
                let ah = normalized_safe(a, Vec3::ZERO);
                self.velocity = Vec3::new(ah.x * sdot + v.x, ah.y * sdot + v.y, ah.z * sdot + v.z);
            }
        }
    }
}

/// What `step_down_sweep_test_impl` 0x7EA80 answers, with what it leaves in its caller's point and normal (its outs, which the
/// down sweep 0x84FE0 writes on a hit only).
#[derive(Clone, Copy, Debug, PartialEq)]
enum DownTest {
    /// No hit: the outs untouched.
    Missed,
    /// A hit (AL 1), its point and normal in the outs.
    Hit { point: Vec3, normal: Vec3 },
    /// No hit reported (AL 0 from the retry, 0x7ED18 -> 0x7ED91): the first sweep hit and wrote its point and normal, then the
    /// slope-acceleration retry from nearer the start (0x7ECE8) met nothing. The outs hold the first sweep's; its normal is the
    /// one a caller reads (the side slide's own, 0x7D96C; the point out is read only after a hit).
    RetryMissed { normal: Vec3 },
}

impl DownTest {
    /// The hit it reports (its AL), with its point and normal.
    fn hit(self) -> Option<(Vec3, Vec3)> {
        match self {
            DownTest::Hit { point, normal } => Some((point, normal)),
            DownTest::Missed | DownTest::RetryMissed { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The jump's sideways step makes a hit's horizontal normal unit however short it is: a body that leaves a box's
    /// top meets it with a normal that is up but for rounding, and slides by that rounding's direction as the game does.
    #[test]
    fn a_short_horizontal_normal_is_made_unit_in_the_air() {
        let n = normalized_by_largest(Vec3::new(1.2586433e-5, 0.0, -9.141725e-5));
        assert!((n.length() - 1.0).abs() < 1e-6 && n.y == 0.0, "{n:?}");
        assert!((n.x / n.z - 1.2586433e-5 / -9.141725e-5).abs() < 1e-6, "{n:?}");
        // The least-length rule of the ground's steps would give its fallback here.
        assert_eq!(normalized_safe(Vec3::new(1.2586433e-5, 0.0, -9.141725e-5), Vec3::new(1.0, 0.0, 0.0)), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(normalized_by_largest(Vec3::ZERO), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(normalized_by_largest(Vec3::new(0.0, -3.0, 0.0)), Vec3::new(0.0, -1.0, 0.0));
        // The first of equal components leads: (1, 1, 1) over 1, then over the square root of 3.
        let d = normalized_by_largest(Vec3::new(2.0, -2.0, 2.0));
        assert!((d.x - 0.57735026).abs() < 1e-7 && d.y == -d.x && d.z == d.x, "{d:?}");
    }
}
