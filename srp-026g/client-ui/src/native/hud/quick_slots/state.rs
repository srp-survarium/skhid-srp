//! What a cell shows, of its item and of what the item does.
#![forbid(unsafe_code)]
use super::{Activity, Icon, Item, Kind, Seconds, Share};
use std::{fmt, time::Duration};

/// What the icon says of the item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mood {
    Plain,
    /// Taken, not working yet.
    Waiting,
    /// A bullet stopped it.
    Interrupted,
    /// Oxygen Rush: the seconds are lit.
    Boosted,
    /// Switched off by another artefact.
    Disabled,
}

/// A cell as it is drawn.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Face {
    pub icon: Icon,
    pub kind: Kind,
    pub mood: Mood,
    pub count: u32,
    pub key: String,
    /// The count, or an artefact's power.
    pub badge: String,
    pub cooldown: Option<Share>,
    pub seconds: Option<Seconds>,
}

/// An artefact's power, in whole per cent of a fresh copy's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Power(u32);

impl Power {
    fn of(millionths: u32) -> Self {
        const PER_CENT: u32 = 10_000;
        Self(if millionths < PER_CENT {
            0
        } else {
            millionths.saturating_add(PER_CENT / 2) / PER_CENT
        })
    }
}

impl fmt::Display for Power {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            0 => f.write_str("<1%"),
            per_cent => write!(f, "{per_cent}%"),
        }
    }
}

/// What a use took off a copy's power. The game tells of it at the press,
/// the player sees it when the copy has done its work.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Loss {
    None,
    /// The copy works with the power it had.
    Working {
        with: Power,
    },
    /// It cools down: both powers show.
    Told {
        from: Power,
        since: Duration,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Wear {
    copy: u32,
    master: bool,
    uses: u32,
    power: Power,
    loss: Loss,
}

impl Wear {
    const TOLD_FOR: Duration = Duration::from_millis(1200);

    /// The same copy's next state after `old`. Between two uses its power
    /// climbs back.
    fn after(self, old: Self, cooling: bool, now: Duration) -> Self {
        let loss = if old.uses == self.uses {
            match old.loss {
                Loss::Working { with } if cooling => Loss::Told {
                    from: with,
                    since: now,
                },
                Loss::Told { since, .. } if now.saturating_sub(since) >= Self::TOLD_FOR => {
                    Loss::None
                }
                loss => loss,
            }
        } else {
            let shown = match old.loss {
                Loss::Working { with } => with,
                Loss::None | Loss::Told { .. } => old.power,
            };
            if old.uses < self.uses && shown != self.power {
                Loss::Working { with: shown }
            } else {
                Loss::None
            }
        };
        Self { loss, ..self }
    }

    fn same_copy(&self, other: &Self) -> bool {
        (self.copy, self.master) == (other.copy, other.master)
    }

    fn badge(&self) -> String {
        match self.loss {
            Loss::None => self.power.to_string(),
            Loss::Working { with } => with.to_string(),
            // In plain ASCII: the art's letters have no arrow.
            Loss::Told { from, .. } => format!("{from} -> {}", self.power),
        }
    }
}

/// As much of an activity as a cell shows.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Doing {
    #[default]
    Idle,
    Waiting(Share),
    Active(Option<Seconds>),
    Interrupted,
    Boosted,
    Worn(Wear),
    Disabled,
}

impl Doing {
    fn next(self, activity: Activity, cooling: bool, now: Duration) -> Self {
        match activity {
            Activity::Idle => Self::Idle,
            Activity::Waiting { left, whole } => Self::Waiting(Share::of(left, whole)),
            Activity::Active { left } => Self::Active(Seconds::left(left)),
            Activity::Interrupted => Self::Interrupted,
            Activity::Boosted => Self::Boosted,
            Activity::Disabled => Self::Disabled,
            Activity::Worn {
                copy,
                uses,
                power,
                master,
            } => {
                let wear = Wear {
                    copy,
                    master,
                    uses,
                    power: Power::of(power),
                    loss: Loss::None,
                };
                Self::Worn(match self {
                    Self::Worn(old) if old.same_copy(&wear) => wear.after(old, cooling, now),
                    _ => wear,
                })
            }
        }
    }
}

/// All the game said of a cell since the match began.
#[derive(Default)]
pub(super) struct Contents {
    item: Option<Item>,
    doing: Doing,
}

impl Contents {
    pub fn fill(&mut self, item: Item) {
        self.item = Some(item);
    }

    /// Whether the cell looks otherwise for it.
    pub fn tell(&mut self, activity: Activity, now: Duration) -> bool {
        let cooling = self
            .item
            .as_ref()
            .is_some_and(|item| item.cooldown.is_some());
        let next = self.doing.next(activity, cooling, now);
        let changed = next != self.doing;
        self.doing = next;
        changed
    }

    /// `None` for a cell that does not show.
    pub fn face(&self) -> Option<Face> {
        let item = self.item.as_ref()?;
        let plain = Face {
            icon: item.icon,
            kind: item.kind,
            mood: Mood::Plain,
            count: item.count,
            key: item.key.clone().unwrap_or_default(),
            badge: if item.count > 1 {
                format!("x{}", item.count)
            } else {
                String::new()
            },
            cooldown: item.cooldown,
            seconds: item.timer,
        };
        // An activity of the other kind of item is a tick old: the game says
        // first what a cell does, then what lies in it.
        Some(match (item.kind, self.doing) {
            (Kind::Container, Doing::Worn(wear)) => Face {
                badge: wear.badge(),
                ..plain
            },
            (Kind::Container, Doing::Disabled) => Face {
                mood: Mood::Disabled,
                ..plain
            },
            // The last one of a stack keeps its cell while it works.
            (Kind::Stack, Doing::Waiting(share)) => Face {
                mood: Mood::Waiting,
                cooldown: Some(share),
                ..plain
            },
            (Kind::Stack, Doing::Active(left)) => Face {
                cooldown: None,
                seconds: left.or(item.timer),
                ..plain
            },
            (Kind::Stack, Doing::Interrupted) => Face {
                mood: Mood::Interrupted,
                cooldown: None,
                ..plain
            },
            (Kind::Stack, _) if !item.held() => return None,
            (Kind::Stack, Doing::Boosted) => Face {
                mood: Mood::Boosted,
                ..plain
            },
            (Kind::Stack | Kind::Container, _) => plain,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn item(kind: Kind, count: u32) -> Item {
        Item {
            icon: Icon { row: 15, column: 1 },
            kind,
            count,
            cooldown: Share::new(40),
            timer: Seconds::new(12),
            key: Some("4".into()),
        }
    }

    fn waiting(left: u32) -> Activity {
        Activity::Waiting {
            left: left * MS,
            whole: 1500 * MS,
        }
    }

    fn worn(uses: u32, power: u32) -> Activity {
        Activity::Worn {
            copy: 7,
            uses,
            power,
            master: false,
        }
    }

    #[test]
    fn neither_of_the_two_calls_undoes_the_other() {
        let active = Activity::Active { left: 4001 * MS };
        for kind in [Kind::Stack, Kind::Container] {
            for activity in [
                Activity::Idle,
                waiting(700),
                active,
                Activity::Interrupted,
                Activity::Boosted,
                worn(1, 800_000),
                Activity::Disabled,
            ] {
                let (mut filled, mut told) = (Contents::default(), Contents::default());
                filled.fill(item(kind, 2));
                filled.tell(activity, MS);
                told.tell(activity, MS);
                assert_eq!(told.face(), None);
                told.fill(item(kind, 2));
                assert_eq!(filled.face(), told.face(), "{kind:?} {activity:?}");
                assert!(!told.tell(activity, 2 * MS), "said again");
            }
        }
    }

    #[test]
    fn the_last_of_a_stack_keeps_its_cell_while_it_works() {
        let mut cell = Contents::default();
        cell.fill(item(Kind::Stack, 0));
        assert_eq!(cell.face(), None);
        cell.tell(waiting(750), MS);
        let face = cell.face().unwrap();
        assert_eq!((face.mood, face.badge.as_str()), (Mood::Waiting, ""));
        assert_eq!(face.cooldown, Share::new(50));
        cell.tell(Activity::Active { left: 1001 * MS }, MS);
        let face = cell.face().unwrap();
        assert_eq!((face.cooldown, face.seconds), (None, Seconds::new(2)));
        cell.tell(Activity::Interrupted, MS);
        assert_eq!(cell.face().unwrap().mood, Mood::Interrupted);
        for over in [Activity::Idle, Activity::Boosted] {
            cell.tell(over, MS);
            assert_eq!(cell.face(), None);
        }
        // An empty container has no item to run out of.
        cell.fill(item(Kind::Container, 0));
        assert!(cell.face().is_some());
    }

    #[test]
    fn a_wait_shows_until_it_is_over() {
        let share = |left: u32, whole: u32| Share::of(left * MS, whole * MS);
        for (left, whole, per_cent) in [(1500, 1500, 100), (1, 1500, 1), (0, 1500, 1)] {
            assert_eq!(Some(share(left, whole)), Share::new(per_cent));
        }
        assert_eq!(Some(share(900, 0)), Share::new(1));
        assert_eq!(Some(share(16, 1500)), Share::new(2));
        assert_eq!(Seconds::left(Duration::ZERO), None);
        assert_eq!(Seconds::left(1000 * MS), Seconds::new(1));
    }

    /// What the badge says after each of these, a tenth of a second apart.
    fn badges(told: &[(Activity, bool)]) -> Vec<String> {
        let mut cell = Contents::default();
        let mut badges = Vec::new();
        for (&(activity, cooling), at) in told.iter().zip(1..) {
            let mut item = item(Kind::Container, 1);
            item.cooldown = Share::new(if cooling { 50 } else { 0 });
            cell.fill(item);
            cell.tell(activity, at * 100 * MS);
            badges.push(cell.face().unwrap().badge);
        }
        badges
    }

    #[test]
    fn a_use_is_told_when_the_copy_has_done_its_work() {
        let (fresh, once) = (worn(0, 1_150_000), worn(1, 920_000));
        let mut told = vec![(fresh, false), (once, false), (once, false)];
        told.extend([(once, true); 14]);
        let mut badges = badges(&told);
        assert_eq!(badges.drain(..3).as_slice(), ["115%"; 3]);
        // Shown for 1.2 seconds.
        assert_eq!(badges.drain(..12).as_slice(), ["115% -> 92%"; 12]);
        assert_eq!(badges, ["92%"; 2]);
    }

    #[test]
    fn a_powers_climb_and_another_copy_are_no_use() {
        let other = Activity::Worn {
            copy: 8,
            uses: 3,
            power: 409_600,
            master: true,
        };
        let back = [
            (worn(2, 640_000), true),
            (worn(2, 712_345), true),
            // The use is back.
            (worn(1, 800_000), true),
            (other, true),
            // Pressed again before the last loss was told.
            (worn(0, 1_000_000), false),
            (worn(1, 800_000), false),
            (worn(2, 640_000), false),
            (worn(2, 640_000), true),
        ];
        assert_eq!(
            badges(&back),
            [
                "64%",
                "71%",
                "80%",
                "41%",
                "100%",
                "100%",
                "100%",
                "100% -> 64%"
            ]
        );
    }

    #[test]
    fn a_power_is_never_nothing() {
        let told = |power| Power::of(power).to_string();
        assert_eq!(told(0), "<1%");
        assert_eq!(told(9_999), "<1%");
        assert_eq!(told(10_000), "1%");
        assert_eq!(told(1_035_000), "104%");
    }
}
