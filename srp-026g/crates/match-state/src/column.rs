//! The storage of every kind of thing: rows of plain data in dense columns of a stated bound.
//!
//! - A [`Row`] is plain data: `Copy`, no pointer, no `Drop`, the same size and alignment on the
//!   32-bit game and a 64-bit host (no `usize`, no `u64`). [`row!`](crate::row) declares one and asserts its
//!   size, its alignment and that it has no padding.
//! - A [`Column`] holds one row for each id of its table. A pass that reads some fields of a kind
//!   reads their column alone; a column written through `&mut` marks itself changed.
//! - [`table!`](crate::table) declares the columns of a kind whose number changes (bullets, grenades): one
//!   length for all of them, a push that says [`Full`] at the bound, an ordered remove.
//!   [`fixed!`](crate::fixed) declares the columns of a kind that has every id always (the places).
//! - [`Keep`] is the copy: a kept world is every column's live rows copied
//!   (`copy_from_slice`: one `memcpy` a column), and a restore is the same copy back.
//!
//! Nothing here allocates, and no index is a bare integer.

use core::marker::PhantomData;
use core::mem::MaybeUninit;
use core::ops::{Index as At, IndexMut as AtMut};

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

/// One row for each id of a table.
#[derive(Debug)]
pub struct Column<I, T, const N: usize> {
    rows: [T; N],
    changed: bool,
    of: PhantomData<I>,
}

impl<I: Index, T: Row, const N: usize> Column<I, T, N> {
    pub const EMPTY: Self = {
        assert!(I::BOUND <= N, "an id of the table has no row in the column");
        Self { rows: [T::EMPTY; N], changed: false, of: PhantomData }
    };

    pub fn get(&self, id: I) -> &T {
        &self[id]
    }

    pub fn set(&mut self, id: I, row: T) {
        self[id] = row;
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

    /// Makes `room` a column of empty rows, where it lies.
    pub fn place(room: &mut MaybeUninit<Self>) {
        let column = room.as_mut_ptr();
        // SAFETY: `room` is room for a column: each of its `N` rows and its mark are written once, in place.
        unsafe {
            let rows = (&raw mut (*column).rows).cast::<T>();
            for index in 0..N {
                rows.add(index).write(T::EMPTY);
            }
            (&raw mut (*column).changed).write(false);
        }
    }

    /// Makes every row empty.
    pub fn empty(&mut self) {
        self.changed = true;
        self.rows.iter_mut().for_each(|row| *row = T::EMPTY);
    }

    /// Copies the first `count` rows of `from`: the keep and the restore.
    pub(crate) fn keep_from(&mut self, from: &Self, count: usize) {
        let count = count.min(N);
        self.rows[..count].copy_from_slice(&from.rows[..count]);
    }

    pub(crate) fn same(&self, other: &Self, count: usize) -> bool {
        self.first(count) == other.first(count)
    }

    /// Moves the rows after `index` one down, over it: an ordered remove's part in this column.
    pub(crate) fn close_gap(&mut self, index: usize, count: usize) {
        let count = count.min(N);
        if index < count {
            self.changed = true;
            self.rows.copy_within(index + 1..count, index);
        }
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

impl<T: Row> Keep for Cell<T> {
    fn keep_from(&mut self, from: &Self) {
        self.row = from.row;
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
#[macro_export]
macro_rules! table {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident[$id:ty; $cap:expr] of $whole:ident {
            $($(#[$cmeta:meta])* $heat:ident $column:ident: $row:ty),+ $(,)?
        }
    )+) => {$(
        $(#[$meta])*
        #[derive(Debug)]
        $vis struct $name {
            len: u16,
            $($(#[$cmeta])* pub $column: $crate::column::Column<$id, $row, { $cap }>,)+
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

            pub fn len(&self) -> usize {
                usize::from(self.len)
            }

            pub fn is_empty(&self) -> bool {
                self.len == 0
            }

            /// The ids of the live rows, in order.
            pub fn ids(&self) -> impl DoubleEndedIterator<Item = $id> + ExactSizeIterator + Clone + use<> {
                <$id>::first(self.len())
            }

            /// The id of row `index`, if it is live.
            pub fn id(&self, index: usize) -> Option<$id> {
                if index < self.len() { <$id>::new(index) } else { None }
            }

            /// Adds one at the end, or says the table is full.
            pub fn push(&mut self, whole: $whole) -> Result<$id, $crate::column::Full> {
                let full = $crate::column::Full { table: stringify!($name), capacity: $cap };
                let id = <$id>::new(self.len()).filter(|_| self.len() < $cap).ok_or(full)?;
                $(self.$column[id] = whole.$column;)+
                self.len += 1;
                Ok(id)
            }

            pub fn row(&self, id: $id) -> $whole {
                $whole { $($column: self.$column[id],)+ }
            }

            /// Takes one out; those after it move one down and keep their order.
            pub fn remove(&mut self, id: $id) {
                if id.index() < self.len() {
                    $(self.$column.close_gap(id.index(), self.len());)+
                    self.len -= 1;
                }
            }

            pub fn clear(&mut self) {
                if self.len != 0 {
                    self.len = 0;
                    $(self.$column.first_mut(0);)+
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
            pub const EMPTY: Self = Self { $($column: $crate::column::Column::EMPTY,)+ };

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
                    $($crate::column::Column::place($crate::column::field_room(&raw mut (*table).$column));)+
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

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.as_slice().iter()
    }

    /// Adds one at the end, or says the list is full; `list` names it in what is said.
    pub fn push(&mut self, thing: T, list: &'static str) -> Result<(), Full> {
        let len = self.len();
        let room = self.things.get_mut(len).ok_or(Full { table: list, capacity: Self::CAPACITY })?;
        *room = thing;
        self.len += 1;
        Ok(())
    }

    pub fn clear(&mut self) {
        self.len = 0;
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
