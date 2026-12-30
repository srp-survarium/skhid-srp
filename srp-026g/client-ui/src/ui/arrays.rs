//! Array-backed panels, shop lists, data providers and scoreboard order.
use super::*;
use std::cmp::Ordering;

impl View {
    pub(in crate::ui) fn array(&self, values: Vec<V>) -> V {
        self.allocate("Array", Body::Array(values))
    }

    pub(in crate::ui) fn items(&self, target: V) -> Option<Vec<V>> {
        match &self.store.borrow().node(target.id()?).body {
            Body::Array(values) => Some(values.clone()),
            _ => None,
        }
    }

    pub(in crate::ui) fn edit_array<T>(
        &self,
        target: V,
        f: impl FnOnce(&mut Vec<V>) -> T,
    ) -> Reply<T> {
        let id = target.id().ok_or(Fault::Target)?;
        let mut store = self.store.borrow_mut();
        let Body::Array(items) = &mut store.node_mut(id).body else {
            return Err(Fault::Argument);
        };
        Ok(f(items))
    }

    pub(in crate::ui) fn resize_array(&self, target: V, size: usize) -> Reply<()> {
        if size > MAX_LIST {
            return Err(Fault::Limit);
        }
        self.edit_array(target, |items| items.resize(size, Undefined))
    }

    pub(in crate::ui) fn array_method(&self, target: V, method: Name, args: &[V]) -> Reply {
        use strings::relative;
        let a = arg(args, 0);
        let b = arg(args, 1);
        let n = self.edit_array(target, |items| items.len())?;
        match method {
            "pop" => self.edit_array(target, |items| items.pop().unwrap_or_default()),
            "shift" => self.edit_array(target, |items| {
                if items.is_empty() {
                    Undefined
                } else {
                    items.remove(0)
                }
            }),
            "push" | "unshift" => {
                if n + args.len() > MAX_LIST {
                    return Err(Fault::Limit);
                }
                self.edit_array(target, |items| {
                    if method == "push" {
                        items.extend_from_slice(args);
                    } else {
                        items.splice(..0, args.iter().copied());
                    }
                    Number(items.len() as f64)
                })
            }
            "splice" => {
                let from = relative(self.int(a), n);
                let count = if args.len() > 1 {
                    self.int(b).max(0) as usize
                } else {
                    n
                };
                let insert = args.get(2..).unwrap_or_default();
                if n - count.min(n - from) + insert.len() > MAX_LIST {
                    return Err(Fault::Limit);
                }
                let removed = self.edit_array(target, |items| {
                    items
                        .splice(from..(from + count).min(n), insert.iter().copied())
                        .collect()
                })?;
                Ok(self.array(removed))
            }
            "slice" => {
                let from = relative(self.int(a), n);
                let end = if b == Undefined {
                    n
                } else {
                    relative(self.int(b), n)
                };
                let items = self.edit_array(target, |items| items[from..end.max(from)].to_vec())?;
                Ok(self.array(items))
            }
            "indexOf" | "lastIndexOf" => {
                let from = if b == Undefined && method == "lastIndexOf" {
                    n
                } else {
                    relative(self.int(b), n)
                };
                self.edit_array(target, |items| {
                    let i = if method == "indexOf" {
                        items[from..].iter().position(|&x| x == a).map(|i| from + i)
                    } else {
                        items[..(from + 1).min(n)].iter().rposition(|&x| x == a)
                    };
                    Number(i.map_or(-1., |i| i as f64))
                })
            }
            "concat" => {
                let mut out = self.items(target).ok_or(Fault::Argument)?;
                for &element in args {
                    if let Some(items) = self.items(element) {
                        out.extend(items);
                    } else {
                        out.push(element);
                    }
                    if out.len() > MAX_LIST {
                        return Err(Fault::Limit);
                    }
                }
                Ok(self.array(out))
            }
            "join" => {
                let separator = if a == Undefined {
                    Rc::from(",")
                } else {
                    self.describe(a)
                };
                let mut out = String::new();
                for (i, item) in self
                    .items(target)
                    .ok_or(Fault::Argument)?
                    .into_iter()
                    .enumerate()
                {
                    if i != 0 {
                        out.push_str(&separator);
                    }
                    if !item.missing() {
                        out.push_str(&self.describe(item));
                    }
                    if out.len() > MAX_STRING {
                        return Err(Fault::Limit);
                    }
                }
                Ok(self.text(&out))
            }
            "reverse" => {
                self.edit_array(target, |items| items.reverse())?;
                Ok(target)
            }
            "some" | "every" | "forEach" | "filter" | "map" => {
                // A callback can remove items or re-enter this list. Read each
                // position only when visited. New tail items wait for the next call.
                let mut out = Vec::new();
                for i in 0..n {
                    let item = self.edit_array(target, |items| items.get(i).copied())?;
                    let Some(item) = item else {
                        break;
                    };
                    let result = self.call(a, &[item, Number(i as f64), target])?;
                    match method {
                        "some" if self.truth(result) => return Ok(Flag(true)),
                        "every" if !self.truth(result) => return Ok(Flag(false)),
                        "filter" if self.truth(result) => out.push(item),
                        "map" => out.push(result),
                        _ => {}
                    }
                }
                Ok(match method {
                    "some" => Flag(false),
                    "every" => Flag(true),
                    "filter" | "map" => self.array(out),
                    _ => Undefined,
                })
            }
            "sort" | "sortOn" => {
                let mut rows = self.items(target).ok_or(Fault::Argument)?;
                if method == "sort" && self.is_class(a, "Function") {
                    let descending = self.int(b) & 2 != 0;
                    order(&mut rows, |&left, &right| {
                        let compared = self.number(self.call(a, &[left, right])?);
                        Ok(if descending {
                            compared > 0.
                        } else {
                            compared < 0.
                        })
                    })?;
                } else if method == "sort" {
                    let flags = self.int(a);
                    order(&mut rows, |&left, &right| {
                        Ok(self.compare_rows(left, right, flags) == Ordering::Less)
                    })?;
                } else {
                    let names = self.items(a).unwrap_or_else(|| vec![a]);
                    let flags = self.items(b).unwrap_or_else(|| vec![b; names.len()]);
                    order(&mut rows, |&left, &right| {
                        for (i, &key) in names.iter().enumerate() {
                            let comparison = self.compare_rows(
                                self.at(left, key)?,
                                self.at(right, key)?,
                                self.int(arg(&flags, i)),
                            );
                            if comparison != Ordering::Equal {
                                return Ok(comparison == Ordering::Less);
                            }
                        }
                        Ok(false)
                    })?;
                }
                self.edit_array(target, |items| *items = rows)?;
                Ok(target)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }

    fn compare_rows(&self, left: V, right: V, flags: i32) -> Ordering {
        let order = if flags & 16 != 0 {
            self.number(left)
                .partial_cmp(&self.number(right))
                .unwrap_or(Ordering::Equal)
        } else if flags & 1 != 0 {
            self.describe(left)
                .to_lowercase()
                .cmp(&self.describe(right).to_lowercase())
        } else {
            self.describe(left)
                .encode_utf16()
                .cmp(self.describe(right).encode_utf16())
        };
        if flags & 2 != 0 {
            order.reverse()
        } else {
            order
        }
    }
}

/// 0.26g at 0x72B4A0. Equal elements stop both scans. Sorting with a
/// different pivot moves ties in the room list and the scoreboard. Use
/// an explicit work list because a view's comparator can be non-transitive.
pub(crate) fn order<T, E>(
    rows: &mut [T],
    mut less: impl FnMut(&T, &T) -> Result<bool, E>,
) -> Result<(), E> {
    let mut parts = vec![(0, rows.len())];
    while let Some((first, end)) = parts.pop() {
        if end - first <= 9 {
            for j in first + 1..end {
                let mut i = j;
                while i > first && less(&rows[i], &rows[i - 1])? {
                    rows.swap(i, i - 1);
                    i -= 1;
                }
            }
            continue;
        }
        rows.swap(first, first + (end - first) / 2);
        let mut i = first + 1;
        let mut j = end - 1;
        if less(&rows[j], &rows[i])? {
            rows.swap(j, i);
        }
        if less(&rows[first], &rows[i])? {
            rows.swap(first, i);
        }
        if less(&rows[j], &rows[first])? {
            rows.swap(j, first);
        }
        loop {
            i += 1;
            while i < end && less(&rows[i], &rows[first])? {
                i += 1;
            }
            j -= 1;
            while j > first && less(&rows[first], &rows[j])? {
                j -= 1;
            }
            if i > j {
                break;
            }
            rows.swap(i, j);
        }
        rows.swap(first, j);
        parts.push((i.min(end), end));
        parts.push((first, j));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_sorts_keep_equal_rows_and_large_sorts_partition() {
        let mut rows: Vec<_> = (0..9).map(|i| Number(f64::from(i))).collect();
        let original = rows.clone();
        order(&mut rows, |_, _| Reply::Ok(false)).unwrap();
        assert_eq!(rows, original);
        rows.extend(original.into_iter().rev());
        order(&mut rows, |a, b| {
            let (&Number(a), &Number(b)) = (a, b) else {
                unreachable!()
            };
            Reply::Ok(a < b)
        })
        .unwrap();
        for (i, &v) in rows.iter().enumerate() {
            assert_eq!(v, Number((i / 2) as f64));
        }
    }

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
            let mut rows: Vec<_> = (0..sides.len()).map(|i| Number(i as f64)).collect();
            let team = |v: V| match v {
                Number(i) => sides.as_bytes()[i as usize],
                _ => unreachable!(),
            };
            order(&mut rows, |&left, &right| {
                Reply::Ok(team(left) < team(right))
            })
            .unwrap();
            let expected: Vec<_> = indexes.iter().map(|&i| Number(f64::from(i))).collect();
            assert_eq!(rows, expected, "{sides}");
        }
    }
}
