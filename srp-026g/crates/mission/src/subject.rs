use crate::Name;

/// A character, a group, a side or all players.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    Humans,
    Character(Name),
    Company(Company),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Company {
    Group(Name),
    Side(Name),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// Where the player is who is nearest to whatever the place is for.
    NearestHuman,
    Point(Name),
    Character(Name),
    Crate(Name),
    Thing(Name),
}
