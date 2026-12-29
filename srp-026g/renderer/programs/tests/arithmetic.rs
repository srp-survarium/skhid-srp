//! The set of a result must hold what any card may compute. Each test picks operands out of their sets, lets
//! several cards that follow the documents work out the result, and asks for every one of them.

use programs::number::{self, Comparison, Decision, Floats, Number, Product, Rounding};
use proptest::prelude::*;

/// As section 3.1.3.2 has it: a denormal is the zero of its sign.
fn flush(x: f32) -> f32 {
    if x.is_subnormal() {
        0.0_f32.copysign(x)
    } else {
        x
    }
}

/// Floats of every size, with the awkward ones far more often than chance gives them.
fn any_float() -> impl Strategy<Value = f32> {
    let awkward = [
        0.0,
        1.0,
        0.5,
        2.0,
        3.0,
        1.0 + 1.0 / 4096.0,
        f32::MIN_POSITIVE,
        1e-40,
        f32::MAX,
        8.6e37,
        f32::INFINITY,
    ];
    prop_oneof![
        2 => (prop::sample::select(awkward.to_vec()), any::<bool>()).prop_map(|(x, minus)| if minus { -x } else { x }),
        1 => Just(f32::NAN),
        3 => -4.0_f32..4.0,
        2 => any::<u32>().prop_map(f32::from_bits),
    ]
}

/// A number with the value that one card holds in its place.
#[derive(Clone, Copy, Debug)]
struct Held {
    number: Number,
    by_a_card: f32,
}

fn held() -> impl Strategy<Value = Held> {
    (any_float(), any_float(), any::<bool>(), 0.0..1.0_f64).prop_map(
        |(nominal, other, exact, way)| {
            if exact {
                return Held {
                    number: Number::exact(nominal),
                    by_a_card: flush(nominal),
                };
            }
            let number = Number::among(nominal, Number::exact(other).may());
            // Somewhere between the two, counted in floats.
            let place = |x: f32| {
                let bits = x.to_bits() as i32;
                i64::from(if bits < 0 { bits ^ i32::MAX } else { bits })
            };
            let between = place(nominal) + ((place(other) - place(nominal)) as f64 * way) as i64;
            let bits = between as i32;
            let value = f32::from_bits(if bits < 0 { bits ^ i32::MAX } else { bits } as u32);
            let by_a_card = if nominal.is_nan() || other.is_nan() {
                [nominal, other][usize::from(way < 0.5)]
            } else {
                value
            };
            Held {
                number,
                by_a_card: flush(by_a_card),
            }
        },
    )
}

#[track_caller]
fn holds(may: Floats, results: &[f32]) {
    for x in results {
        assert!(
            may.hold(*x),
            "a card may give {x:?}, which is not in {may:?}"
        );
    }
}

/// A result that may be off by `error`, as a card at either end of the tolerance rounds it. The error is kept
/// clear of the tolerance by the rounding itself.
fn off(exact: f64, error: f64) -> [f32; 3] {
    if error == 0.0 || !exact.is_finite() {
        return [exact as f32; 3];
    }
    let inside = error * 0.8;
    [
        exact as f32,
        (exact - inside) as f32,
        (exact + inside) as f32,
    ]
}

/// The floats within one unit in the last place.
fn within_a_unit(exact: f64) -> impl Iterator<Item = f32> {
    let near = exact as f32;
    let unit = f64::from(near.abs().next_up()) - f64::from(near.abs());
    [near, near.next_up(), near.next_down()]
        .into_iter()
        .filter(move |x| (f64::from(*x) - exact).abs() <= unit)
}

/// The sum of the terms in every order of single, rounded additions, and rounded once.
fn sums(terms: &[(f32, f32)]) -> Vec<f32> {
    fn orders(terms: &[f32], all: &mut Vec<f32>) {
        if let [sum] = terms {
            all.push(*sum);
        }
        for a in 0..terms.len() {
            for b in 0..a {
                let mut left = terms.to_vec();
                left[b] = flush(terms[a] + terms[b]);
                left.remove(a);
                orders(&left, all);
            }
        }
    }
    let mut all = Vec::new();
    orders(
        &terms.iter().map(|(a, b)| flush(a * b)).collect::<Vec<_>>(),
        &mut all,
    );
    all.push(
        terms
            .iter()
            .map(|(a, b)| f64::from(*a) * f64::from(*b))
            .sum::<f64>() as f32,
    );
    all
}

const LOOSE: f64 = 1.0 / 2_097_152.0;

proptest! {
    #![proptest_config(ProptestConfig { cases: 20_000, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn two_operands(a in held(), b in held()) {
        let (x, y) = (a.by_a_card, b.by_a_card);
        holds(number::add(a.number, b.number).may(), &[x + y]);
        holds(number::multiply(Product::Of(a.number, b.number)).may(), &[x * y]);
        holds(number::multiply(Product::Square(a.number)).may(), &[x * x]);
        // The other operand for a NaN, and either zero for two.
        let lesser = if x.is_nan() || y < x { y } else { x };
        let greater = if x.is_nan() || y > x { y } else { x };
        let both = |one: f32| if x == 0.0 && y == 0.0 { [x, y] } else { [one; 2] };
        holds(number::least(a.number, b.number).may(), &both(lesser));
        holds(number::greatest(a.number, b.number).may(), &both(greater));
    }

    #[test]
    fn division(a in held(), b in held()) {
        let (x, y) = (a.by_a_card, b.by_a_card);
        let may = number::divide(a.number, b.number).may();
        holds(may, &[x / y]);
        if y != 0.0 && y.is_finite() && y.abs() != 1.0 {
            // Through a reciprocal within one unit in the last place, which may be flushed.
            for reciprocal in within_a_unit(1.0 / f64::from(y)) {
                holds(may, &[x * flush(reciprocal)]);
            }
        }
    }

    #[test]
    fn sums_of_products(t in prop::array::uniform6(held())) {
        let numbers = t.map(|h| h.number);
        let x = t.map(|h| h.by_a_card);
        let products = [Product::Of(numbers[0], numbers[1]), Product::Of(numbers[2], numbers[3])];
        let two = [(x[0], x[1]), (x[2], x[3])];
        holds(number::sum(products, None).may(), &sums(&two));
        let three = [two[0], two[1], (x[4], x[5])];
        holds(number::sum([products[0], products[1], Product::Of(numbers[4], numbers[5])], None).may(), &sums(&three));
        holds(number::sum([products[0]], Some(numbers[4])).may(), &sums(&[two[0], (x[4], 1.0)]));
        holds(number::sum([Product::Square(numbers[0]), products[1]], None).may(), &sums(&[(x[0], x[0]), two[1]]));
    }

    #[test]
    fn one_operand(a in held()) {
        let x = a.by_a_card;
        let exact = f64::from(x);
        let zero = a.number.may().numbers().is_some_and(|n| n.low() == 0.0 && n.high() == 0.0);
        holds(number::saturate(a.number).may(), &[if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }]);
        let power = exact.exp2();
        holds(number::exponential(a.number).may(), &off(power, if zero { 0.0 } else { power * LOOSE }));
        let log = exact.log2();
        holds(number::logarithm(a.number).may(), &off(log, LOOSE * if (0.5..=2.0).contains(&x) { 1.0 } else { log.abs() }));
        holds(number::square_root(a.number).may(), &[x.sqrt()]);
        if x > 0.0 && x.is_finite() {
            holds(number::square_root(a.number).may(), &within_a_unit(exact.sqrt()).collect::<Vec<_>>());
        }
        if x != 0.0 {
            let one_over = 1.0 / exact.sqrt();
            holds(number::reciprocal_square_root(a.number).may(), &off(one_over, one_over * LOOSE));
        }
        holds(number::reciprocal(a.number).may(), &off(1.0 / exact, (1.0 / exact).abs() * LOOSE));
        holds(number::reciprocal(a.number).may(), &[1.0 / x]);
        holds(number::fraction(a.number).may(), &[x - x.floor()]);
        holds(number::round(a.number, Rounding::NearestEven).may(), &[x.round_ties_even()]);
        holds(number::round(a.number, Rounding::Down).may(), &[x.floor()]);
        holds(number::round(a.number, Rounding::Up).may(), &[x.ceil()]);
        holds(number::round(a.number, Rounding::TowardsZero).may(), &[x.trunc()]);
        holds(a.number.negate().may(), &[-x]);
        holds(a.number.absolute().may(), &[x.abs()]);
        let (sine, cosine) = number::sine_and_cosine(a.number);
        if x.abs() < 314.0 {
            let error = if x == 0.0 { 0.0 } else { 0.0008 };
            let bounded = |wave: f64| off(wave, error).map(|x| x.clamp(-1.0, 1.0));
            holds(sine.may(), &bounded(exact.sin()));
            holds(cosine.may(), &bounded(exact.cos()));
        } else {
            let any = if x.is_finite() { [-1.0, 1.0] } else { [f32::NAN; 2] };
            holds(sine.may(), &any);
            holds(cosine.may(), &any);
        }
    }

    #[test]
    fn comparisons(a in held(), b in held()) {
        let (x, y) = (a.by_a_card, b.by_a_card);
        let ways = [
            (Comparison::Less, x < y),
            (Comparison::GreaterOrEqual, x >= y),
            (Comparison::Equal, x == y),
            (Comparison::NotEqual, x != y),
        ];
        for (how, outcome) in ways {
            if let Decision::Sure(it) = number::compare(a.number, b.number, how) {
                prop_assert_eq!(it, outcome, "{:?}", how);
            }
        }
    }

    /// The set may be wide only where the documents or the operands leave something open.
    #[test]
    fn exact_operands_give_tight_sets(a in 0.001_f32..1000.0, b in 0.001_f32..1000.0) {
        let (x, y) = (Number::exact(a), Number::exact(b));
        prop_assert_eq!(number::add(x, y).sure(), Some(a + b));
        prop_assert_eq!(number::multiply(Product::Of(x, y)).sure(), Some(a * b));
        prop_assert_eq!(number::least(x, y).sure(), Some(a.min(b)));
        let width = |n: Number| {
            let within = n.may().numbers().unwrap();
            f64::from(within.high() - within.low()) / f64::from(n.nominal())
        };
        prop_assert!(width(number::divide(x, y)) < 5e-7);
        prop_assert!(width(number::sum([Product::Of(x, y)], Some(y))) < 5e-7);
        prop_assert!(width(number::reciprocal_square_root(x)) < 1.3e-6);
    }
}
