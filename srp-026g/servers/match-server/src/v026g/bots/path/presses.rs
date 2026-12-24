//! How a route's links are pressed: a jump's keys and its window, a drop's line and where its key is let go, a riser's press.

use mapdata::Vec3;

/// A pressed jump farther across than this falls short for a body the artefact slows (`Carried::slows_much`), metres. Its carriers on levels 1
/// to 5 made 2 such jumps and gave up 7; of the shorter ones, most of them onto a rail, they made 11 and gave up 3.
const LONG_JUMP_M: f32 = 1.25;

/// A pressed jump up by more than this ...
const HIGH_JUMP_M: f32 = 0.9;
/// ... is one that he keeps off from this far across on, metres. In 80 matches of Artifact Hunt its carriers made 39 of 42 shorter ones that
/// rise up to 1.25 m, and 3 of 6 farther ones, for which they stood lining up for seconds; bots without it 1160 of 1233 and 23 of 41, those
/// pressed at a sprint, which a carrier has not, left out.
const HIGH_JUMP_ACROSS_M: f32 = 0.9;

/// Whether a pressed jump, `across` and `up`, metres, is too much for a body the artefact slows.
fn jump_is_strenuous(across: f32, up: f32) -> bool {
    across > LONG_JUMP_M || up > HIGH_JUMP_M && across > HIGH_JUMP_ACROSS_M
}

/// A crack that the grid has a body walk over without a jump, farther across than this between the floors at its sides, metres. The grid's walk
/// gets over it at one go; the bot's lip guard reckons with a stop at any moment, sees it fall, and holds the body at the edge. In 80 matches of
/// Artifact Hunt bots were stuck 56 times at cracks of 1 m and wider, 15 of them carriers, 12 times at two of 0.75 m, and never at a narrower
/// one. Over another of 0.75 m, where none was stuck, goes the good way out of a spawn on level_03.
const WIDE_CRACK_M: f32 = 0.8;

/// Whether `link`, `across` and `up`, metres, is too much for such a body: a pressed jump by [`jump_is_strenuous`], a crack that it is to walk
/// over by [`WIDE_CRACK_M`]. A drop it walks off is not, nor an edge that others climb at a sprint and it by a jump.
fn is_strenuous(link: &mapdata::OffLink, across: f32, up: f32) -> bool {
    match (Leap::of_link(link), link.kind, link.press) {
        (Some(_), ..) => jump_is_strenuous(across, up),
        (None, mapdata::LinkKind::GapJump, mapdata::grid::gap::Takeoff::WalkOff) => across > WIDE_CRACK_M,
        (None, ..) => false,
    }
}

/// The links of `grid` that are too much for such a body ([`is_strenuous`]), as steps for a search to keep off. Only its own route search asks:
/// the way the others reckon it to walk (`Tactics::carrier_static_way`: its escorts, the enemies' posts, the map check) still takes them.
pub(crate) fn strenuous_links(grid: &mapdata::WalkGrid) -> mapdata::regions::ShutWalks {
    let strenuous = |link: &&mapdata::OffLink| {
        let (from, to) = (grid.position(link.from), grid.position(link.to));
        is_strenuous(link, from.distance_xz(to), to.y - from.y)
    };
    mapdata::regions::ShutWalks::shut_walks_of(grid.off_links().iter().filter(strenuous).map(|link| (link.from, link.to)).collect())
}

/// How a route's jump is pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Leap {
    /// Up a jump link: the motor presses as it walks over the take-off.
    Ledge,
    /// Up a jump link above the grid body's standing jump (`Body::max_jump`): a sprint jump, run up to at a sprint. The
    /// planner labels each jump link once, from the grid it plans on; the motor reads the label.
    SprintLedge,
    /// Across a gap or rim link (`mapdata::grid::gap`, `grid::rim`) by the short jump, pressed as the grid flew it
    /// ([`GapPress`]).
    Gap(GapPress),
    /// Across a gap or rim link by the sprint jump (`mapdata::grid::gap::Takeoff::Sprint`), pressed as the grid flew it
    /// ([`SprintPress`]): with `Feel::sprint_gaps` run straight along the link's way from its run-up at a sprint (A386); off,
    /// a walking gap jump at the sprint's lead.
    SprintGap(SprintPress),
}

/// [A386] How a link's short jump is pressed, as the grid flew it (A385-FORMAT §1): at the walk cap, or `steps` steps into a
/// walk-up from a stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WalkPress {
    /// From the walk at the body's walk cap (`mapdata::controller::jump::Kind::Walk`).
    Cap,
    /// From a stand, pressed on the walk-up's step `steps` (0: a standing jump; `jump::Kind::Slow`, `gap::Takeoff::Slow`).
    Slow(u8),
}

/// [A386] A gap or rim link's short jump as the grid flew it: where the body is at the press (`lead` before the take-off's
/// centre, along the link's way), how it got there ([`WalkPress`]), and how robust the press is ([`mapdata::Share`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GapPress {
    pub(crate) lead: mapdata::PressLead,
    pub(crate) walk: WalkPress,
    pub(crate) share: mapdata::Share,
    /// [A386 R83/R94] Where the press is aimed off the link's line ([`PressAim`]).
    pub(crate) aim: PressAim,
    /// [retarget] The grid way the press was flown along (`mapdata::grid::gap::OffLink::way`); None: the link's own line, from
    /// the take-off to the landing ([`Leap::press_way`]).
    pub(crate) way: Option<mapdata::grid::GridWay>,
}

/// [A386 R83/R94] A press aimed off its link's line, as the grid flew it: the builder's [`mapdata::grid::Aim`] (`R83-FORMAT.md`,
/// the off-link record's byte 9): the press point `side_m` to the link's way's right of the straight one, the heading turned
/// `turn_rad` counter-clockwise seen from above (`controller::jump::press_point`, `neighbour_flights`'s heading). Straight for
/// every link of a file before it.
pub(crate) type PressAim = mapdata::grid::Aim;

/// [A386] A sprint link's jump as the grid flew it: its lead and share, and the link's best walking press (at the walk cap)
/// onto the same floor for a body the client refuses the sprint (A385-FORMAT §5): None where no walking press lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SprintPress {
    pub(crate) lead: mapdata::PressLead,
    pub(crate) share: mapdata::Share,
    pub(crate) walk: Option<GapPress>,
    /// [A386 R83/R94] Where the press is aimed off the link's line ([`PressAim`]).
    pub(crate) aim: PressAim,
    /// [item 10] What the keys do once the jump has landed, as the grid flew it ([`AfterLanding`]).
    pub(crate) after: AfterLanding,
    /// [retarget] The grid way the press was flown along, as [`GapPress::way`].
    pub(crate) way: Option<mapdata::grid::GridWay>,
}

/// [item 10] The keys after a sprint link's landing, as the grid flew it (`mapdata::controller::jump::Kind::SprintHeld`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AfterLanding {
    /// Let go at the landing (A385-FORMAT §1 "stays"; `Takeoff::Sprint`).
    LetGo,
    /// The forward key held on this many ground steps after the landing, at the walk cap, then let go (`Takeoff::SprintHeld`,
    /// `jump::HELD_STEPS`).
    Held { steps: u32 },
}

/// [C2 riser] A route's Walk link up a riser ([`Route::riser_ahead`]): its top, its take-off, and [A386] how the grid flew its
/// jump (A385 rule (d), `WalkGrid::riser`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RiserUp {
    pub(crate) top: Vec3,
    pub(crate) take_off: Vec3,
    pub(crate) press: RiserPress,
}

/// [A386] How the grid flew a riser's jump (`mapdata::grid::Riser`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RiserPress {
    /// The grid has no flown risers (built without `rim_jumps`): the jump at the face, as before A385.
    Unflown,
    /// The press that gets up it ([`Leap::Gap`] or [`Leap::SprintGap`]).
    Flown(Leap),
    /// No flown press gets up it.
    NoPress,
}

impl RiserPress {
    pub(super) fn of(riser: Option<mapdata::grid::Riser>) -> Self {
        match riser {
            None => Self::Unflown,
            Some(mapdata::grid::Riser::Pressed { press, share }) => Leap::of_press(press, share, None, PressAim::STRAIGHT, None).map_or(Self::NoPress, Self::Flown),
            Some(mapdata::grid::Riser::NoPress) => Self::NoPress,
        }
    }

    /// [S6] A sprint climb's riser ([`mapdata::grid::gap::Takeoff::Climb`]): its walking press (`OffLink::walk`, #1953), the
    /// press a body that may not sprint plays at it (`drive/riser.rs` `riser_gait`), as a sprint gap link's walking press is played
    /// (A385-FORMAT §5). Only a press on the climb's own line ([`PressAim::STRAIGHT`]): the riser gait presses facing the
    /// riser's way. With none, nothing is pressed (counted), as before.
    pub(super) fn of_climb(link: &mapdata::grid::gap::OffLink) -> Self {
        match link.walk {
            Some((lead, share)) if link.aim == PressAim::STRAIGHT => {
                Self::Flown(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share, aim: PressAim::STRAIGHT, way: None }))
            }
            _ => Self::NoPress,
        }
    }
}

impl Leap {
    /// [F1b, F3] The take-off window the grid stored for this press (`mapdata::grid::gap::Share::window`: the neighbourhood flights
    /// that land on the link's own top); None for a ledge, an unflown press, or one whose own press does not land.
    pub(crate) fn window(self) -> Option<mapdata::grid::gap::TakeoffWindow> {
        use mapdata::grid::gap::Takeoff;
        match self {
            Leap::Gap(GapPress { lead, walk, share, aim, .. }) => {
                let press = match walk {
                    WalkPress::Cap => Takeoff::Press(lead),
                    WalkPress::Slow(steps) => Takeoff::Slow { lead, steps },
                };
                share.window(press, aim)
            }
            Leap::SprintGap(SprintPress { lead, share, aim, after, .. }) => {
                let press = match after {
                    AfterLanding::LetGo => Takeoff::Sprint(lead),
                    AfterLanding::Held { .. } => Takeoff::SprintHeld(lead),
                };
                share.window(press, aim)
            }
            Leap::Ledge | Leap::SprintLedge => None,
        }
    }

    /// [A386 R83/R94] Where the press is aimed off the link's line ([`PressAim::STRAIGHT`] for a ledge).
    pub(crate) fn aim(self) -> PressAim {
        match self {
            Leap::Gap(GapPress { aim, .. }) | Leap::SprintGap(SprintPress { aim, .. }) => aim,
            Leap::Ledge | Leap::SprintLedge => PressAim::STRAIGHT,
        }
    }

    /// [A386] Whether the grid flew this press (a gap or rim link with a share, A385-FORMAT §2).
    pub(crate) fn flown(self) -> bool {
        match self {
            Leap::Gap(GapPress { share, .. }) | Leap::SprintGap(SprintPress { share, .. }) => share.flown().is_some(),
            Leap::Ledge | Leap::SprintLedge => false,
        }
    }


    /// [retarget] The line this press is lined up and pressed along, flat and unit, for a link from `take_off` to `landing`: the
    /// grid way the builder flew it along ([`GapPress::way`]) where it has one, else the line from the take-off to the landing
    /// (a ledge, a link no grid way flew, a file before). The builder flies every rim and gap press along one of the grid's 8 ways
    /// and keeps the link to the floor the flight rests on, which can lie off that way (Vector Laboratory day_2: 4,327 of 15,045
    /// pressed links 1 deg or more off it, 1,938 of them 15-22.5 deg); the press point and heading are on the way
    /// (`controller::jump::press_point`). None where the take-off and landing are one point across and no way is stored.
    pub(crate) fn press_way(self, take_off: Vec3, landing: Vec3) -> Option<[f32; 2]> {
        let stored = match self {
            Leap::Gap(GapPress { way, .. }) | Leap::SprintGap(SprintPress { way, .. }) => way,
            Leap::Ledge | Leap::SprintLedge => None,
        };
        match stored {
            Some(way) => {
                let (x, z) = way.unit();
                Some([x, z])
            }
            None => {
                let (dx, dz) = (landing.x - take_off.x, landing.z - take_off.z);
                let len = dx.hypot(dz);
                (len > 1e-6).then(|| [dx / len, dz / len])
            }
        }
    }

    /// [A386] A gap link's press, from the grid's link (`gap::OffLink`): None for a walk-off (no key).
    pub(crate) fn of_link(link: &mapdata::grid::gap::OffLink) -> Option<Self> {
        Self::of_press(link.press, link.share, link.walk, link.aim, link.way)
    }

    /// [A386] A flown press with its share (and a sprint press's walking one): None for a walk-off (no key).
    /// `aim`: the link's press aimed off its line, a sprint link's walking press too (the builder flies every press of an aimed
    /// sweep with the aim, `rim.rs` `best_press_with`: the walking press's lead and share are the aimed flights').
    fn of_press(
        press: mapdata::grid::gap::Takeoff,
        share: mapdata::Share,
        walk: Option<(mapdata::PressLead, mapdata::Share)>,
        aim: PressAim,
        way: Option<mapdata::grid::GridWay>,
    ) -> Option<Self> {
        use mapdata::grid::gap::Takeoff;
        match press {
            Takeoff::Press(lead) => Some(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share, aim, way })),
            Takeoff::Slow { lead, steps } => Some(Leap::Gap(GapPress { lead, walk: WalkPress::Slow(steps), share, aim, way })),
            Takeoff::Sprint(lead) => Some(Leap::SprintGap(SprintPress {
                lead,
                share,
                walk: walk.map(|(lead, share)| GapPress { lead, walk: WalkPress::Cap, share, aim, way }),
                aim,
                after: AfterLanding::LetGo,
                way,
            })),
            // [item 10] The held sprint: the same jump, the forward key held on after the landing.
            Takeoff::SprintHeld(lead) => Some(Leap::SprintGap(SprintPress {
                lead,
                share,
                walk: walk.map(|(lead, share)| GapPress { lead, walk: WalkPress::Cap, share, aim, way }),
                aim,
                after: AfterLanding::Held { steps: mapdata::controller::jump::HELD_STEPS },
                way,
            })),
            // [S1] A sprint climb presses nothing: its top is a riser of the route (`Route::risers`), sprinted into.
            // [A1b] A walk-off at release presses nothing either: the route keeps it ([`Route::walk_off_at`]).
            Takeoff::Climb | Takeoff::WalkOff | Takeoff::WalkOffCrouched | Takeoff::Release { .. } => None,
        }
    }
}

/// [A1b, F2/F3] A drop link walked off with its let-go (`walk_off.rs`): walked from its take-off along its way, crouched when
/// `crouched`, and the walk key let go where its script says ([`LetGo`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WalkOffRelease {
    pub(crate) take_off: Vec3,
    pub(crate) landing: Vec3,
    pub(crate) let_go: LetGo,
    pub(crate) crouched: bool,
    /// [retarget] The line it is walked and let go along ([`DropLine`]).
    pub(crate) line: DropLine,
}

/// [retarget] The line a drop is walked off along, as the builder flew it: the line from the take-off to the landing, or the
/// grid way it was walked along where the builder moved the link to the floor its walk or release rested on
/// (`mapdata::grid::gap::OffLink::way`, #2229: Vector Laboratory day_2, 353 of 1,478 releases 1 deg or more off the line to
/// the landing). A release's `at` ([`LetGo::At`]) is measured along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DropLine {
    /// From the take-off to the landing (a `Drop` link, a link no grid way flew, a file before #2229).
    ToLanding,
    /// The grid way it was walked along, flat and unit.
    Flown([f32; 2]),
}

impl DropLine {
    /// The line of an off-link drop from `take_off` to `landing`: its stored grid way, if any.
    pub(super) fn of_link(link: &mapdata::grid::gap::OffLink) -> Self {
        link.way.map_or(Self::ToLanding, |way| {
            let (x, z) = way.unit();
            Self::Flown([x, z])
        })
    }

    /// The line's way, flat and unit (the take-off to the landing for [`Self::ToLanding`]; None where they are one point across).
    pub(crate) fn way(self, take_off: Vec3, landing: Vec3) -> Option<[f32; 2]> {
        match self {
            Self::Flown(way) => Some(way),
            Self::ToLanding => {
                let (dx, dz) = (landing.x - take_off.x, landing.z - take_off.z);
                let len = dx.hypot(dz);
                (len > 1e-3).then(|| [dx / len, dz / len])
            }
        }
    }
}

/// [F2/F3] Where a drop's walk key goes, as the grid flew it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LetGo {
    /// [A1b] `mapdata::grid::gap::Takeoff::Release`: once the body's centre is this far along the way past the take-off, m.
    At(f32),
    /// [F2] A drop walked off (a `Drop` link, or a gap drop `Takeoff::WalkOff` / `WalkOffCrouched`): forward held over the edge and through the fall,
    /// let go on the first step the body stands (on the ground) at or under the height it has left the take-off by
    /// (`mapdata::grid::drop_check::left_take_off`), as `drop_check::walk_off_rest` flies the drop's landing (F2, #2180).
    Standing,
}

#[cfg(test)]
mod tests {
    use mapdata::grid::gap::Takeoff;
    use mapdata::{LinkKind, OffLink, PressLead, Share};

    use super::is_strenuous;

    /// The artefact's carrier keeps off a long jump, a high one that is not short, and a wide crack that others walk over. A rail a step away, a
    /// gap on the level, a narrow crack, a drop, and an edge that others climb at a sprint are for him.
    #[test]
    fn his_way_keeps_off_what_the_artefact_makes_too_much() {
        let link = |kind, press| OffLink { from: 0, to: 1, kind, press, share: Share::UNFLOWN, walk: None, aim: mapdata::grid::Aim::STRAIGHT, way: None };
        let jump = link(LinkKind::GapJump, Takeoff::Slow { lead: PressLead::from_metres(0.2), steps: 0 });
        let crack = link(LinkKind::GapJump, Takeoff::WalkOff);
        let (drop, climb) = (link(LinkKind::GapDrop, Takeoff::WalkOff), link(LinkKind::GapJump, Takeoff::Climb));
        for (link, across, up, strenuous) in [
            (jump, 1.5, 0.0, true),
            (jump, 1.06, 1.06, true),
            (jump, 0.71, 1.0, false),
            (jump, 1.06, 0.0, false),
            (crack, 1.0, 0.2, true),
            (crack, 0.75, 0.0, false),
            (drop, 2.0, -3.0, false),
            (climb, 1.06, 1.0, false),
        ] {
            assert_eq!(is_strenuous(&link, across, up), strenuous, "{link:?}, {across} m across and {up} m up");
        }
    }
}
