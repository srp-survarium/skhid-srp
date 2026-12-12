//! The file's looks, twice a second: a save is taken when the file has stood unchanged for two
//! looks in a row (an editor that writes in two steps is never read half way). The file as it
//! stands at a match's first look is no save (the game made it, or it is the last match's).

/// What a look sees of the file: its last write and size, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Missing,
    File { written: u64, size: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watch {
    /// No look yet this match.
    First,
    /// The file as taken (or as it stood at the first look).
    Taken(Seen),
    /// Changed since: seen so at one look.
    Changing(Seen),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Nothing,
    /// The first look found no file: make it.
    Make,
    /// The file stood unchanged for two looks: read it.
    Take,
}

impl Watch {
    pub fn look(self, seen: Seen) -> (Watch, Look) {
        match self {
            Watch::First => (Watch::Taken(seen), if seen == Seen::Missing { Look::Make } else { Look::Nothing }),
            Watch::Taken(taken) if taken == seen => (self, Look::Nothing),
            Watch::Changing(last) if last == seen && seen != Seen::Missing => (Watch::Taken(seen), Look::Take),
            Watch::Taken(_) | Watch::Changing(_) => (Watch::Changing(seen), Look::Nothing),
        }
    }
}

/// Looks this far apart, ms.
pub const EVERY: u32 = 500;

#[cfg(test)]
mod tests {
    use super::*;

    const A: Seen = Seen::File { written: 10, size: 100 };
    const B: Seen = Seen::File { written: 11, size: 100 };
    const C: Seen = Seen::File { written: 11, size: 120 };

    #[test]
    fn the_first_look_takes_nothing_and_makes_a_missing_file() {
        assert_eq!(Watch::First.look(A), (Watch::Taken(A), Look::Nothing));
        assert_eq!(Watch::First.look(Seen::Missing), (Watch::Taken(Seen::Missing), Look::Make));
    }

    #[test]
    fn a_change_is_taken_once_it_stood_for_two_looks() {
        let (w, look) = Watch::Taken(A).look(A);
        assert_eq!((w, look), (Watch::Taken(A), Look::Nothing));
        let (w, look) = w.look(B);
        assert_eq!(look, Look::Nothing);
        // Written again between the looks: wait on.
        let (w, look) = w.look(C);
        assert_eq!(look, Look::Nothing);
        let (w, look) = w.look(C);
        assert_eq!((w, look), (Watch::Taken(C), Look::Take));
        assert_eq!(w.look(C).1, Look::Nothing);
        // Deleted: nothing to take; put back as it was taken: nothing either.
        let (w, _) = w.look(Seen::Missing);
        assert_eq!(w.look(Seen::Missing).1, Look::Nothing);
        let (w, look) = Watch::Taken(Seen::Missing).look(A);
        assert_eq!(look, Look::Nothing);
        assert_eq!(w.look(A).1, Look::Take);
    }
}
