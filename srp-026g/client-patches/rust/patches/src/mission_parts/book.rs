//! Which configs stand composed, one entry for each project that was built of one.

/// The config's id: its address.
pub type ConfigId = u32;

/// Projects that can stand composed at once: the game has one, two while it makes the next.
const HELD: usize = 4;

/// The entries, the oldest first, the free places after them.
pub struct Book<R> {
    held: [Option<(ConfigId, R)>; HELD],
}

impl<R> Book<R> {
    pub const fn new() -> Self {
        Self { held: [const { None }; HELD] }
    }

    /// The newest entry of `config`.
    pub fn of(&self, config: ConfigId) -> Option<&R> {
        self.held.iter().rev().flatten().find(|(held, _)| *held == config).map(|(_, root)| root)
    }

    /// Takes the entry in, or gives its root back if there is no place left.
    pub fn hold(&mut self, config: ConfigId, root: R) -> Result<(), R> {
        match self.held.iter_mut().find(|place| place.is_none()) {
            Some(place) => {
                *place = Some((config, root));
                Ok(())
            }
            None => Err(root),
        }
    }

    /// The oldest entry of `config`, taken out as its project goes, and whether no other project
    /// still stands on that config.
    pub fn release(&mut self, config: ConfigId) -> Option<(R, bool)> {
        let at = self.held.iter().position(|place| matches!(place, Some((held, _)) if *held == config))?;
        let (_, root) = self.held[at].take()?;
        self.held[at..].rotate_left(1);
        Some((root, self.of(config).is_none()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_project_of_a_config_to_go_gives_it_back() {
        let mut book = Book::new();
        assert!(book.release(1).is_none());
        assert_eq!(book.hold(1, 'a'), Ok(()));
        assert_eq!(book.hold(2, 'b'), Ok(()));
        assert_eq!(book.hold(1, 'c'), Ok(()));
        assert_eq!(book.of(1), Some(&'c'));
        assert_eq!(book.release(1), Some(('a', false)));
        assert_eq!(book.release(1), Some(('c', true)));
        assert_eq!(book.release(2), Some(('b', true)));
        assert!(book.of(1).is_none());
    }

    #[test]
    fn a_full_book_gives_the_root_back_and_a_released_place_is_taken_again() {
        let mut book = Book::new();
        for root in 0..HELD {
            assert_eq!(book.hold(1, root), Ok(()));
        }
        assert_eq!(book.hold(1, HELD), Err(HELD));
        assert_eq!(book.release(1), Some((0, false)));
        assert_eq!(book.hold(1, HELD), Ok(()));
        assert_eq!(book.of(1), Some(&HELD));
    }
}
