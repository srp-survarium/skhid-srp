//! The clan's members as the window lists them.
use super::super::ids::AccountId;
use super::message::Member;

/// In the server's order: by rank, the highest first, then as they came to
/// the clan. The window neither sorts nor filters them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Roster {
    members: Vec<Member>,
    /// Its place in the list, which is of nobody only while that is empty.
    chosen: usize,
    own: Option<AccountId>,
}

impl Roster {
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    pub fn get(&self, account: AccountId) -> Option<&Member> {
        self.members.iter().find(|member| member.account == account)
    }

    /// The lit row, which the buttons are about.
    pub fn chosen(&self) -> Option<&Member> {
        self.members.get(self.chosen)
    }

    /// The player's own row.
    pub fn own(&self) -> Option<&Member> {
        self.get(self.own?)
    }

    /// All but the player: whom the search for the clan's team offers.
    pub fn others(&self) -> impl Iterator<Item = &Member> {
        self.members
            .iter()
            .filter(|member| Some(member.account) != self.own)
    }

    /// As the server looks a typed name up.
    pub fn named(&self, name: &str) -> Option<&Member> {
        self.members
            .iter()
            .find(|member| member.name.eq_ignore_ascii_case(name))
    }

    /// The chosen member stays chosen. Where they left, the one now in
    /// their place is.
    pub(super) fn told(&mut self, members: Vec<Member>, me: &str) {
        let chosen = self.chosen().map(|member| member.account);
        let place = members
            .iter()
            .position(|member| Some(member.account) == chosen);
        let last = members.len().saturating_sub(1);
        self.chosen = place.unwrap_or(self.chosen.min(last));
        self.members = members;
        self.find_own(me);
    }

    /// The rows name the player, and only the account stays when they get
    /// another name.
    pub(super) fn find_own(&mut self, me: &str) {
        let own = self.members.iter().find(|member| member.name == me);
        self.own = own.map(|member| member.account).or(self.own);
    }

    pub(super) fn choose(&mut self, account: AccountId) {
        let place = self
            .members
            .iter()
            .position(|member| member.account == account);
        self.chosen = place.unwrap_or(self.chosen);
    }
}
