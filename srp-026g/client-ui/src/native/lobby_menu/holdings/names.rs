//! The names the player gives things and loadouts, `docs/notes/item-names.md`.
use super::super::inventory::message::{Names as Page, NamesFor};
use std::collections::{BTreeMap, VecDeque};

/// A name as the server takes one (`session::v026g::item_names`): no blanks
/// at its ends, and what 63 bytes hold of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct GivenName(String);

impl GivenName {
    const BYTES: usize = 63;

    /// `None` for no name, which gives the stock one back.
    pub fn new(typed: &str) -> Option<Self> {
        let name = typed.trim();
        let name = &name[..name.floor_char_boundary(Self::BYTES)];
        (!name.is_empty()).then(|| Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// As the game sends it: an empty one gives the stock name back.
    pub fn sent(name: Option<&Self>) -> String {
        name.map(|name| name.0.clone()).unwrap_or_default()
    }
}

/// The names of the account's things, or of its loadouts.
#[derive(Debug)]
pub(crate) struct Names<K> {
    /// The server's.
    told: BTreeMap<K, GivenName>,
    /// Renames it has not answered, the oldest first.
    asked: VecDeque<(K, Option<GivenName>)>,
    /// The pages that came of a list whose last one has not.
    pages: BTreeMap<K, GivenName>,
}

impl<K: Copy + Ord> Names<K> {
    pub fn new() -> Self {
        Self {
            told: BTreeMap::new(),
            asked: VecDeque::new(),
            pages: BTreeMap::new(),
        }
    }

    pub fn told(&mut self, page: Page<impl Into<K>>) {
        if page.page == 0 {
            self.pages.clear();
        }
        let names = page.names.into_iter();
        self.pages
            .extend(names.filter_map(|(key, name)| Some((key.into(), GivenName::new(&name)?))));
        if page.page.checked_add(1) != Some(page.pages) {
            return;
        }
        self.told = std::mem::take(&mut self.pages);
        match page.why {
            NamesFor::SignIn => self.asked.clear(),
            NamesFor::Rename => {
                self.asked.pop_front();
            }
            NamesFor::Change => {}
        }
    }

    pub fn ask(&mut self, key: K, name: Option<GivenName>) {
        self.asked.push_back((key, name));
    }

    /// The oldest rename of it is never sent.
    pub fn forget(&mut self, key: K) {
        if let Some(at) = self.asked.iter().position(|(asked, _)| *asked == key) {
            self.asked.remove(at);
        }
    }

    /// The server's, with the renames it has not answered.
    pub fn shown(&self, now: impl Fn(K) -> K) -> BTreeMap<K, GivenName> {
        let mut names = self.told.clone();
        for (key, name) in &self.asked {
            match name {
                Some(name) => names.insert(now(*key), name.clone()),
                None => names.remove(&now(*key)),
            };
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The server's `a_name_is_trimmed_and_cut_and_an_empty_one_is_none`.
    #[test]
    fn a_name_is_what_the_server_makes_of_it() {
        let given = |typed: &str| GivenName::new(typed).map(|name| name.0);
        assert_eq!(given("  feather ").as_deref(), Some("feather"));
        assert_eq!(given("   "), None);
        assert_eq!(given(&"п".repeat(40)), Some("п".repeat(31)));
        assert_eq!(given(&"x".repeat(100)), Some("x".repeat(63)));
    }

    fn page(why: NamesFor, [page, pages]: [u8; 2], names: &[(u32, &str)]) -> Page<u32> {
        let names = names.iter().map(|&(key, name)| (key, name.to_owned()));
        Page {
            why,
            page,
            pages,
            names: names.collect(),
        }
    }

    fn shown(names: &Names<u32>) -> Vec<(u32, String)> {
        let shown = names.shown(|key| key).into_iter();
        shown.map(|(key, name)| (key, name.0)).collect()
    }

    #[test]
    fn a_list_is_taken_with_its_last_page() {
        let mut names = Names::new();
        names.told(page(NamesFor::SignIn, [0, 1], &[(1, "Old")]));
        names.told(page(NamesFor::Change, [0, 2], &[(2, "Quill")]));
        assert_eq!(shown(&names), [(1, "Old".into())]);
        // The list begins again.
        names.told(page(NamesFor::Change, [0, 2], &[(3, "Fang")]));
        names.told(page(NamesFor::Change, [1, 2], &[(4, "Rook")]));
        assert_eq!(shown(&names), [(3, "Fang".into()), (4, "Rook".into())]);
    }

    #[test]
    fn renames_lie_over_the_servers_names_until_each_is_answered() {
        let mut names = Names::new();
        names.told(page(NamesFor::SignIn, [0, 1], &[(1, "Old"), (2, "Quill")]));
        names.ask(1, GivenName::new("New"));
        names.ask(2, None);
        assert_eq!(shown(&names), [(1, "New".into())]);
        // A named thing sold meanwhile answers neither.
        names.told(page(NamesFor::Change, [0, 1], &[(1, "Old"), (2, "Quill")]));
        assert_eq!(shown(&names), [(1, "New".into())]);
        // The first refused, the second done.
        names.told(page(NamesFor::Rename, [0, 1], &[(1, "Old"), (2, "Quill")]));
        assert_eq!(shown(&names), [(1, "Old".into())]);
        names.told(page(NamesFor::Rename, [0, 1], &[(1, "Old")]));
        assert_eq!(shown(&names), [(1, "Old".into())]);

        names.ask(1, None);
        names.ask(3, GivenName::new("Fang"));
        names.forget(3);
        assert_eq!(shown(&names), []);
        // A sign-in answers all that waited.
        names.told(page(NamesFor::SignIn, [0, 1], &[(1, "Old")]));
        assert_eq!(shown(&names), [(1, "Old".into())]);
    }
}
