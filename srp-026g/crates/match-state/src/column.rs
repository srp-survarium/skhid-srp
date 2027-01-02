//! The storage of every kind of thing: rows of plain data in dense columns of a stated bound.
//!
//! - A [`Row`] is plain data: `Copy`, no pointer, no `Drop`, the same size and alignment on the
//!   32-bit game and a 64-bit host (no `usize`, no `u64`). [`row!`](crate::row) declares one and asserts its
//!   size, its alignment and that it has no padding.
//! - A [`Column`] holds one row for each id of its table. A pass that reads some fields of a kind
//!   reads their column alone; a column written through `&mut` marks itself changed.
//! - [`table!`](crate::table) declares the columns of a kind whose number changes (bullets, zones): one
//!   length for all of them, a push that says [`Full`] at the bound, an ordered remove.
//!   [`sorted!`](crate::sorted) declares those of what few things of another kind have (a thrown
//!   grenade's fuse): one row an owner, in the owners' order, found by a binary search.
//!   [`grouped!`](crate::grouped) declares those of what an owner has several of (a body part's
//!   affects): an owner's rows lie together, in the order they came.
//!   [`fixed!`](crate::fixed) declares the columns of a kind that has every id always (the places).
//! - [`Keep`] is the copy: a kept world is every column's live rows copied
//!   (`copy_from_slice`: one `memcpy` a column), and a restore is the same copy back.
//!
//! # What a pass takes
//!
//! A pass of the simulation takes the columns it reads as [`Rows`] and those it writes as
//! [`RowsMut`]: the live rows of one column ([`Column::live`], [`Column::live_mut`]), indexed
//! by the table's id and a slice besides. It never takes a table or a world. Two columns of a
//! table are two fields, so one pass can write a bullet's `flight` while another reads its
//! `power`, on two cores. Which rows a table has (a push, a remove, a sorted insert) is changed
//! through the table alone, between passes: its columns never differ in length.
//!
//! Nothing here allocates, and no index is a bare integer.

use core::marker::PhantomData;
use core::mem::MaybeUninit;
use core::ops::{Deref, DerefMut, Index as At, IndexMut as AtMut};

use crate::id::Index;

/// Plain data a column holds: a copy of it is a copy of its bytes.
pub trait Row: Copy + PartialEq + 'static {
    /// What a row is before anything wrote it.
    const EMPTY: Self;
}

macro_rules! plain_rows {
    ($($ty:ty = $empty:expr),+ $(,)?) => {$(
        impl Row for $ty {
            const EMPTY: Self = $empty;
        }
    )+};
}

plain_rows!(u8 = 0, u16 = 0, u32 = 0, i8 = 0, i16 = 0, i32 = 0, f32 = 0.0, bool = false);
plain_rows!(engine_math::Vec3 = engine_math::Vec3::ZERO, engine_math::GameTime = engine_math::GameTime(0));

impl<T: Row, const N: usize> Row for [T; N] {
    const EMPTY: Self = [T::EMPTY; N];
}

/// Declares a row of several fields, with its size and alignment:
///
/// ```ignore
/// row! {
///     /// Where a bullet is.
///     pub struct Flight[size 28, align 4] {
///         pub position: Vec3 = Vec3::ZERO,
///         pub speed: f32 = 0.0,
///     }
/// }
/// ```
///
/// The struct is `repr(C)`; the build fails when the size or the alignment is not the stated one
/// or when the fields leave padding between or after them (put the widest first). Each field
/// says what it is in an empty row.
#[macro_export]
macro_rules! row {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident[size $size:expr, align $align:expr] {
            $($(#[$fmeta:meta])* $fvis:vis $field:ident: $ty:ty = $empty:expr),+ $(,)?
        }
    )+) => {$(
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        #[repr(C)]
        $vis struct $name {
            $($(#[$fmeta])* $fvis $field: $ty,)+
        }

        impl $crate::column::Row for $name {
            const EMPTY: Self = Self { $($field: $empty,)+ };
        }

        impl $crate::told::Tells for $name {
            const BYTES: Option<$crate::told::Plain<Self>> =
                if true $(&& <$ty as $crate::told::Tells>::BYTES.is_some())+ {
                    // SAFETY: each of its fields is its bytes (their word, just asked), and the row has nothing
                    // between or behind them: its size is the sum of theirs (below).
                    Some(unsafe { $crate::told::Plain::said() })
                } else {
                    None
                };

            fn tell<S: $crate::told::Sink>(&self, to: &mut S) {
                if <Self as $crate::told::Tells>::BYTES.is_some() && to.takes_rows_whole() {
                    $crate::told::rows(core::slice::from_ref(self), to);
                } else {
                    $($crate::told::Tells::tell(&self.$field, to);)+
                }
            }
        }

        const _: () = {
            assert!(size_of::<$name>() == $size, "the row's size is not the stated one");
            assert!(align_of::<$name>() == $align, "the row's alignment is not the stated one");
            assert!(size_of::<$name>() == 0 $(+ size_of::<$ty>())+, "the row has padding");
            assert!(!core::mem::needs_drop::<$name>());
        };
    )+};
}

/// Makes an enum (a closed set, or a state whose variants carry their data) a row, with its size
/// and alignment: `state_row!(Phase[size 8, align 4] = Phase::Inactive);`.
///
/// A variant smaller than the largest leaves bytes that mean nothing, so such a row is compared
/// by value and copied as a value, never read as bytes.
#[macro_export]
macro_rules! state_row {
    ($($name:ty [size $size:expr, align $align:expr] = $empty:expr;)+) => {$(
        impl $crate::column::Row for $name {
            const EMPTY: Self = $empty;
        }

        const _: () = {
            assert!(size_of::<$name>() == $size, "the row's size is not the stated one");
            assert!(align_of::<$name>() == $align, "the row's alignment is not the stated one");
            assert!(!core::mem::needs_drop::<$name>());
        };
    )+};
}

/// A bound was reached: the table that was full. What a caller does then is its decision; no
/// table grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full {
    /// The table's name.
    pub table: &'static str,
    /// The rows it holds at most.
    pub capacity: usize,
}

/// What a column is, for the inventory of the crate's docs and its test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnInfo {
    pub table: &'static str,
    pub column: &'static str,
    /// Read by a pass of the simulation every tick, or only now and then.
    pub heat: Heat,
    pub row_size: usize,
    pub row_align: usize,
    pub capacity: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heat {
    Hot,
    Cold,
}

/// State a kept world is a copy of.
pub trait Keep {
    /// Makes this what `from` is: copies every live row of every column. No walk, no field.
    fn keep_from(&mut self, from: &Self);

    /// The bytes [`Keep::keep_from`] copies from this.
    fn live_bytes(&self) -> usize;

    /// Whether this is the state `other` is: the live rows alone.
    fn same(&self, other: &Self) -> bool;

    /// Whether a column was written since the last [`Keep::settle`].
    fn changed(&self) -> bool;

    /// Feeds what this says of a world to its number ([`crate::told`]): a table's length, then every column's live
    /// rows, in their order; a column that is no byte of a world (`derived`) says nothing.
    fn tell<S: crate::told::Sink>(&self, to: &mut S);

    /// Marks every column unchanged.
    fn settle(&mut self);

    /// Tells `to` each column.
    fn describe(to: &mut dyn FnMut(ColumnInfo));

    /// Makes `room` the state nothing was written to, where it lies: every row its `EMPTY`, none of them live. Nothing is
    /// built elsewhere and copied in: a world is half a megabyte, and a program that held one to copy from would be that
    /// much larger.
    fn place(room: &mut MaybeUninit<Self>)
    where
        Self: Sized;

    /// Makes this the state nothing was written to again.
    fn empty(&mut self);
}

/// The room of one field of a state that is being placed.
///
/// # Safety
/// `field` is that field's place in room for the whole state, which the caller alone has.
#[doc(hidden)]
pub unsafe fn field_room<'a, T>(field: *mut T) -> &'a mut MaybeUninit<T> {
    // SAFETY: the caller's; a `MaybeUninit<T>` has the layout of `T` and asks nothing of its bytes.
    unsafe { &mut *field.cast::<MaybeUninit<T>>() }
}

/// The things one thing owns, or the rows of one owner: `count` ids from `first` on, in their
/// table's order.
#[derive(Debug)]
#[repr(C)]
pub struct Range<I> {
    first: u16,
    count: u16,
    of: PhantomData<I>,
}

impl<I> Clone for Range<I> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<I> Copy for Range<I> {}

impl<I> PartialEq for Range<I> {
    fn eq(&self, other: &Self) -> bool {
        (self.first, self.count) == (other.first, other.count)
    }
}

impl<I: Index> Range<I> {
    pub const NONE: Self = Self {
        first: 0,
        count: 0,
        of: PhantomData,
    };

    /// The `count` ids from `first` on; `None` when the table has not that many.
    pub fn new(first: usize, count: usize) -> Option<Self> {
        first.checked_add(count).filter(|end| *end <= I::BOUND)?;
        Some(Self {
            first: u16::try_from(first).ok()?,
            count: u16::try_from(count).ok()?,
            of: PhantomData,
        })
    }

    pub fn first(self) -> usize {
        usize::from(self.first)
    }

    /// One past its last.
    pub fn end(self) -> usize {
        self.first() + self.len()
    }

    pub fn len(self) -> usize {
        usize::from(self.count)
    }

    pub fn is_empty(self) -> bool {
        self.count == 0
    }

    pub fn ids(self) -> impl DoubleEndedIterator<Item = I> + use<I> {
        (self.first()..self.end()).filter_map(I::new)
    }

    /// Its `nth` id.
    pub fn nth(self, nth: usize) -> Option<I> {
        if nth < self.len() {
            I::new(self.first() + nth)
        } else {
            None
        }
    }

    /// The range moved `by` rows up or down its table, as when rows before it came or went;
    /// `None` when that leaves the table.
    #[must_use]
    pub fn moved(self, by: isize) -> Option<Self> {
        Self::new(self.first().checked_add_signed(by)?, self.len())
    }
}

impl<I: Index> Row for Range<I> {
    const EMPTY: Self = Self::NONE;
}

/// The live rows of one column, to read: a slice, and indexed by the table's id. What a pass
/// takes of a column it only reads.
#[derive(Debug)]
pub struct Rows<'a, I, T> {
    rows: &'a [T],
    of: PhantomData<I>,
}

impl<I, T> Clone for Rows<'_, I, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<I, T> Copy for Rows<'_, I, T> {}

impl<'a, I: Index, T> Rows<'a, I, T> {
    pub fn as_slice(self) -> &'a [T] {
        self.rows
    }

    /// The row of `id`, if it is live.
    pub fn row(self, id: I) -> Option<&'a T> {
        self.rows.get(id.index())
    }

    /// The rows of `range`: an owner's. Empty when the range is not within the live rows.
    pub fn of(self, range: Range<I>) -> &'a [T] {
        self.rows.get(range.first()..range.end()).unwrap_or(&[])
    }

    /// Each live row with its id.
    pub fn each(
        self,
    ) -> impl DoubleEndedIterator<Item = (I, &'a T)> + ExactSizeIterator + use<'a, I, T> {
        self.rows
            .iter()
            .enumerate()
            .map(|(index, row)| match I::new(index) {
                Some(id) => (id, row),
                // A column's live rows are below its table's bound.
                None => unreachable!("a live row past its table's bound"),
            })
    }
}

impl<I, T> Deref for Rows<'_, I, T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.rows
    }
}

/// A live row by its id. An id that is not live (a row that was removed since) panics, as a
/// slice does.
impl<I: Index, T> At<I> for Rows<'_, I, T> {
    type Output = T;

    fn index(&self, id: I) -> &T {
        &self.rows[id.index()]
    }
}

/// The live rows of one column, to write: what a pass takes of a column it changes. The column
/// was marked changed when this was made.
#[derive(Debug)]
pub struct RowsMut<'a, I, T> {
    rows: &'a mut [T],
    of: PhantomData<I>,
}

impl<'a, I: Index, T> RowsMut<'a, I, T> {
    pub fn into_slice(self) -> &'a mut [T] {
        self.rows
    }

    pub fn row(&mut self, id: I) -> Option<&mut T> {
        self.rows.get_mut(id.index())
    }

    /// The rows of `range`: an owner's. Empty when the range is not within the live rows.
    pub fn of(&mut self, range: Range<I>) -> &mut [T] {
        self.rows
            .get_mut(range.first()..range.end())
            .unwrap_or(&mut [])
    }

    /// The rows before `id` and those from it on: two passes' halves.
    pub fn split_at(self, id: I) -> (RowsMut<'a, I, T>, &'a mut [T]) {
        let at = id.index().min(self.rows.len());
        let (before, from) = self.rows.split_at_mut(at);
        (
            RowsMut {
                rows: before,
                of: PhantomData,
            },
            from,
        )
    }
}

impl<I, T> Deref for RowsMut<'_, I, T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.rows
    }
}

impl<I, T> DerefMut for RowsMut<'_, I, T> {
    fn deref_mut(&mut self) -> &mut [T] {
        self.rows
    }
}

impl<I: Index, T> At<I> for RowsMut<'_, I, T> {
    type Output = T;

    fn index(&self, id: I) -> &T {
        &self.rows[id.index()]
    }
}

impl<I: Index, T> AtMut<I> for RowsMut<'_, I, T> {
    fn index_mut(&mut self, id: I) -> &mut T {
        &mut self.rows[id.index()]
    }
}

/// One row for each id of a table, and how many of them are live: the table's length, which
/// the table alone sets ([`table!`](crate::table) and its kin), so every column of a table has
/// the same.
#[derive(Debug)]
pub struct Column<I, T, const N: usize> {
    rows: [T; N],
    live: u16,
    changed: bool,
    of: PhantomData<I>,
}

impl<I: Index, T: Row, const N: usize> Column<I, T, N> {
    /// A column of no live row: a table's.
    pub const EMPTY: Self = {
        assert!(I::BOUND <= N, "an id of the table has no row in the column");
        assert!(N <= u16::MAX as usize);
        Self {
            rows: [T::EMPTY; N],
            live: 0,
            changed: false,
            of: PhantomData,
        }
    };

    /// A column whose every row is live: that of a kind that has every id always.
    pub const WHOLE: Self = Self {
        live: N as u16,
        ..Self::EMPTY
    };

    pub fn get(&self, id: I) -> &T {
        &self[id]
    }

    pub fn set(&mut self, id: I, row: T) {
        self[id] = row;
    }

    /// The live rows, to read.
    pub fn live(&self) -> Rows<'_, I, T> {
        Rows {
            rows: self.first(usize::from(self.live)),
            of: PhantomData,
        }
    }

    /// The live rows, to write: the column is changed.
    pub fn live_mut(&mut self) -> RowsMut<'_, I, T> {
        RowsMut {
            rows: self.first_mut(usize::from(self.live)),
            of: PhantomData,
        }
    }

    /// The first `count` rows.
    pub fn first(&self, count: usize) -> &[T] {
        self.rows.get(..count).unwrap_or(&self.rows)
    }

    /// The first `count` rows, to write: the column is changed.
    pub fn first_mut(&mut self, count: usize) -> &mut [T] {
        self.changed = true;
        let count = count.min(N);
        &mut self.rows[..count]
    }

    pub fn all(&self) -> &[T; N] {
        &self.rows
    }

    pub fn is_changed(&self) -> bool {
        self.changed
    }

    pub(crate) fn settle(&mut self) {
        self.changed = false;
    }

    /// Makes `room` a column of empty rows, where it lies: none of them live.
    pub fn place(room: &mut MaybeUninit<Self>) {
        Self::place_with(room, Self::EMPTY.live);
    }

    /// Makes `room` a column of empty rows, where it lies, every one of them live: that of a kind that has every id
    /// always.
    pub fn place_whole(room: &mut MaybeUninit<Self>) {
        Self::place_with(room, Self::WHOLE.live);
    }

    fn place_with(room: &mut MaybeUninit<Self>, live: u16) {
        let column = room.as_mut_ptr();
        // SAFETY: `room` is room for a column: each of its `N` rows, its length and its mark are written once, in
        // place (its last field has no bytes).
        unsafe {
            let rows = (&raw mut (*column).rows).cast::<T>();
            for index in 0..N {
                rows.add(index).write(T::EMPTY);
            }
            (&raw mut (*column).live).write(live);
            (&raw mut (*column).changed).write(false);
        }
    }

    /// Makes every row empty; as many are live as were.
    pub fn empty(&mut self) {
        self.changed = true;
        self.rows.iter_mut().for_each(|row| *row = T::EMPTY);
    }

    /// Copies the first `count` rows of `from`, its live ones: the keep and the restore.
    pub(crate) fn keep_from(&mut self, from: &Self, count: usize) {
        let count = count.min(N);
        self.rows[..count].copy_from_slice(&from.rows[..count]);
        self.live = from.live;
    }

    pub(crate) fn same(&self, other: &Self, count: usize) -> bool {
        self.first(count) == other.first(count)
    }

    /// Puts `row` at `index` among the live rows; those from there on move one up. The table
    /// has seen to the room.
    pub(crate) fn put_in(&mut self, index: usize, row: T) {
        let live = usize::from(self.live).min(N - 1);
        let index = index.min(live);
        self.changed = true;
        self.rows.copy_within(index..live, index + 1);
        self.rows[index] = row;
        self.live = live as u16 + 1;
    }

    /// Takes the `count` live rows from `index` on out; those after them move down.
    pub(crate) fn take_out(&mut self, index: usize, count: usize) {
        let live = usize::from(self.live).min(N);
        let index = index.min(live);
        let count = count.min(live - index);
        if count != 0 {
            self.changed = true;
            self.rows.copy_within(index + count..live, index);
            self.live = (live - count) as u16;
        }
    }

    /// Opens room for `count` rows at `index`: the live rows from there on move `count` up, and
    /// the rows of the room are empty. The table has seen to the room.
    pub(crate) fn open(&mut self, index: usize, count: usize) {
        let live = usize::from(self.live).min(N);
        let index = index.min(live);
        let count = count.min(N - live);
        if count != 0 {
            self.changed = true;
            self.rows.copy_within(index..live, index + count);
            self.rows[index..index + count].fill(T::EMPTY);
            self.live = (live + count) as u16;
        }
    }

    /// Makes row `to` what row `from` is: a compaction's step.
    pub(crate) fn carry(&mut self, from: usize, to: usize) {
        self.changed = true;
        self.rows[to] = self.rows[from];
    }

    /// Says how many rows are live now: after a compaction, or a clear.
    pub(crate) fn cut(&mut self, live: usize) {
        self.changed = true;
        self.live = live.min(N) as u16;
    }
}

impl<I: Index, T: Row + crate::told::Tells, const N: usize> Column<I, T, N> {
    /// Feeds the first `count` rows, the live ones, to a world's number.
    pub fn tell<S: crate::told::Sink>(&self, to: &mut S, count: usize) {
        crate::told::rows(self.first(count), to);
    }
}

// An id is below its table's bound, and a column has a row for every id of the table
// (`EMPTY`'s assert, the only way a column is made): these indexes are in range.
impl<I: Index, T: Row, const N: usize> At<I> for Column<I, T, N> {
    type Output = T;

    fn index(&self, id: I) -> &T {
        &self.rows[id.index()]
    }
}

impl<I: Index, T: Row, const N: usize> AtMut<I> for Column<I, T, N> {
    fn index_mut(&mut self, id: I) -> &mut T {
        self.changed = true;
        &mut self.rows[id.index()]
    }
}

/// The table name a [`Cell`] says before its group names it.
pub const ONE_ROW: &str = "(one row)";

/// One row that is of the match, not of a thing in it (a rule's state, a section's head).
#[derive(Debug)]
pub struct Cell<T> {
    row: T,
    changed: bool,
}

impl<T: Row> Cell<T> {
    pub const EMPTY: Self = Self { row: T::EMPTY, changed: false };

    pub fn get(&self) -> &T {
        &self.row
    }

    pub fn get_mut(&mut self) -> &mut T {
        self.changed = true;
        &mut self.row
    }

    pub fn set(&mut self, row: T) {
        *self.get_mut() = row;
    }
}

impl<T: Row + crate::told::Tells> Keep for Cell<T> {
    fn keep_from(&mut self, from: &Self) {
        self.row = from.row;
    }

    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        self.row.tell(to);
    }

    fn live_bytes(&self) -> usize {
        size_of::<T>()
    }

    fn same(&self, other: &Self) -> bool {
        self.row == other.row
    }

    fn changed(&self) -> bool {
        self.changed
    }

    fn settle(&mut self) {
        self.changed = false;
    }

    fn describe(to: &mut dyn FnMut(ColumnInfo)) {
        to(ColumnInfo {
            table: ONE_ROW,
            column: core::any::type_name::<T>(),
            heat: Heat::Cold,
            row_size: size_of::<T>(),
            row_align: align_of::<T>(),
            capacity: 1,
        });
    }

    fn place(room: &mut MaybeUninit<Self>) {
        room.write(Self::EMPTY);
    }

    fn empty(&mut self) {
        self.set(T::EMPTY);
    }
}

/// One table for each id of another: a place's items, a tree's lexemes.
#[derive(Debug)]
pub struct Each<I, T, const N: usize> {
    each: [T; N],
    of: PhantomData<I>,
}

impl<I: Index, T, const N: usize> Each<I, T, N> {
    /// `[empty; N]`: the table's own `EMPTY`.
    pub const fn of(empty: [T; N]) -> Self {
        assert!(I::BOUND <= N, "an id has no table");
        Self { each: empty, of: PhantomData }
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.each.iter()
    }

    /// Every owner's table, to write: each is a borrow of its own, so a pass over one owner's
    /// can run beside a pass over another's.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (I, &mut T)> {
        self.each
            .iter_mut()
            .enumerate()
            .filter_map(|(index, table)| Some((I::new(index)?, table)))
    }
}

impl<I: Index, T, const N: usize> At<I> for Each<I, T, N> {
    type Output = T;

    fn index(&self, id: I) -> &T {
        &self.each[id.index()]
    }
}

impl<I: Index, T, const N: usize> AtMut<I> for Each<I, T, N> {
    fn index_mut(&mut self, id: I) -> &mut T {
        &mut self.each[id.index()]
    }
}

impl<I: Index, T: Keep, const N: usize> Keep for Each<I, T, N> {
    fn keep_from(&mut self, from: &Self) {
        for (to, from) in self.each.iter_mut().zip(&from.each) {
            to.keep_from(from);
        }
    }

    fn live_bytes(&self) -> usize {
        self.each.iter().map(Keep::live_bytes).sum()
    }

    fn same(&self, other: &Self) -> bool {
        self.each.iter().zip(&other.each).all(|(a, b)| a.same(b))
    }

    fn changed(&self) -> bool {
        self.each.iter().any(Keep::changed)
    }

    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        self.each.iter().for_each(|each| each.tell(to));
    }

    fn settle(&mut self) {
        self.each.iter_mut().for_each(Keep::settle);
    }

    fn describe(to: &mut dyn FnMut(ColumnInfo)) {
        // One table's columns, each with the capacity of all N of them.
        T::describe(&mut |info| to(ColumnInfo { capacity: info.capacity * N, ..info }));
    }

    fn place(room: &mut MaybeUninit<Self>) {
        let each = room.as_mut_ptr();
        for index in 0..N {
            // SAFETY: `room` is room for `N` tables, each placed once where it lies.
            T::place(unsafe { field_room((&raw mut (*each).each).cast::<T>().add(index)) });
        }
    }

    fn empty(&mut self) {
        self.each.iter_mut().for_each(Keep::empty);
    }
}

/// The columns of a kind whose number changes, with what every such table has and nothing
/// that changes which rows it has but for the crate itself: [`table!`](crate::table),
/// [`sorted!`](crate::sorted) and [`grouped!`](crate::grouped) add each kind's own operations.
#[doc(hidden)]
#[macro_export]
macro_rules! columns {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident[$id:ty; $cap:expr] of $whole:ident {
            $($(#[$cmeta:meta])* ($cvis:vis) $heat:ident $column:ident: $row:ty,)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug)]
        $vis struct $name {
            len: u16,
            $($(#[$cmeta])* $cvis $column: $crate::column::Column<$id, $row, { $cap }>,)+
        }

        /// The rows of one of them.
        #[derive(Clone, Copy, Debug, PartialEq)]
        $vis struct $whole {
            $(pub $column: $row,)+
        }

        impl $name {
            pub const CAPACITY: usize = $cap;
            pub const EMPTY: Self = {
                assert!($cap <= u16::MAX as usize);
                Self { len: 0, $($column: $crate::column::Column::EMPTY,)+ }
            };
            const FULL: $crate::column::Full = $crate::column::Full { table: stringify!($name), capacity: $cap };

            pub fn len(&self) -> usize {
                usize::from(self.len)
            }

            pub fn is_empty(&self) -> bool {
                self.len == 0
            }

            /// The rows it still has room for.
            pub fn room(&self) -> usize {
                $cap - self.len()
            }

            /// The ids of the live rows, in order.
            pub fn ids(&self) -> impl DoubleEndedIterator<Item = $id> + ExactSizeIterator + Clone + use<> {
                <$id>::first(self.len())
            }

            /// The id of row `index`, if it is live.
            pub fn id(&self, index: usize) -> Option<$id> {
                if index < self.len() { <$id>::new(index) } else { None }
            }

            pub fn row(&self, id: $id) -> $whole {
                $whole { $($column: self.$column[id],)+ }
            }

            /// Puts one in at `index` (at the end when that is past it); those from there on
            /// move one up.
            #[allow(dead_code)]
            pub(crate) fn put_in(&mut self, index: usize, whole: $whole) -> Result<$id, $crate::column::Full> {
                let index = index.min(self.len());
                let id = <$id>::new(index).filter(|_| self.len() < $cap).ok_or(Self::FULL)?;
                $(self.$column.put_in(index, whole.$column);)+
                self.len += 1;
                Ok(id)
            }

            /// Takes the `count` rows from `index` on out; those after them move down and keep
            /// their order.
            #[allow(dead_code)]
            pub(crate) fn take_out(&mut self, index: usize, count: usize) {
                let index = index.min(self.len());
                let count = count.min(self.len() - index);
                if count != 0 {
                    $(self.$column.take_out(index, count);)+
                    self.len -= count as u16;
                }
            }

            /// Opens room for `count` empty rows at `index`; those from there on move up.
            #[allow(dead_code)]
            pub(crate) fn open(&mut self, index: usize, count: usize) -> Result<(), $crate::column::Full> {
                if count > self.room() {
                    return Err(Self::FULL);
                }
                let index = index.min(self.len());
                $(self.$column.open(index, count);)+
                self.len += count as u16;
                Ok(())
            }

            /// Keeps the rows `keep` says, in their order, in one walk; says how many went.
            /// `keep` sees the table with the rows before the asked one already moved down.
            #[allow(dead_code)]
            pub(crate) fn keep_only(&mut self, mut keep: impl FnMut(&Self, $id) -> bool) -> usize {
                let len = self.len();
                let mut kept = 0;
                for (index, id) in <$id>::first(len).enumerate() {
                    if keep(self, id) {
                        if kept != index {
                            $(self.$column.carry(index, kept);)+
                        }
                        kept += 1;
                    }
                }
                if kept != len {
                    $(self.$column.cut(kept);)+
                    self.len = kept as u16;
                }
                len - kept
            }

            #[allow(dead_code)]
            pub(crate) fn clear(&mut self) {
                if self.len != 0 {
                    self.len = 0;
                    $(self.$column.cut(0);)+
                }
            }
        }

        impl $crate::column::Keep for $name {
            fn keep_from(&mut self, from: &Self) {
                self.len = from.len;
                $(self.$column.keep_from(&from.$column, from.len());)+
            }

            fn live_bytes(&self) -> usize {
                size_of::<u16>() $(+ self.len() * size_of::<$row>())+
            }

            fn same(&self, other: &Self) -> bool {
                self.len == other.len $(&& self.$column.same(&other.$column, self.len()))+
            }

            fn changed(&self) -> bool {
                false $(|| self.$column.is_changed())+
            }

            fn tell<S: $crate::told::Sink>(&self, to: &mut S) {
                to.word(u32::from(self.len));
                $($crate::tell_column!($heat, self.$column, to, self.len());)+
            }

            fn settle(&mut self) {
                $(self.$column.settle();)+
            }

            fn describe(to: &mut dyn FnMut($crate::column::ColumnInfo)) {
                $(to($crate::column::ColumnInfo {
                    table: stringify!($name),
                    column: stringify!($column),
                    heat: $crate::heat!($heat),
                    row_size: size_of::<$row>(),
                    row_align: align_of::<$row>(),
                    capacity: $cap,
                });)+
            }

            fn place(room: &mut core::mem::MaybeUninit<Self>) {
                let table = room.as_mut_ptr();
                // SAFETY: `room` is room for the table: its length and each of its columns are written once, in place.
                unsafe {
                    (&raw mut (*table).len).write(0);
                    $($crate::column::Column::place($crate::column::field_room(&raw mut (*table).$column));)+
                }
            }

            fn empty(&mut self) {
                self.clear();
            }
        }
    };
}

/// Declares the columns of a kind of thing whose number changes:
///
/// ```ignore
/// table! {
///     /// The bullets in the air.
///     pub struct Bullets[BulletIx; MAX_BULLETS] of Bullet {
///         /// What a step moves.
///         hot flight: Flight,
///         cold origin: Origin,
///     }
/// }
/// ```
///
/// `Bullets` has a public [`Column`] for each line and one length; `Bullet` is all of one
/// thing's rows, which [`push`](#method.push) takes and `row` gives back. The ids of the live
/// rows are `0..len`, in the order the things were pushed: the order the wire lists them in.
///
/// What may change which rows it has is said after the row's name, `of Bullet with push, remove`
/// (what a table has when nothing is said):
/// - `push`: one more at the end, or [`Full`];
/// - `remove`: one out, those after it one down;
/// - `set`: made once, at the match's start, row by row from its first ([`push`](#method.push)
///   there too), and never one out.
///
/// A table with none of them (`with nothing`) is changed by its module's own operations.
#[macro_export]
macro_rules! table {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident[$id:ty; $cap:expr] of $whole:ident $(with $($op:ident),+)? {
            $($(#[$cmeta:meta])* $heat:ident $column:ident: $row:ty),+ $(,)?
        }
    )+) => {$(
        $crate::columns! {
            $(#[$meta])*
            $vis struct $name[$id; $cap] of $whole {
                $($(#[$cmeta])* (pub) $heat $column: $row,)+
            }
        }
        $crate::table_ops!($name[$id] of $whole: $($($op),+)?);
    )+};
}

#[doc(hidden)]
#[macro_export]
macro_rules! table_ops {
    ($name:ident[$id:ty] of $whole:ident:) => {
        $crate::table_ops!($name[$id] of $whole: push, remove);
    };
    ($name:ident[$id:ty] of $whole:ident: $($op:ident),+) => {
        $($crate::table_op!($op $name[$id] of $whole);)+
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! table_op {
    (nothing $name:ident[$id:ty] of $whole:ident) => {};
    (push $name:ident[$id:ty] of $whole:ident) => {
        impl $name {
            /// Adds one at the end, or says the table is full.
            pub fn push(&mut self, whole: $whole) -> Result<$id, $crate::column::Full> {
                self.put_in(self.len(), whole)
            }
        }
    };
    (set $name:ident[$id:ty] of $whole:ident) => {
        $crate::table_op!(push $name[$id] of $whole);
    };
    (remove $name:ident[$id:ty] of $whole:ident) => {
        impl $name {
            /// Takes one out; those after it move one down and keep their order.
            pub fn remove(&mut self, id: $id) {
                if id.index() < self.len() {
                    self.take_out(id.index(), 1);
                }
            }
        }
    };
}

/// Declares the columns of what few things of another kind have, one row an owner at most (a
/// thrown grenade's fuse, a laid trap, a medicine in use):
///
/// ```ignore
/// sorted! {
///     /// The thrown grenades, by grenade.
///     pub struct ThrownGrenades[ThrownIx; MAX_HELD] of Thrown by of: GrenadeIx {
///         hot fuse: Fuse,
///     }
/// }
/// ```
///
/// WHAT HOLDS: the rows stand in the rising order of their owners (`of`), one row an owner.
/// The owners' column is written by the table's own operations alone (read through `of()`),
/// so no caller can break the order; the other columns are public. A row comes through an
/// operation of the table's module, which sees that its owner is there (no row names a
/// grenade the list has not), and goes by [`take`](#method.take).
/// Being in the table is the state: `find` is a binary search. A row's id is its rank now and
/// changes when a row before it comes or goes, so no row of any table holds one.
#[macro_export]
macro_rules! sorted {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident[$id:ty; $cap:expr] of $whole:ident by $key:ident: $owner:ty {
            $($(#[$cmeta:meta])* $heat:ident $column:ident: $row:ty),+ $(,)?
        }
    )+) => {$(
        $crate::columns! {
            $(#[$meta])*
            $vis struct $name[$id; $cap] of $whole {
                /// Whose each row is: rising, one row an owner.
                (pub(self)) hot $key: $owner,
                $($(#[$cmeta])* (pub) $heat $column: $row,)+
            }
        }

        impl $name {
            /// Whose each row is, rising.
            pub fn $key(&self) -> $crate::column::Rows<'_, $id, $owner> {
                self.$key.live()
            }

            fn place_of(&self, owner: $owner) -> Result<usize, usize> {
                self.$key.live().binary_search(&owner)
            }

            /// The row of `owner`, if it has one.
            pub fn find(&self, owner: $owner) -> Option<$id> {
                self.place_of(owner).ok().and_then(<$id>::new)
            }

            pub fn has(&self, owner: $owner) -> bool {
                self.place_of(owner).is_ok()
            }

            /// Gives its owner this row, in the owners' order: a new row, or in place of the
            /// one the owner had. Says the table is full when a new one has no room.
            #[allow(dead_code)]
            pub(crate) fn put(&mut self, whole: $whole) -> Result<$id, $crate::column::Full> {
                match self.place_of(whole.$key) {
                    Ok(index) => {
                        let id = <$id>::new(index).ok_or(Self::FULL)?;
                        $(self.$column[id] = whole.$column;)+
                        Ok(id)
                    }
                    Err(index) => self.put_in(index, whole),
                }
            }

            /// Takes the row of `owner` out and gives it back; `None` when it had none.
            pub fn take(&mut self, owner: $owner) -> Option<$whole> {
                let index = self.place_of(owner).ok()?;
                let whole = self.row(<$id>::new(index)?);
                self.take_out(index, 1);
                Some(whole)
            }

            /// Takes out the rows of the owners `goes` says, in one walk; says how many went.
            pub fn take_where(&mut self, mut goes: impl FnMut($owner) -> bool) -> usize {
                self.keep_only(|table, id| !goes(table.$key[id]))
            }

            /// Gives every row's owner another name, as when the owners' own ranks moved. `to`
            /// must keep their order (it rises with its argument); where it does not, nothing
            /// is renamed and `false` is said.
            #[allow(dead_code)]
            pub(crate) fn rename(&mut self, to: impl Fn($owner) -> $owner) -> bool {
                let owners = self.$key.live();
                if !owners.windows(2).all(|pair| to(pair[0]) < to(pair[1])) {
                    return false;
                }
                for owner in self.$key.live_mut().iter_mut() {
                    *owner = to(*owner);
                }
                true
            }
        }
    )+};
}

/// Declares the columns of what an owner has several of (a body part's affects, a place's
/// recent hits):
///
/// ```ignore
/// grouped! {
///     pub struct Affects[AffectIx; MAX_AFFECTS] of PartAffect by of: PartOf {
///         cold affect: Affected,
///     }
/// }
/// ```
///
/// WHAT HOLDS: the rows stand in the rising order of their owners (`of`), an owner's rows
/// together and among themselves in the order they came (the oldest first). The owners' column
/// is written by the table's own operations alone, so an owner's rows are one [`Range`], found
/// by two binary searches, and a pass over one owner's rows reads one stretch of memory. A
/// row's id is its rank now; no row of any table holds one.
#[macro_export]
macro_rules! grouped {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident[$id:ty; $cap:expr] of $whole:ident by $key:ident: $owner:ty {
            $($(#[$cmeta:meta])* $heat:ident $column:ident: $row:ty),+ $(,)?
        }
    )+) => {$(
        $crate::columns! {
            $(#[$meta])*
            $vis struct $name[$id; $cap] of $whole {
                /// Whose each row is: rising, an owner's rows together.
                (pub(self)) hot $key: $owner,
                $($(#[$cmeta])* (pub) $heat $column: $row,)+
            }
        }

        impl $name {
            /// Whose each row is, rising.
            pub fn $key(&self) -> $crate::column::Rows<'_, $id, $owner> {
                self.$key.live()
            }

            /// The rows of the owners from `first` to `last`, both with them.
            pub fn between(&self, first: $owner, last: $owner) -> $crate::column::Range<$id> {
                let owners = self.$key.live().as_slice();
                let start = owners.partition_point(|owner| *owner < first);
                let end = start + owners[start..].partition_point(|owner| *owner <= last);
                // Both are within the live rows, which are within the table's bound.
                $crate::column::Range::new(start, end - start).unwrap_or($crate::column::Range::NONE)
            }

            /// The rows of `owner`, the oldest first.
            pub fn run(&self, owner: $owner) -> $crate::column::Range<$id> {
                self.between(owner, owner)
            }

            /// Adds a row behind its owner's last, or says the table is full.
            pub fn add(&mut self, whole: $whole) -> Result<$id, $crate::column::Full> {
                let after = self.run(whole.$key).end();
                self.put_in(after, whole)
            }

            /// Takes one row out; those after it move one down.
            pub fn remove(&mut self, id: $id) {
                if id.index() < self.len() {
                    self.take_out(id.index(), 1);
                }
            }

            /// Takes the rows of `range` out: an owner's oldest, all of an owner's, all of a
            /// place's.
            pub fn remove_all(&mut self, range: $crate::column::Range<$id>) {
                self.take_out(range.first(), range.len());
            }

            /// Keeps the rows `keep` says, in their order, in one walk, and says how many
            /// went. `keep` sees the table with the rows before the asked one already moved.
            pub fn retain(&mut self, keep: impl FnMut(&Self, $id) -> bool) -> usize {
                self.keep_only(keep)
            }

            /// Adds a row as its owner's newest where the owner may have `most` rows: with
            /// that many already its oldest goes, and only the owner's own rows move. Says
            /// the row's id and whether one went.
            pub fn add_within(&mut self, whole: $whole, most: usize) -> Result<($id, bool), $crate::column::Full> {
                let owned = self.run(whole.$key);
                if most == 0 || owned.len() < most {
                    return self.add(whole).map(|id| (id, false));
                }
                // The owner's rows move one down over its oldest, and the new one is its last.
                let last = owned.end() - 1;
                $(
                    self.$column.live_mut().of(owned).copy_within(1.., 0);
                )+
                let id = <$id>::new(last).ok_or(Self::FULL)?;
                $(self.$column[id] = whole.$column;)+
                Ok((id, true))
            }
        }
    )+};
}

/// Declares the columns of a kind of thing that has every id always (a place's own state):
/// `fixed! { pub struct Bodies[Place; PLACES] { hot pose: Pose, cold seen: Seen } }`. Which of
/// them are in the match is said elsewhere (the world's places); every row is copied.
#[macro_export]
macro_rules! fixed {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident[$id:ty; $cap:expr] {
            $($(#[$cmeta:meta])* $heat:ident $column:ident: $row:ty),+ $(,)?
        }
    )+) => {$(
        $(#[$meta])*
        #[derive(Debug)]
        $vis struct $name {
            $($(#[$cmeta])* pub $column: $crate::column::Column<$id, $row, { $cap }>,)+
        }

        impl $name {
            pub const EMPTY: Self = Self { $($column: $crate::column::Column::WHOLE,)+ };

            /// Makes `id`'s rows empty: a place that left.
            pub fn clear(&mut self, id: $id) {
                $(self.$column[id] = <$row as $crate::column::Row>::EMPTY;)+
            }
        }

        impl $crate::column::Keep for $name {
            fn keep_from(&mut self, from: &Self) {
                $(self.$column.keep_from(&from.$column, $cap);)+
            }

            fn live_bytes(&self) -> usize {
                0 $(+ $cap * size_of::<$row>())+
            }

            fn same(&self, other: &Self) -> bool {
                true $(&& self.$column.same(&other.$column, $cap))+
            }

            fn changed(&self) -> bool {
                false $(|| self.$column.is_changed())+
            }

            fn tell<S: $crate::told::Sink>(&self, to: &mut S) {
                $($crate::tell_column!($heat, self.$column, to, $cap);)+
            }

            fn settle(&mut self) {
                $(self.$column.settle();)+
            }

            fn describe(to: &mut dyn FnMut($crate::column::ColumnInfo)) {
                $(to($crate::column::ColumnInfo {
                    table: stringify!($name),
                    column: stringify!($column),
                    heat: $crate::heat!($heat),
                    row_size: size_of::<$row>(),
                    row_align: align_of::<$row>(),
                    capacity: $cap,
                });)+
            }

            fn place(room: &mut core::mem::MaybeUninit<Self>) {
                let table = room.as_mut_ptr();
                // SAFETY: `room` is room for the table: each of its columns is written once, in place.
                unsafe {
                    $($crate::column::Column::place_whole($crate::column::field_room(&raw mut (*table).$column));)+
                }
            }

            fn empty(&mut self) {
                $(self.$column.empty();)+
            }
        }
    )+};
}

/// Declares state made of tables, cells and other such groups, each a [`Keep`]:
/// `group! { pub struct Objects { pub grenades: Grenades = Grenades::EMPTY, } }`.
#[macro_export]
macro_rules! group {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $($(#[$fmeta:meta])* $fvis:vis $field:ident: $ty:ty = $empty:expr),+ $(,)?
        }
    )+) => {$(
        $(#[$meta])*
        #[derive(Debug)]
        $vis struct $name {
            $($(#[$fmeta])* $fvis $field: $ty,)+
        }

        impl $name {
            pub const EMPTY: Self = Self { $($field: $empty,)+ };
        }

        impl $crate::column::Keep for $name {
            fn keep_from(&mut self, from: &Self) {
                $($crate::column::Keep::keep_from(&mut self.$field, &from.$field);)+
            }

            fn live_bytes(&self) -> usize {
                0 $(+ $crate::column::Keep::live_bytes(&self.$field))+
            }

            fn same(&self, other: &Self) -> bool {
                true $(&& $crate::column::Keep::same(&self.$field, &other.$field))+
            }

            fn changed(&self) -> bool {
                false $(|| $crate::column::Keep::changed(&self.$field))+
            }

            fn tell<S: $crate::told::Sink>(&self, to: &mut S) {
                $($crate::column::Keep::tell(&self.$field, to);)+
            }

            fn settle(&mut self) {
                $($crate::column::Keep::settle(&mut self.$field);)+
            }

            fn describe(to: &mut dyn FnMut($crate::column::ColumnInfo)) {
                // A cell has no name of its own: it is its group's field.
                $(<$ty as $crate::column::Keep>::describe(&mut |info| {
                    to(if info.table == $crate::column::ONE_ROW {
                        $crate::column::ColumnInfo { table: stringify!($name), column: stringify!($field), ..info }
                    } else {
                        info
                    })
                });)+
            }

            fn place(room: &mut core::mem::MaybeUninit<Self>) {
                let group = room.as_mut_ptr();
                // SAFETY: `room` is room for the group: each of its fields is placed once, where it lies.
                unsafe {
                    $(<$ty as $crate::column::Keep>::place($crate::column::field_room(&raw mut (*group).$field));)+
                }
            }

            fn empty(&mut self) {
                $($crate::column::Keep::empty(&mut self.$field);)+
            }
        }
    )+};
}

#[doc(hidden)]
#[macro_export]
macro_rules! heat {
    (hot) => {
        $crate::column::Heat::Hot
    };
    (cold) => {
        $crate::column::Heat::Cold
    };
    // What a pass works out of the other columns and of the match's setup: no byte of a world, and read every tick.
    (derived) => {
        $crate::column::Heat::Hot
    };
}

/// A column's live rows fed to a world's number, unless the column is no byte of a world.
#[doc(hidden)]
#[macro_export]
macro_rules! tell_column {
    (derived, $column:expr, $to:expr, $count:expr) => {};
    ($heat:ident, $column:expr, $to:expr, $count:expr) => {
        $column.tell($to, $count)
    };
}

/// A short list inside a row: at most `N` things, in their order. Two lists are the same when
/// their live things are; what lies past the length is no part of the row.
#[derive(Clone, Copy, Debug)]
pub struct List<T, const N: usize> {
    len: u8,
    things: [T; N],
}

impl<T: Row, const N: usize> List<T, N> {
    pub const CAPACITY: usize = {
        assert!(N <= u8::MAX as usize);
        N
    };

    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn as_slice(&self) -> &[T] {
        &self.things[..self.len().min(N)]
    }

    /// The things, to change each in its place: none comes or goes.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        let len = self.len().min(N);
        &mut self.things[..len]
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.as_slice().iter()
    }

    pub fn contains(&self, thing: &T) -> bool {
        self.as_slice().contains(thing)
    }

    /// Adds one at the end, or says the list is full; `list` names it in what is said.
    pub fn push(&mut self, thing: T, list: &'static str) -> Result<(), Full> {
        let len = self.len();
        let room = self.things.get_mut(len).ok_or(Full { table: list, capacity: Self::CAPACITY })?;
        *room = thing;
        self.len += 1;
        Ok(())
    }

    /// Takes the thing at `index` out and gives it back; those after it move one down.
    pub fn remove(&mut self, index: usize) -> Option<T> {
        let len = self.len().min(N);
        let thing = *self.as_slice().get(index)?;
        self.things.copy_within(index + 1..len, index);
        self.len -= 1;
        Some(thing)
    }

    /// Takes the first thing that is `thing` out; those after it move one down. Says whether
    /// one was there.
    pub fn take(&mut self, thing: &T) -> bool {
        match self.as_slice().iter().position(|each| each == thing) {
            Some(index) => self.remove(index).is_some(),
            None => false,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }
}

// A list says how many things it has, then each of them: what lies past its length is no part of it.
impl<T: Row + crate::told::Tells, const N: usize> crate::told::Tells for List<T, N> {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        to.byte(self.len);
        crate::told::rows(self.as_slice(), to);
    }
}

impl<I> crate::told::Tells for Range<I> {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        to.half(self.first);
        to.half(self.count);
    }
}

impl<T: Row, const N: usize> PartialEq for List<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Row, const N: usize> Row for List<T, N> {
    const EMPTY: Self = Self { len: 0, things: [T::EMPTY; N] };
}
