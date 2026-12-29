//! The replay movie sorts its deduplicated player rows by team. Ties
//! determine which camera a click on a particular row selects. The two
//! players use different Array.sortOn partition rules. Reproduce the
//! original's order only at this one call, keeping the actual names,
//! reconnect IDs and row objects in the movie.
#![forbid(unsafe_code)]

use crate::Value;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    Ally,
    Enemy,
}

struct Row {
    side: Side,
    index: usize,
}

pub(crate) fn order(args: &[Value]) -> Option<Value> {
    let [Value::List(teams)] = args else {
        return None;
    };
    if teams.len() > ui_abi::REPLAY_SEATS {
        return None;
    }
    let mut rows = teams
        .iter()
        .enumerate()
        .map(|(index, team)| {
            let side = match team {
                Value::Number(1.) => Side::Ally,
                Value::Number(2.) => Side::Enemy,
                _ => return None,
            };
            Some(Row { side, index })
        })
        .collect::<Option<Vec<_>>>()?;
    by_side(&mut rows);
    Some(Value::List(
        rows.into_iter()
            .map(|r| Value::Number(r.index as f64))
            .collect(),
    ))
}

// Array.sortOn at 0x7396C0 calls 0x72B4A0. Short runs use stable
// insertion. Longer runs put the median of the middle, second and
// final keys at the front. Both scans stop on equal keys.
fn by_side(rows: &mut [Row]) {
    let n = rows.len();
    if n <= 9 {
        rows.sort_by_key(|r| r.side);
        return;
    }
    rows.swap(0, n / 2);
    for (a, b) in [(1, n - 1), (1, 0), (0, n - 1)] {
        if rows[b].side < rows[a].side {
            rows.swap(a, b);
        }
    }
    let pivot = rows[0].side;
    let (mut left, mut right) = (1, n - 1);
    loop {
        left += 1;
        right -= 1;
        // The end keys bound both searches even with all keys equal.
        while rows[left].side < pivot {
            left += 1;
        }
        while rows[right].side > pivot {
            right -= 1;
        }
        if left > right {
            break;
        }
        rows.swap(left, right);
    }
    rows.swap(0, right);
    by_side(&mut rows[..right]);
    by_side(&mut rows[left..]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_order_for_tied_rows_on_both_sides_of_the_cutoff() {
        // Recorded from 0x72B4A0 in the original image with Unicorn
        // using a numerical 1/2 comparison and the input slot as payload.
        for (sides, indexes) in [
            ("121212121", &[0, 2, 4, 6, 8, 1, 3, 5, 7][..]),
            ("1111111111", &[6, 1, 8, 7, 5, 0, 4, 3, 2, 9]),
            (
                "1111111122222222",
                &[6, 1, 0, 7, 5, 4, 3, 2, 12, 14, 13, 8, 11, 10, 9, 15],
            ),
            (
                "1212121212121212",
                &[0, 8, 2, 14, 4, 10, 6, 12, 13, 11, 1, 9, 7, 5, 3, 15],
            ),
            (
                "21212121212121212121",
                &[
                    9, 1, 17, 15, 13, 11, 19, 7, 3, 5, 6, 18, 2, 16, 14, 8, 4, 12, 0, 10,
                ],
            ),
            (
                "22222222222222222222",
                &[
                    11, 1, 18, 17, 16, 15, 14, 13, 12, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2, 19,
                ],
            ),
            ("2211212221111", &[9, 12, 2, 3, 11, 5, 10, 6, 8, 7, 0, 4, 1]),
        ] {
            let input = Value::List(
                sides
                    .bytes()
                    .map(|b| Value::Number(f64::from(b - b'0')))
                    .collect(),
            );
            let expected = Value::List(
                indexes
                    .iter()
                    .map(|&i| Value::Number(f64::from(i)))
                    .collect(),
            );
            assert_eq!(order(&[input]), Some(expected), "{sides}");
        }
        assert!(order(&[Value::List(vec![Value::Number(3.)])]).is_none());
        assert!(order(&[Value::List(vec![Value::Number(1.); 21])]).is_none());
    }
}
