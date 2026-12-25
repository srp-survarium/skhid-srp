//! Which configs stand composed, one entry for each project that was built of one.

/// The config's id: its address.
pub type ConfigId = u32;

pub struct Book<R> {
    held: Vec<(ConfigId, R)>,
}

impl<R> Book<R> {
    pub const fn new() -> Self {
        Self { held: Vec::new() }
    }

    /// The newest entry of `config`.
    pub fn of(&self, config: ConfigId) -> Option<&R> {
        self.held.iter().rev().find(|(held, _)| *held == config).map(|(_, root)| root)
    }

    pub fn hold(&mut self, config: ConfigId, root: R) {
        self.held.push((config, root));
    }

    /// The oldest entry of `config`, taken out as its project goes, and whether no other project
    /// still stands on that config.
    pub fn release(&mut self, config: ConfigId) -> Option<(R, bool)> {
        let at = self.held.iter().position(|(held, _)| *held == config)?;
        let (_, root) = self.held.remove(at);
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
        book.hold(1, 'a');
        book.hold(2, 'b');
        book.hold(1, 'c');
        assert_eq!(book.of(1), Some(&'c'));
        assert_eq!(book.release(1), Some(('a', false)));
        assert_eq!(book.release(1), Some(('c', true)));
        assert_eq!(book.release(2), Some(('b', true)));
        assert!(book.of(1).is_none());
    }
}
