//! Arithmetic as the Direct3D 11.3 functional specification has it: section 3.1 for floats, 22.x for each
//! instruction.
//!
//! The documents fix some results to the bit and give others a tolerance. So a value is two things: the
//! *nominal* one, of a machine that rounds each step to the nearest float and fuses nothing, and the set of
//! everything else that a card which follows the documents may hold in its place. The set is never too small.
//! It can be too large, because two values computed from one another are taken as independent.
//!
//! Two liberties are not carried: which bits a NaN has, and that `min`, `max` and a point sample may pass a
//! denormal on unflushed. No arithmetic instruction can tell either apart.

/// Errors the specification allows, as parts of the result: 2^-21 for `exp`, `rsq`, `rcp` and `log` (22.10.6,
/// 22.10.8, 22.10.18, 22.10.19); one unit in the last place, which is at most 2^-23, for `sqrt` and for the
/// reciprocal inside a division (3.1.3.2).
const LOOSE: f64 = 1.0 / (1 << 21) as f64;
const ONE_ULP: f64 = 1.0 / (1 << 23) as f64;
/// Half a unit in the last place: one correct rounding.
const ROUNDING: f64 = 1.0 / (1 << 24) as f64;
/// `sincos`: absolute, and promised only up to 100 pi (22.10.20).
const SINE_ERROR: f64 = 0.0008;
const SINE_RANGE: f64 = 100.0 * std::f64::consts::PI;

/// A denormal becomes the zero of its sign, before and after every float operation (3.1.3.2).
fn flush(x: f32) -> f32 {
    if x.is_subnormal() {
        0.0_f32.copysign(x)
    } else {
        x
    }
}

/// The floats from `low` to `high`, −0 before +0. Neither end is a NaN or a denormal, and `low` is not after `high`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    low: f32,
    high: f32,
}

impl Interval {
    const ALL: Self = Self {
        low: f32::NEG_INFINITY,
        high: f32::INFINITY,
    };

    pub fn low(self) -> f32 {
        self.low
    }

    pub fn high(self) -> f32 {
        self.high
    }

    fn holds(self, x: f32) -> bool {
        self.low.total_cmp(&x).is_le() && self.high.total_cmp(&x).is_ge()
    }

    /// Holds a zero of either sign.
    fn holds_zero(self) -> bool {
        self.low <= 0.0 && self.high >= 0.0
    }

    fn largest(self) -> f64 {
        f64::from(self.low.abs().max(self.high.abs()))
    }
}

/// Every float a card may hold in one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Floats {
    Nan,
    Numbers { within: Interval, or_nan: bool },
}

impl Floats {
    pub const ANYTHING: Self = Self::Numbers {
        within: Interval::ALL,
        or_nan: true,
    };

    /// 0, or the NaN that all ones read as.
    pub const MASK: Self = Self::Numbers {
        within: Interval {
            low: 0.0,
            high: 0.0,
        },
        or_nan: true,
    };

    pub fn or(self, other: Self) -> Self {
        let mut hull = Hull::default();
        hull.join(self);
        hull.join(other);
        hull.floats()
    }

    pub fn numbers(self) -> Option<Interval> {
        match self {
            Self::Nan => None,
            Self::Numbers { within, .. } => Some(within),
        }
    }

    pub fn may_be_nan(self) -> bool {
        match self {
            Self::Nan => true,
            Self::Numbers { or_nan, .. } => or_nan,
        }
    }

    pub fn may_be_infinite(self) -> bool {
        self.numbers()
            .is_some_and(|n| n.low == f32::NEG_INFINITY || n.high == f32::INFINITY)
    }

    /// Whether a card may hold `x`. Denormals count as the zero they are flushed to.
    pub fn hold(self, x: f32) -> bool {
        if x.is_nan() {
            self.may_be_nan()
        } else {
            self.numbers().is_some_and(|n| n.holds(flush(x)))
        }
    }
}

/// Collects possible results into one set.
#[derive(Clone, Copy, Default)]
struct Hull {
    numbers: Option<Interval>,
    nan: bool,
}

impl Hull {
    fn with(mut self, x: f32) -> Self {
        self.add(x);
        self
    }

    fn add(&mut self, x: f32) {
        let x = flush(x);
        if x.is_nan() {
            self.nan = true;
            return;
        }
        let Interval { low, high } = self.numbers.unwrap_or(Interval { low: x, high: x });
        self.numbers = Some(Interval {
            low: if x.total_cmp(&low).is_lt() { x } else { low },
            high: if x.total_cmp(&high).is_gt() { x } else { high },
        });
    }

    /// Every float within `error` of `exact`, and the one nearest to `exact`.
    fn add_around(&mut self, exact: f64, error: f64) {
        self.add(exact as f32);
        if exact.is_finite() && error > 0.0 {
            self.add(least_float_from(exact - error));
            self.add(greatest_float_to(exact + error));
        }
    }

    fn join(&mut self, other: Floats) {
        if let Some(n) = other.numbers() {
            self.add(n.low);
            self.add(n.high);
        }
        self.nan |= other.may_be_nan();
    }

    fn floats(self) -> Floats {
        match self.numbers {
            Some(within) => Floats::Numbers {
                within,
                or_nan: self.nan,
            },
            None => Floats::Nan,
        }
    }
}

/// The least float that is not below `x`. Beyond the greatest finite one that is an infinity.
fn least_float_from(x: f64) -> f32 {
    let near = x as f32;
    if f64::from(near) < x {
        near.next_up()
    } else {
        near
    }
}

/// The greatest float that is not above `x`; an infinity where `x` is beyond every finite one, for a result
/// that overflows is infinite.
fn greatest_float_to(x: f64) -> f32 {
    let near = x as f32;
    if f64::from(near) > x && near.is_finite() {
        near.next_down()
    } else {
        near
    }
}

/// A float in a running program. `may` holds `nominal`, and no number here is a denormal.
#[derive(Clone, Copy, Debug)]
pub struct Number {
    nominal: f32,
    may: Floats,
}

impl Number {
    /// The same on every card.
    pub fn exact(x: f32) -> Self {
        Self::new(x, Hull::default())
    }

    /// Nothing is promised of it.
    pub fn anything(nominal: f32) -> Self {
        Self {
            nominal: flush(nominal),
            may: Floats::ANYTHING,
        }
    }

    /// `nominal`, or one of `floats`.
    pub fn among(nominal: f32, floats: Floats) -> Self {
        let mut hull = Hull::default();
        hull.join(floats);
        Self::new(nominal, hull)
    }

    /// A number that rounding to either neighbouring float may give.
    pub fn rounded_either_way(exact: f64) -> Self {
        Self::new(
            exact as f32,
            Hull::default()
                .with(greatest_float_to(exact))
                .with(least_float_from(exact)),
        )
    }

    /// `nominal`, or any value from `low` to `high`.
    pub fn between(nominal: f32, low: f32, high: f32) -> Self {
        Self::new(nominal, Hull::default().with(low).with(high))
    }

    fn new(nominal: f32, may: Hull) -> Self {
        Self {
            nominal: flush(nominal),
            may: may.with(nominal).floats(),
        }
    }

    pub fn nominal(self) -> f32 {
        self.nominal
    }

    pub fn may(self) -> Floats {
        self.may
    }

    /// The value, when every card holds the same one.
    pub fn sure(self) -> Option<f32> {
        match self.may {
            Floats::Nan => Some(f32::NAN),
            Floats::Numbers {
                within,
                or_nan: false,
            } if within.low.to_bits() == within.high.to_bits() => Some(within.low),
            Floats::Numbers { .. } => None,
        }
    }

    pub fn negate(self) -> Self {
        Self {
            nominal: -self.nominal,
            may: self.may.map_ends(|n| Interval {
                low: -n.high,
                high: -n.low,
            }),
        }
    }

    pub fn absolute(self) -> Self {
        let ends = |n: Interval| {
            let (a, b) = (n.low.abs(), n.high.abs());
            if n.low.is_sign_negative() && n.high.is_sign_positive() {
                Interval {
                    low: 0.0,
                    high: a.max(b),
                }
            } else {
                Interval {
                    low: a.min(b),
                    high: a.max(b),
                }
            }
        };
        Self {
            nominal: self.nominal.abs(),
            may: self.may.map_ends(ends),
        }
    }

    /// Applies `each` to both ends of a function that never turns, and to the nominal value.
    fn monotone(self, nominal: f32, each: impl Fn(&mut Hull, f32)) -> Self {
        let mut hull = Hull {
            numbers: None,
            nan: self.may.may_be_nan(),
        };
        if let Some(n) = self.may.numbers() {
            each(&mut hull, n.low);
            each(&mut hull, n.high);
        }
        Self::new(nominal, hull)
    }

    /// The same for a function that has no value below zero and may tell −0 from +0.
    fn without_negative(self, nominal: f32, each: impl Fn(&mut Hull, f32)) -> Self {
        let mut hull = Hull {
            numbers: None,
            nan: self.may.may_be_nan(),
        };
        if let Some(n) = self.may.numbers() {
            hull.nan |= n.low < 0.0;
            for zero in [-0.0, 0.0] {
                if n.holds(zero) {
                    each(&mut hull, zero);
                }
            }
            for end in [n.low, n.high] {
                if end > 0.0 {
                    each(&mut hull, end);
                }
            }
        }
        Self::new(nominal, hull)
    }
}

impl Floats {
    fn map_ends(self, ends: impl Fn(Interval) -> Interval) -> Self {
        match self {
            Self::Nan => Self::Nan,
            Self::Numbers { within, or_nan } => Self::Numbers {
                within: ends(within),
                or_nan,
            },
        }
    }
}

/// Two factors, or one with itself: a square is not negative, which two unrelated factors cannot show.
#[derive(Clone, Copy, Debug)]
pub enum Product {
    Of(Number, Number),
    Square(Number),
}

impl Product {
    fn factors(self) -> (Number, Number) {
        match self {
            Self::Of(a, b) => (a, b),
            Self::Square(a) => (a, a),
        }
    }

    fn nominal(self) -> f32 {
        let (a, b) = self.factors();
        flush(a.nominal * b.nominal)
    }

    /// The factors, when every card holds the same ones.
    fn sure(self) -> Option<(f32, f32)> {
        let (a, b) = self.factors();
        Some((a.sure()?, b.sure()?))
    }

    fn may_be_minus_zero(self) -> bool {
        let positive = |n: Number| n.may.numbers().is_some_and(|n| n.low.is_sign_positive());
        match self {
            Self::Square(_) => false,
            Self::Of(a, b) => !(positive(a) && positive(b)),
        }
    }

    /// The products of the ends, least and greatest first, before rounding. Both factors must be finite.
    fn ends(self) -> Option<(f64, f64)> {
        let (a, b) = self.factors();
        let (a, b) = (a.may.numbers()?, b.may.numbers()?);
        let corner = |x: f32, y: f32| f64::from(x) * f64::from(y);
        Some(match self {
            Self::Square(_) if a.holds_zero() => (0.0, a.largest() * a.largest()),
            Self::Square(_) => {
                let (x, y) = (corner(a.low, a.low), corner(a.high, a.high));
                (x.min(y), x.max(y))
            }
            Self::Of(..) => {
                let all = [
                    corner(a.low, b.low),
                    corner(a.low, b.high),
                    corner(a.high, b.low),
                    corner(a.high, b.high),
                ];
                (
                    all.into_iter().fold(f64::INFINITY, f64::min),
                    all.into_iter().fold(f64::NEG_INFINITY, f64::max),
                )
            }
        })
    }
}

/// `mul`.
pub fn multiply(product: Product) -> Number {
    let (a, b) = product.factors();
    let mut hull = Hull {
        numbers: None,
        nan: a.may.may_be_nan() || b.may.may_be_nan(),
    };
    if let (Some(x), Some(y)) = (a.may.numbers(), b.may.numbers()) {
        match product {
            Product::Square(_) => {
                hull.add(x.low * x.low);
                hull.add(x.high * x.high);
                if x.holds_zero() {
                    hull.add(0.0);
                }
            }
            Product::Of(..) => {
                for p in [x.low, x.high] {
                    for q in [y.low, y.high] {
                        hull.add(p * q);
                        // Beside an infinity that a zero turns into a NaN lie finite numbers of its sign.
                        if (p * q).is_nan()
                            && (p.is_infinite() && x.low != x.high
                                || q.is_infinite() && y.low != y.high)
                        {
                            hull.add(0.0_f32.copysign(p.signum() * q.signum()));
                        }
                    }
                }
                hull.nan |= x.holds_zero() && b.may.may_be_infinite()
                    || y.holds_zero() && a.may.may_be_infinite();
            }
        }
    }
    Number::new(product.nominal(), hull)
}

/// `add`.
pub fn add(a: Number, b: Number) -> Number {
    let mut hull = Hull {
        numbers: None,
        nan: a.may.may_be_nan() || b.may.may_be_nan(),
    };
    if let (Some(x), Some(y)) = (a.may.numbers(), b.may.numbers()) {
        for p in [x.low, x.high] {
            for q in [y.low, y.high] {
                hull.add(p + q);
            }
        }
    }
    Number::new(a.nominal + b.nominal, hull)
}

/// `div`: at once, or as the product with a reciprocal that may be off by one unit in the last place (3.1.3.2).
pub fn divide(a: Number, b: Number) -> Number {
    let nominal = a.nominal / b.nominal;
    let mut hull = Hull {
        numbers: None,
        nan: a.may.may_be_nan() || b.may.may_be_nan(),
    };
    let (Some(x), Some(y)) = (a.may.numbers(), b.may.numbers()) else {
        return Number::new(nominal, hull);
    };
    hull.nan |=
        x.holds_zero() && y.holds_zero() || a.may.may_be_infinite() && b.may.may_be_infinite();
    if y.low.is_sign_negative() && y.high.is_sign_positive() {
        hull.join(Floats::Numbers {
            within: Interval::ALL,
            or_nan: false,
        });
        return Number::new(nominal, hull);
    }
    for p in [x.low, x.high] {
        for q in [y.low, y.high] {
            hull.add(p / q);
            if p.is_infinite() && q.is_infinite() && x.low != x.high {
                hull.add(p.signum() / q);
            }
            let quotient = f64::from(p) / f64::from(q);
            if quotient.is_finite() && q.abs() != 1.0 {
                hull.add((quotient * (1.0 - ONE_ULP)) as f32);
                hull.add((quotient * (1.0 + ONE_ULP)) as f32);
            }
            // The reciprocal of a divisor this large may be a denormal, which is flushed (22.10.2).
            let reciprocal = f64::from(q).recip().abs() * (1.0 - ONE_ULP);
            if q.is_finite() && reciprocal < f64::from(f32::MIN_POSITIVE) {
                hull.add(p * 0.0_f32.copysign(q));
            }
        }
    }
    Number::new(nominal, hull)
}

/// The most terms one instruction adds: `dp4`.
const TERMS: usize = 4;

/// `mad`, `dp2`, `dp3`, `dp4`: the products and then `rest`, summed in this order for the nominal value.
///
/// A card may fuse them or sum in another order; the result must be no worse than that of the worst order of
/// single steps (3.1.3.2).
pub fn sum<const N: usize>(products: [Product; N], rest: Option<Number>) -> Number {
    const { assert!(N > 0 && N <= TERMS) };
    let mut nominal = products[0].nominal();
    for term in products[1..]
        .iter()
        .map(|p| p.nominal())
        .chain(rest.map(|r| r.nominal))
    {
        nominal = flush(nominal + term);
    }
    let mut terms = [(0.0, 1.0); TERMS];
    let mut count = 0;
    for term in products
        .iter()
        .map(|p| p.sure())
        .chain(rest.map(|r| r.sure().map(|r| (r, 1.0))))
    {
        let Some(term) = term else {
            return sum_of_ranges(nominal, products, rest);
        };
        terms[count] = term;
        count += 1;
    }
    sum_of_sure(nominal, &terms[..count])
}

fn sum_of_sure(nominal: f32, terms: &[(f32, f32)]) -> Number {
    let mut rounded = [0.0; TERMS];
    let (mut given, mut overflows) = (true, false);
    let (mut exact, mut size) = (0.0, 0.0);
    for (slot, &(a, b)) in rounded.iter_mut().zip(terms) {
        *slot = flush(a * b);
        let finite = a.is_finite() && b.is_finite();
        given &= finite;
        overflows |= finite && slot.is_infinite();
        exact += f64::from(a) * f64::from(b);
        size += (f64::from(a) * f64::from(b)).abs();
    }
    if !given && !overflows {
        // An infinity or a NaN among the factors decides every order alike.
        return Number::exact(nominal);
    }
    let mut hull = Hull::default();
    each_order(rounded, terms.len(), &mut |sum| hull.add(sum));
    let Hull {
        numbers: Some(Interval { low, high }),
        nan: false,
    } = hull
    else {
        return Number::anything(nominal);
    };
    if low.is_infinite() || high.is_infinite() {
        // An overflow on the way may be kept, held at the greatest float, or avoided by more range.
        return Number::anything(nominal);
    }
    let worst = (f64::from(low) - exact)
        .abs()
        .max((f64::from(high) - exact).abs());
    if worst > 0.0 {
        // `exact` is itself rounded, to 53 bits.
        hull.add_around(exact, worst + size * f64::EPSILON * 4.0);
    }
    Number::new(nominal, hull)
}

/// Calls `take` with the sum of the first `count` terms for every order of single additions.
fn each_order(terms: [f32; TERMS], count: usize, take: &mut impl FnMut(f32)) {
    if count == 1 {
        return take(terms[0]);
    }
    for a in 0..count {
        for b in a + 1..count {
            let mut left = terms;
            left[a] = flush(terms[a] + terms[b]);
            left[b] = terms[count - 1];
            each_order(left, count - 1, take);
        }
    }
}

fn sum_of_ranges<const N: usize>(
    nominal: f32,
    products: [Product; N],
    rest: Option<Number>,
) -> Number {
    let factors = || {
        products
            .into_iter()
            .map(Product::factors)
            .flat_map(|(a, b)| [a, b])
            .chain(rest)
    };
    if factors().any(|n| n.may == Floats::Nan) {
        return Number::exact(f32::NAN);
    }
    if factors().any(|n| n.may.may_be_infinite()) {
        return Number::anything(nominal);
    }
    let (mut low, mut high, mut size) = (0.0, 0.0, 0.0);
    // No term is below zero; every term may be −0.
    let (mut positive, mut minus_zero) = (true, true);
    let mut term = |l: f64, h: f64, may_be_minus_zero: bool| {
        low += l;
        high += h;
        size += l.abs().max(h.abs());
        positive &= l >= 0.0;
        minus_zero &= may_be_minus_zero;
    };
    for product in products {
        if let Some((l, h)) = product.ends() {
            term(l, h, product.may_be_minus_zero());
        }
    }
    if let Some(n) = rest.and_then(|r| r.may.numbers()) {
        term(
            f64::from(n.low),
            f64::from(n.high),
            n.low.is_sign_negative(),
        );
    }
    if size >= f64::from(f32::MAX) {
        return Number::anything(nominal);
    }
    // Each term passes at most one rounding a step, and a step may flush a denormal.
    let steps = (N + usize::from(rest.is_some())) as f64;
    let error = steps * (ROUNDING * size * (1.0 + 1e-6) + f64::from(f32::MIN_POSITIVE));
    let mut hull = Hull {
        numbers: None,
        nan: factors().any(|n| n.may.may_be_nan()),
    };
    // No order of terms that are not negative gives a negative sum, and −0 comes only of nothing but −0.
    hull.add(if positive {
        least_float_from((low - error).max(0.0))
    } else {
        least_float_from(low - error)
    });
    if positive && minus_zero {
        hull.add(-0.0);
    }
    hull.add(greatest_float_to(high + error));
    Number::new(nominal, hull)
}

/// `min` and `max` give the other operand for a NaN. Which zero they give for −0 and +0 is left open; the
/// nominal one is IEEE 754's (3.1.3.2).
fn pick(a: Number, b: Number, first: impl Fn(f32, f32) -> bool) -> Number {
    let one = |x: f32, y: f32| {
        if y.is_nan() || !x.is_nan() && first(x, y) {
            x
        } else {
            y
        }
    };
    let mut hull = Hull {
        numbers: None,
        nan: a.may.may_be_nan() && b.may.may_be_nan(),
    };
    if let (Some(x), Some(y)) = (a.may.numbers(), b.may.numbers()) {
        hull.add(one(x.low, y.low));
        hull.add(one(x.high, y.high));
        if x.holds_zero() && y.holds_zero() {
            for zero in [-0.0, 0.0] {
                if x.holds(zero) || y.holds(zero) {
                    hull.add(zero);
                }
            }
        }
    }
    for (kept, other) in [(a, b), (b, a)] {
        if let (Some(n), true) = (kept.may.numbers(), other.may.may_be_nan()) {
            hull.add(n.low);
            hull.add(n.high);
        }
    }
    Number::new(one(a.nominal, b.nominal), hull)
}

/// `min`.
pub fn least(a: Number, b: Number) -> Number {
    pick(a, b, |x, y| x.total_cmp(&y).is_le())
}

/// `max`.
pub fn greatest(a: Number, b: Number) -> Number {
    pick(a, b, |x, y| x.total_cmp(&y).is_ge())
}

/// `_sat`: `min(1, max(0, x))`, so a NaN becomes 0 (22.19.1).
pub fn saturate(x: Number) -> Number {
    least(Number::exact(1.0), greatest(Number::exact(0.0), x))
}

/// `exp`: 2^x, and exactly 1 for a zero.
pub fn exponential(x: Number) -> Number {
    let exact = |x: f32| f64::from(x).exp2();
    let zero = x.may.numbers().is_some_and(|n| n.largest() == 0.0);
    let error = if zero { 0.0 } else { LOOSE };
    x.monotone(exact(x.nominal) as f32, |hull, x| {
        hull.add_around(exact(x), exact(x) * error)
    })
}

/// `log`: base 2. The tolerance is absolute from 0.5 to 2 and relative elsewhere.
pub fn logarithm(x: Number) -> Number {
    let exact = |x: f32| f64::from(x).log2();
    x.without_negative(exact(x.nominal) as f32, |hull, x| {
        let y = exact(x);
        hull.add_around(y, LOOSE * y.abs().max(1.0));
    })
}

/// `sqrt`.
pub fn square_root(x: Number) -> Number {
    let exact = |x: f32| f64::from(x).sqrt();
    x.without_negative(x.nominal.sqrt(), |hull, x| {
        hull.add_around(exact(x), exact(x) * ONE_ULP)
    })
}

/// `rsq`: an infinity of the operand's sign for a zero.
pub fn reciprocal_square_root(x: Number) -> Number {
    // The root of −0 is −0, and one over it −∞.
    let exact = |x: f32| 1.0 / f64::from(x).sqrt();
    x.without_negative(exact(x.nominal) as f32, |hull, x| {
        hull.add_around(exact(x), exact(x) * LOOSE)
    })
}

/// `rcp`, of shader model 5.
pub fn reciprocal(x: Number) -> Number {
    if x.may
        .numbers()
        .is_some_and(|n| n.low.is_sign_negative() && n.high.is_sign_positive())
    {
        let all = Hull {
            numbers: Some(Interval::ALL),
            nan: x.may.may_be_nan(),
        };
        return Number::new(1.0 / x.nominal, all);
    }
    let exact = |x: f32| 1.0 / f64::from(x);
    x.monotone(1.0 / x.nominal, |hull, x| {
        hull.add_around(exact(x), exact(x).abs() * LOOSE)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    /// `round_ne`: to the nearest, a half to the even one.
    NearestEven,
    /// `round_ni`.
    Down,
    /// `round_pi`.
    Up,
    /// `round_z`.
    TowardsZero,
}

impl Rounding {
    fn of(self, x: f32) -> f32 {
        match self {
            Self::NearestEven => x.round_ties_even(),
            Self::Down => x.floor(),
            Self::Up => x.ceil(),
            Self::TowardsZero => x.trunc(),
        }
    }
}

pub fn round(x: Number, how: Rounding) -> Number {
    x.monotone(how.of(x.nominal), |hull, x| hull.add(how.of(x)))
}

/// `frc`. A tiny negative number less its floor rounds to 1, but the table of results ends below 1 (22.10.7);
/// both are possible, and the greatest float below 1 is nominal.
pub fn fraction(x: Number) -> Number {
    const BELOW_ONE: f32 = 1.0_f32.next_down();
    let one = |x: f32| (x - x.floor()).min(BELOW_ONE);
    let nominal = if x.nominal.is_finite() {
        one(x.nominal)
    } else {
        f32::NAN
    };
    let mut hull = Hull {
        numbers: None,
        nan: x.may.may_be_nan() || x.may.may_be_infinite(),
    };
    if let Some(n) = x.may.numbers() {
        let whole = n.low.is_finite() && n.low.floor() == n.high.floor();
        for end in [n.low, n.high] {
            if whole {
                hull.add(end - end.floor());
                hull.add(one(end));
            }
        }
        if !whole && (n.low.is_finite() || n.high.is_finite() || n.low != n.high) {
            hull.add(0.0);
            hull.add(1.0);
        }
    }
    Number::new(nominal, hull)
}

/// `sincos`.
pub fn sine_and_cosine(x: Number) -> (Number, Number) {
    let angle = f64::from(x.nominal);
    let sine = wave(x, angle.sin() as f32, std::f64::consts::FRAC_PI_2, |zero| {
        zero
    });
    let cosine = wave(x, angle.cos() as f32, 0.0, |_| 1.0);
    (sine, cosine)
}

/// A wave between −1 and 1 with a crest at `crest` and at each full turn from there. Its value at a zero is
/// exact.
fn wave(x: Number, nominal: f32, crest: f64, at_zero: impl Fn(f32) -> f32) -> Number {
    use std::f64::consts::{PI, TAU};
    if x.sure().is_some_and(|x| !x.is_finite()) {
        return Number::exact(f32::NAN);
    }
    let mut hull = Hull {
        numbers: None,
        nan: x.may.may_be_nan() || x.may.may_be_infinite(),
    };
    if let Some(n) = x.may.numbers() {
        let (low, high) = (f64::from(n.low), f64::from(n.high));
        let passes = |at: f64| ((high - at) / TAU).floor() >= ((low - at) / TAU).ceil();
        if n.largest() == 0.0 {
            hull.add(at_zero(n.low));
            hull.add(at_zero(n.high));
        } else if n.largest() > SINE_RANGE {
            hull.add(-1.0);
            hull.add(1.0);
        } else {
            let (a, b) = ((low - crest).cos(), (high - crest).cos());
            let top = if passes(crest) { 1.0 } else { a.max(b) };
            let bottom = if passes(crest + PI) { -1.0 } else { a.min(b) };
            hull.add(greatest_float_to((top + SINE_ERROR).min(1.0)));
            hull.add(least_float_from((bottom - SINE_ERROR).max(-1.0)));
        }
    }
    Number::new(nominal, hull)
}

/// The outcome of a test: the same on every card, or open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Sure(bool),
    Open { nominal: bool },
}

impl Decision {
    pub fn nominal(self) -> bool {
        match self {
            Self::Sure(it) | Self::Open { nominal: it } => it,
        }
    }

    pub fn is_open(self) -> bool {
        matches!(self, Self::Open { .. })
    }

    /// Of the opposite test.
    pub fn inverted(self) -> Self {
        match self {
            Self::Sure(it) => Self::Sure(!it),
            Self::Open { nominal } => Self::Open { nominal: !nominal },
        }
    }

    fn of(nominal: bool, may_hold: bool, may_fail: bool) -> Self {
        if may_hold && may_fail {
            Self::Open { nominal }
        } else {
            Self::Sure(nominal)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    /// `lt`.
    Less,
    /// `ge`.
    GreaterOrEqual,
    /// `eq`.
    Equal,
    /// `ne`: the only one that holds for a NaN (3.1.3.1).
    NotEqual,
}

pub fn compare(a: Number, b: Number, how: Comparison) -> Decision {
    let nan = a.may.may_be_nan() || b.may.may_be_nan();
    let (mut less, mut not_less, mut equal, mut different) = (false, false, false, false);
    if let (Some(x), Some(y)) = (a.may.numbers(), b.may.numbers()) {
        less = x.low < y.high;
        not_less = x.high >= y.low;
        equal = x.low <= y.high && y.low <= x.high;
        different = !(x.low == x.high && y.low == y.high && x.low == y.low);
    }
    let (p, q) = (a.nominal, b.nominal);
    match how {
        Comparison::Less => Decision::of(p < q, less, not_less || nan),
        Comparison::GreaterOrEqual => Decision::of(p >= q, not_less, less || nan),
        Comparison::Equal => Decision::of(p == q, equal, different || nan),
        Comparison::NotEqual => Decision::of(p != q, different || nan, equal),
    }
}
