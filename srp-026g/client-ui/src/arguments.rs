//! Native calls construct arrays and objects incrementally. Each view has
//! its own set of identities. Resolve references when the call is made,
//! after the last write, then hand the player an owned value tree.
#![forbid(unsafe_code)]

use crate::{Error, Result, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::num::NonZeroU32;

pub type Id = NonZeroU32;

pub enum Argument {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Object(Id),
    Array(Id),
}

impl Argument {
    fn bytes(&self) -> usize {
        match self {
            Self::String(value) => value.len(),
            _ => 0,
        }
    }
}

pub enum Write {
    Object(Id),
    Array(Id),
    /// The last native handle was destroyed. Other live containers
    /// may still refer to the object.
    Release(Id),
    Member(Id, String, Argument),
    Element(Id, usize, Argument),
    Append(Id, Argument),
}

enum Container {
    Object(BTreeMap<String, Argument>),
    Array {
        items: Vec<Argument>,
        members: BTreeMap<String, Argument>,
    },
}

/// ExternalInterface lists only carry indexed entries. When a game array
/// also has named fields, send each array in that call as [items, members].
/// The movie reconstructs the arrays before looking up the method. The
/// encoding is out of band so no game-provided key can mark a record.
#[derive(Debug, PartialEq)]
pub(crate) enum Payload {
    Plain(Vec<Value>),
    WithMembers(Vec<Value>),
}

impl Payload {
    pub fn values(&self) -> &[Value] {
        match self {
            Self::Plain(values) | Self::WithMembers(values) => values,
        }
    }

    /// The arguments for a screen, where an array the game only gave
    /// members to is the object it is read as. `None` for an array with
    /// entries of both kinds, which the game never makes.
    pub fn records(&self) -> Option<Cow<'_, [Value]>> {
        fn record(value: &Value) -> Option<Value> {
            let members = |members: &BTreeMap<String, Value>| {
                members
                    .iter()
                    .map(|(name, value)| Some((name.clone(), record(value)?)))
                    .collect::<Option<_>>()
                    .map(Value::Object)
            };
            match value {
                Value::Object(own) => members(own),
                Value::List(parts) => match parts.as_slice() {
                    [Value::List(items), Value::Object(named)] if named.is_empty() => items
                        .iter()
                        .map(record)
                        .collect::<Option<_>>()
                        .map(Value::List),
                    [Value::List(items), Value::Object(named)] if items.is_empty() => {
                        members(named)
                    }
                    _ => None,
                },
                scalar => Some(scalar.clone()),
            }
        }
        match self {
            Self::Plain(values) => Some(Cow::Borrowed(values)),
            Self::WithMembers(values) => values
                .iter()
                .map(record)
                .collect::<Option<_>>()
                .map(Cow::Owned),
        }
    }
}

#[derive(Default)]
pub struct Arguments {
    values: HashMap<Id, Container>,
    released: HashSet<Id>,
    until_collection: usize,
    remaining: Budget,
}

// Bound object graphs as well as collections. A cycle and a small DAG
// with an exponentially large expansion must both decline the view.
const MAX_ITEMS: usize = 131_072;
const MAX_DEPTH: u32 = 48;
pub(crate) const MAX_STRING_BYTES: usize = 16 * 1024 * 1024;

struct Budget {
    items: usize,
    bytes: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            items: MAX_ITEMS,
            bytes: MAX_STRING_BYTES,
        }
    }
}

impl Budget {
    // Reserve the entire write before changing the table. Replacement
    // gives its old text back, including reuse of an allocation address.
    fn reserve(&mut self, items: usize, bytes: usize, old_bytes: usize) -> Result<()> {
        let items = self.items.checked_sub(items).ok_or(Error::Memory)?;
        let bytes = (self.bytes + old_bytes)
            .checked_sub(bytes)
            .ok_or(Error::Memory)?;
        *self = Self { items, bytes };
        Ok(())
    }

    fn string(&mut self, value: &str) -> Result<String> {
        self.bytes = self.bytes.checked_sub(value.len()).ok_or(Error::Memory)?;
        Ok(value.to_owned())
    }
}

impl Arguments {
    // Trace only the released subgraph. Every other object is a root.
    // This also collects cycles of old native arguments. Commands already
    // queued own plain values and never refer back to this table.
    fn collect(&mut self) {
        let mut dead = self.released.clone();
        let mut pending = Vec::new();
        let mut trace = |container: &Container, pending: &mut Vec<Id>| {
            let mut visit = |value: &Argument| {
                if let Argument::Array(id) | Argument::Object(id) = value
                    && dead.remove(id)
                {
                    pending.push(*id);
                }
            };
            let members = match container {
                Container::Object(members) => members,
                Container::Array { items, members } => {
                    items.iter().for_each(&mut visit);
                    members
                }
            };
            members.values().for_each(visit);
        };
        for (id, value) in &self.values {
            if !self.released.contains(id) {
                trace(value, &mut pending);
            }
        }
        while let Some(id) = pending.pop() {
            if let Some(value) = self.values.get(&id) {
                trace(value, &mut pending);
            }
        }
        for id in dead {
            self.released.remove(&id);
            if let Some(old) = self.values.remove(&id) {
                self.remaining.items += 1;
                self.refund(old);
            }
        }
        self.until_collection = self.released.len().max(128);
    }

    fn refund(&mut self, old: Container) {
        let members = match old {
            Container::Object(members) => members,
            Container::Array { items, members } => {
                self.remaining.items += items.len();
                self.remaining.bytes += items.iter().map(Argument::bytes).sum::<usize>();
                members
            }
        };
        self.remaining.items += members.len();
        for (name, value) in members {
            self.remaining.bytes += name.len() + value.bytes();
        }
    }

    pub fn write(&mut self, op: Write) -> Result<()> {
        use Container::{Array, Object};
        if !self.released.is_empty()
            && (self.until_collection == 0
                || self.remaining.items < 256
                || self.remaining.bytes < 65536)
        {
            self.collect();
        }
        match op {
            Write::Release(id) => {
                if self.values.contains_key(&id) && self.released.insert(id) {
                    self.until_collection = self.until_collection.saturating_sub(1);
                }
            }
            // The allocator can hand a later object the same address.
            // Replace the entire record, including any old array length.
            Write::Object(id) => self.new_container(id, Object(BTreeMap::new()))?,
            Write::Array(id) => self.new_container(
                id,
                Array {
                    items: Vec::new(),
                    members: BTreeMap::new(),
                },
            )?,
            Write::Member(id, name, value) => {
                let properties = match self.values.get_mut(&id) {
                    Some(
                        Object(properties)
                        | Array {
                            members: properties,
                            ..
                        },
                    ) => properties,
                    None => return Err(Error::UnknownMemberTarget),
                };
                match properties.get(&name) {
                    Some(old) => self.remaining.reserve(0, value.bytes(), old.bytes())?,
                    None => self.remaining.reserve(1, name.len() + value.bytes(), 0)?,
                }
                properties.insert(name, value);
            }
            Write::Element(id, index, value) => {
                let Some(Array { items, .. }) = self.values.get_mut(&id) else {
                    return Err(Error::UnknownArrayTarget);
                };
                if index >= MAX_ITEMS {
                    return Err(Error::Memory);
                }
                if let Some(old) = items.get(index) {
                    self.remaining.reserve(0, value.bytes(), old.bytes())?;
                } else {
                    let extra = index + 1 - items.len();
                    self.remaining.reserve(extra, value.bytes(), 0)?;
                    if items.try_reserve(extra).is_err() {
                        self.remaining.items += extra;
                        self.remaining.bytes += value.bytes();
                        return Err(Error::Memory);
                    }
                    items.resize_with(index + 1, || Argument::Undefined);
                }
                items[index] = value;
            }
            Write::Append(id, value) => {
                let Some(Array { items, .. }) = self.values.get_mut(&id) else {
                    return Err(Error::UnknownArrayTarget);
                };
                self.remaining.reserve(1, value.bytes(), 0)?;
                items.push(value);
            }
        }
        Ok(())
    }

    fn new_container(&mut self, id: Id, container: Container) -> Result<()> {
        use std::collections::hash_map::Entry;
        match self.values.entry(id) {
            Entry::Vacant(slot) => {
                self.remaining.reserve(1, 0, 0)?;
                slot.insert(container);
            }
            Entry::Occupied(mut slot) => {
                let old = slot.insert(container);
                self.released.remove(&id);
                self.refund(old);
            }
        }
        Ok(())
    }

    pub fn resolve(&self, arguments: &[Argument]) -> Result<Payload> {
        // Most calls (including very large item dictionaries) never need
        // the additional copies in the view. Retry only when an
        // array reachable from this call has a member, e.g. the skill rows
        // created at 0x22487D with id, points, total_points and name.
        match self.expand::<false>(arguments) {
            Err(Error::ArrayMember) => self.expand::<true>(arguments).map(Payload::WithMembers),
            result => result.map(Payload::Plain),
        }
    }

    fn expand<const MEMBERS: bool>(&self, arguments: &[Argument]) -> Result<Vec<Value>> {
        let mut budget = Budget::default();
        arguments
            .iter()
            .map(|arg| self.value::<MEMBERS>(arg, MAX_DEPTH, &mut budget))
            .collect()
    }

    fn properties<const MEMBERS: bool>(
        &self,
        properties: &BTreeMap<String, Argument>,
        depth: u32,
        budget: &mut Budget,
    ) -> Result<Value> {
        let mut out = BTreeMap::new();
        for (key, value) in properties {
            out.insert(
                budget.string(key)?,
                self.value::<MEMBERS>(value, depth, budget)?,
            );
        }
        Ok(Value::Object(out))
    }

    fn value<const MEMBERS: bool>(
        &self,
        arg: &Argument,
        depth: u32,
        budget: &mut Budget,
    ) -> Result<Value> {
        budget.items = budget.items.checked_sub(1).ok_or(Error::Memory)?;
        let next = depth.checked_sub(1).ok_or(Error::Nesting)?;
        Ok(match arg {
            Argument::Undefined => Value::Undefined,
            Argument::Null => Value::Null,
            Argument::Bool(value) => Value::Bool(*value),
            Argument::Number(value) => Value::Number(*value),
            Argument::String(s) => Value::String(budget.string(s)?),
            Argument::Object(id) => {
                let Some(Container::Object(properties)) = self.values.get(id) else {
                    return Err(Error::UnknownObject);
                };
                self.properties::<MEMBERS>(properties, next, budget)?
            }
            Argument::Array(id) => {
                let Some(Container::Array { items, members }) = self.values.get(id) else {
                    return Err(Error::UnknownArray);
                };
                if !MEMBERS && !members.is_empty() {
                    return Err(Error::ArrayMember);
                }
                let mut out = Vec::new();
                for item in items {
                    out.push(self.value::<MEMBERS>(item, next, budget)?);
                }
                if MEMBERS {
                    Value::List(vec![
                        Value::List(out),
                        self.properties::<MEMBERS>(members, next, budget)?,
                    ])
                } else {
                    Value::List(out)
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Argument::{Array, Object};

    #[test]
    fn released_children_live_with_their_parent_and_cycles_are_reclaimed() {
        let mut args = Arguments::default();
        let row = Id::new(1).unwrap();
        let list = Id::new(2).unwrap();
        args.write(Write::Object(row)).unwrap();
        args.write(Write::Array(list)).unwrap();
        args.write(Write::Append(list, Object(row))).unwrap();
        args.write(Write::Member(
            row,
            "name".into(),
            Argument::String("Кіт".into()),
        ))
        .unwrap();
        args.write(Write::Release(row)).unwrap();
        args.collect();
        assert!(args.resolve(&[Array(list)]).is_ok());
        args.write(Write::Member(row, "back".into(), Array(list)))
            .unwrap();
        args.write(Write::Release(list)).unwrap();
        args.collect();
        assert!(args.values.is_empty());
        assert_eq!(args.remaining.items, MAX_ITEMS);
        assert_eq!(args.remaining.bytes, MAX_STRING_BYTES);
    }

    #[test]
    fn limits_cover_the_whole_movie_and_replacements_release_storage() {
        let mut args = Arguments {
            values: HashMap::new(),
            remaining: Budget { items: 5, bytes: 6 },
            ..Default::default()
        };
        let row = Id::new(1).unwrap();
        let list = Id::new(2).unwrap();
        args.write(Write::Object(row)).unwrap();
        args.write(Write::Array(list)).unwrap();
        let member = |s: &str| Write::Member(row, "id".into(), Argument::String(s.into()));
        args.write(member("1234")).unwrap();
        assert!(args.write(member("12345")).is_err());
        assert!(
            args.write(Write::Append(list, Argument::String("x".into())))
                .is_err()
        );
        args.write(member("12")).unwrap();
        args.write(Write::Element(list, 1, Argument::String("34".into())))
            .unwrap();
        assert!(args.write(Write::Append(list, Argument::Null)).is_err());
        args.write(Write::Object(list)).unwrap();
        args.write(Write::Array(row)).unwrap();
        assert_eq!(args.remaining.items, 3);
        assert_eq!(args.remaining.bytes, 6);
    }

    #[test]
    fn native_writes_resolve_on_use_and_reuse_starts_empty() {
        let mut args = Arguments::default();
        let row = Id::new(1).unwrap();
        let list = Id::new(2).unwrap();
        args.write(Write::Object(row)).unwrap();
        args.write(Write::Array(list)).unwrap();
        args.write(Write::Element(list, 1, Object(row))).unwrap();
        args.write(Write::Append(list, Argument::Null)).unwrap();
        args.write(Write::Member(
            row,
            "name".into(),
            Argument::String("Кіт".into()),
        ))
        .unwrap();
        let original = args.resolve(&[Array(list)]).unwrap();
        args.write(Write::Array(list)).unwrap();
        assert_eq!(
            args.resolve(&[Array(list)]).unwrap(),
            Payload::Plain(vec![Value::List(vec![])])
        );
        assert_eq!(
            original,
            Payload::Plain(vec![Value::List(vec![
                Value::Undefined,
                Value::Object(BTreeMap::from([("name".into(), "Кіт".into())])),
                Value::Null
            ])])
        );
        args.write(Write::Object(list)).unwrap();
        assert!(args.resolve(&[Array(list)]).is_err());
    }

    #[test]
    fn skill_rows_preserve_both_kinds_of_array_entry() {
        let mut args = Arguments::default();
        let rows = Id::new(1).unwrap();
        let row = Id::new(2).unwrap();
        args.write(Write::Array(rows)).unwrap();
        args.write(Write::Array(row)).unwrap();
        args.write(Write::Append(rows, Array(row))).unwrap();
        args.write(Write::Append(row, Argument::Bool(true)))
            .unwrap();
        args.write(Write::Member(row, "points".into(), Argument::Number(12.)))
            .unwrap();
        let inner = Value::List(vec![
            Value::List(vec![true.into()]),
            Value::Object(BTreeMap::from([("points".into(), 12u32.into())])),
        ]);
        assert_eq!(
            args.resolve(&[Array(rows)]).unwrap(),
            Payload::WithMembers(vec![Value::List(vec![
                Value::List(vec![inner]),
                Value::Object(BTreeMap::new())
            ])])
        );
        // A row that is both is no record. One with members alone is.
        assert_eq!(args.resolve(&[Array(rows)]).unwrap().records(), None);
        args.write(Write::Array(row)).unwrap();
        args.write(Write::Member(row, "points".into(), Argument::Number(12.)))
            .unwrap();
        let points = Value::Object(BTreeMap::from([("points".into(), 12u32.into())]));
        assert_eq!(
            args.resolve(&[Array(rows)]).unwrap().records().as_deref(),
            Some([Value::List(vec![points])].as_slice())
        );
        args.write(Write::Array(row)).unwrap();
        assert_eq!(args.remaining.bytes, MAX_STRING_BYTES);
        assert_eq!(args.remaining.items, MAX_ITEMS - 3);
        assert!(matches!(
            args.resolve(&[Array(rows)]),
            Ok(Payload::Plain(_))
        ));
    }

    #[test]
    fn missing_cycles_and_unreasonable_arrays_are_not_forwarded() {
        let id = Id::new(1).unwrap();
        let mut args = Arguments::default();
        assert!(args.resolve(&[Object(id)]).is_err());
        args.write(Write::Array(id)).unwrap();
        assert!(
            args.write(Write::Element(id, usize::MAX, Array(id)))
                .is_err()
        );
        args.write(Write::Append(id, Array(id))).unwrap();
        assert!(args.resolve(&[Array(id)]).is_err());
    }
}
