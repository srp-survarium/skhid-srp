//! Why no room is entered now, by the loadouts, the hour and the squad
//! (`docs/notes/presets.md`): what greys Play, Join, New room and Player vs
//! Bots, and what their tips say.
use super::super::ids::Grade;
use super::super::kits::loadouts::{Block, Blocks, Loadouts as List};
use super::terms::Cap;

/// What the loadouts say of going into a room.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) enum Loadouts {
    /// Not told yet: every button is grey, without a reason.
    #[default]
    Unknown,
    /// The kits can play.
    Ready,
    Barred(Barred),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Barred {
    /// One at least.
    blocks: Blocks,
    /// To the planned maintenance.
    minutes: Option<u32>,
    /// The other loadouts that can play. A room's cap may let one of them in.
    others: Vec<Grade>,
}

impl Loadouts {
    pub fn of(list: &List) -> Self {
        if list.blocks.none() {
            return Self::Ready;
        }
        let others = list
            .saved
            .iter()
            .filter(|saved| saved.loadout != list.active);
        Self::Barred(Barred {
            blocks: list.blocks,
            minutes: list.maintenance,
            others: others.filter_map(|saved| saved.grade).collect(),
        })
    }

    /// A kit that cannot play is warned of in the room.
    pub(super) fn may_make(&self) -> bool {
        match self {
            Self::Unknown => false,
            Self::Ready => true,
            Self::Barred(barred) => !barred.is_maintenance(),
        }
    }

    /// The server offers a loadout that can play instead of one that cannot.
    pub(super) fn may_enter(&self, cap: Cap) -> bool {
        match self {
            Self::Unknown => false,
            Self::Ready => true,
            Self::Barred(barred) => {
                !barred.is_maintenance() && barred.others.iter().any(|&grade| cap.lets_in(grade))
            }
        }
    }

    pub(super) fn reasons(&self) -> impl Iterator<Item = Reason> {
        let barred = match self {
            Self::Unknown | Self::Ready => None,
            Self::Barred(barred) => Some(barred),
        };
        barred.into_iter().flat_map(|barred| {
            let minutes = barred.minutes.unwrap_or(0);
            barred.blocks.iter().map(move |block| match block {
                Block::Locked => Reason::Locked,
                Block::SharedSlot => Reason::SharedSlot,
                Block::PocketTwice => Reason::PocketTwice,
                Block::Ammunition => Reason::Ammunition,
                Block::Weapon => Reason::Weapon,
                Block::Maintenance => Reason::Maintenance { minutes },
            })
        })
    }
}

impl Barred {
    fn is_maintenance(&self) -> bool {
        self.blocks.iter().any(|block| block == Block::Maintenance)
    }
}

/// A line of the tip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reason {
    /// A squad's leader chooses the room for both.
    NotSquadLeader,
    Locked,
    SharedSlot,
    PocketTwice,
    Ammunition,
    Weapon,
    Maintenance {
        minutes: u32,
    },
}

impl Reason {
    /// Its text, shown without a full stop at the end. The maintenance's
    /// takes the minutes.
    pub fn key(self) -> &'static str {
        match self {
            Self::NotSquadLeader => "st_srp_rooms_code_17",
            Self::Locked => "st_srp_loadout_block_locked",
            Self::SharedSlot => "st_srp_loadout_block_shared_slot",
            Self::PocketTwice => "st_srp_loadout_block_pocket_twice",
            Self::Ammunition => "st_srp_loadout_block_ammo",
            Self::Weapon => "st_srp_loadout_block_weapon",
            Self::Maintenance { .. } => "st_srp_loadout_block_maintenance",
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::super::kits::message::Message as Kits;
    use super::super::super::message::{Message, tests::answer};
    use super::*;

    /// The server's list with these blocks. The loadout worn is the first,
    /// of grade 7, and those after it that can play have these grades.
    pub(crate) fn loadouts(blocks: u8, minutes: i32, others: &[u8]) -> Loadouts {
        let mut rows = vec![
            format!("P2;L;0;0;1;{blocks};{minutes}"),
            "1;1;7;1".to_owned(),
        ];
        rows.extend((2..=5).map(|loadout| match others.get(loadout - 2) {
            Some(grade) => format!("{loadout};1;{grade};1"),
            None => format!("{loadout};0;-1;1"),
        }));
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        match answer(2_090_000_000, &rows) {
            Ok(Message::Kits(Kits::Loadouts(list))) => Loadouts::of(&list),
            other => panic!("{other:?}"),
        }
    }

    fn reasons(loadouts: &Loadouts) -> Vec<Reason> {
        loadouts.reasons().collect()
    }

    #[test]
    fn the_servers_list_says_why_no_room_is_entered() {
        assert_eq!(loadouts(0, 45, &[9]), Loadouts::Ready);
        assert_eq!(reasons(&Loadouts::Ready), []);
        assert_eq!(reasons(&Loadouts::Unknown), []);

        let kit = loadouts(1 + 2 + 4 + 8 + 16, -1, &[9, 11]);
        use Reason::*;
        assert_eq!(
            reasons(&kit),
            [Locked, SharedSlot, PocketTwice, Ammunition, Weapon]
        );
        assert!(kit.may_make());
        let up_to = |grade| Cap::UpTo(Grade::new(grade));
        assert!(kit.may_enter(Cap::Any) && kit.may_enter(up_to(9)));
        // The one worn is of 7, and is the one that cannot play.
        assert!(!kit.may_enter(up_to(8)));

        let hour = loadouts(8 + 32, 12, &[9]);
        assert_eq!(reasons(&hour), [Ammunition, Maintenance { minutes: 12 }]);
        assert!(!hour.may_make() && !hour.may_enter(Cap::Any));
    }
}
