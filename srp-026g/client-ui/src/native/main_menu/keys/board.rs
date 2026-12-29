//! Where everything of the Bindings window is: the drawn keyboard and
//! mouse, and the lists under them in as many columns as the width takes.
//! Sizes are the menu's units, a pixel at 1080 lines and below.
#![forbid(unsafe_code)]

/// A drawn key by the binder's name, in key units from the corner of the
/// keyboard, or of the mouse.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub key: &'static str,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

const DESK_WIDTH: f64 = 18.25;
const DESK_HEIGHT: f64 = 6.25;
/// Between the keyboard and the mouse, whose side buttons stand in it.
const MOUSE_GAP: f64 = 1.25;
const MOUSE_WIDTH: f64 = 3.4;

const LEAST_UNIT: f64 = 32.;
const MOST_UNIT: f64 = 64.;
const MOST_WIDTH: f64 = 1400.;

/// The frame's border and title, which do not stretch.
const FRAME_SIDE: f64 = 6.;
const FRAME_TOP: f64 = 39.;
const FRAME_BOTTOM: f64 = 22.;
const SIDE: f64 = 22.;
const SPACE: f64 = 9.;
const MARGIN: f64 = 12.;
const CHIPS: f64 = 22.;

pub const LINE: f64 = 19.;
pub const HEADING: f64 = 24.;
const COLUMN_GAP: f64 = 20.;
/// A column at the least, with a key box of the least width in it.
const LEAST_COLUMN: f64 = 172.;
const LEAST_BOX: f64 = 52.;

/// A row of keys: their names and widths, `None` for a gap.
type Keys = &'static [(Option<&'static str>, f64)];

const fn key(name: &'static str) -> (Option<&'static str>, f64) {
    (Some(name), 1.)
}

const fn wide(name: &'static str, width: f64) -> (Option<&'static str>, f64) {
    (Some(name), width)
}

const fn gap(width: f64) -> (Option<&'static str>, f64) {
    (None, width)
}

/// Without the numpad. The rows by their distance from the top.
const DESK: [(f64, Keys); 6] = [
    (
        0.,
        &[
            key("kESCAPE"),
            gap(1.),
            key("kF1"),
            key("kF2"),
            key("kF3"),
            key("kF4"),
            gap(0.5),
            key("kF5"),
            key("kF6"),
            key("kF7"),
            key("kF8"),
            gap(0.5),
            key("kF9"),
            key("kF10"),
            key("kF11"),
            key("kF12"),
            gap(0.25),
            key("kSYSRQ"),
            key("kSCROLL"),
            key("kPAUSE"),
        ],
    ),
    (
        1.25,
        &[
            key("kGRAVE"),
            key("k1"),
            key("k2"),
            key("k3"),
            key("k4"),
            key("k5"),
            key("k6"),
            key("k7"),
            key("k8"),
            key("k9"),
            key("k0"),
            key("kMINUS"),
            key("kEQUALS"),
            wide("kBACK", 2.),
            gap(0.25),
            key("kINSERT"),
            key("kHOME"),
            key("kPRIOR"),
        ],
    ),
    (
        2.25,
        &[
            wide("kTAB", 1.5),
            key("kQ"),
            key("kW"),
            key("kE"),
            key("kR"),
            key("kT"),
            key("kY"),
            key("kU"),
            key("kI"),
            key("kO"),
            key("kP"),
            key("kLBRACKET"),
            key("kRBRACKET"),
            wide("kBACKSLASH", 1.5),
            gap(0.25),
            key("kDELETE"),
            key("kEND"),
            key("kNEXT"),
        ],
    ),
    (
        3.25,
        &[
            wide("kCAPITAL", 1.75),
            key("kA"),
            key("kS"),
            key("kD"),
            key("kF"),
            key("kG"),
            key("kH"),
            key("kJ"),
            key("kK"),
            key("kL"),
            key("kSEMICOLON"),
            key("kAPOSTROPHE"),
            wide("kRETURN", 2.25),
        ],
    ),
    (
        4.25,
        &[
            wide("kLSHIFT", 2.25),
            key("kZ"),
            key("kX"),
            key("kC"),
            key("kV"),
            key("kB"),
            key("kN"),
            key("kM"),
            key("kCOMMA"),
            key("kPERIOD"),
            key("kSLASH"),
            wide("kRSHIFT", 2.75),
            gap(1.25),
            key("kUP"),
        ],
    ),
    (
        5.25,
        &[
            wide("kLCONTROL", 1.25),
            wide("kLWIN", 1.25),
            wide("kLMENU", 1.25),
            wide("kSPACE", 6.25),
            wide("kRMENU", 1.25),
            wide("kRWIN", 1.25),
            wide("kAPPS", 1.25),
            wide("kRCONTROL", 1.25),
            gap(0.25),
            key("kLEFT"),
            key("kDOWN"),
            key("kRIGHT"),
        ],
    ),
];

pub fn desk() -> Vec<Spot> {
    let mut spots = vec![];
    for (y, keys) in DESK {
        let mut x = 0.;
        for &(name, width) in keys {
            if let Some(key) = name {
                spots.push(Spot {
                    key,
                    x,
                    y,
                    width,
                    height: 1.,
                });
            }
            x += width;
        }
    }
    spots
}

pub fn mouse() -> [Spot; 7] {
    [
        ("mouse1", 0., 0., 1., 3.),
        ("mouse2", 2.4, 0., 1., 3.),
        ("mouse_wheel_up", 1., 0., 1.4, 1.),
        ("mouse3", 1., 1., 1.4, 1.),
        ("mouse_wheel_down", 1., 2., 1.4, 1.),
        ("mouse5", -1.1, 3.25, 1.1, 0.9),
        ("mouse4", -1.1, 4.15, 1.1, 0.9),
    ]
    .map(|(key, x, y, width, height)| Spot {
        key,
        x,
        y,
        width,
        height,
    })
}

/// A part of a column: a section's heading, or some of its lines.
#[derive(Clone, PartialEq, Debug)]
pub enum Piece {
    Heading {
        section: usize,
        top: f64,
    },
    Lines {
        section: usize,
        lines: std::ops::Range<usize>,
        top: f64,
    },
}

impl Piece {
    fn bottom(&self) -> f64 {
        match self {
            Self::Heading { top, .. } => top + HEADING,
            Self::Lines { lines, top, .. } => top + lines.len() as f64 * LINE,
        }
    }
}

type Column = Vec<Piece>;

/// The sections in columns no higher than `tall`, which is a line at least,
/// by their numbers of lines. One that a column can hold is never split: it starts the next
/// when the rest of this one is too short. A longer one goes on there.
fn flow(sections: &[usize], tall: f64) -> Vec<Column> {
    let mut columns = vec![Column::new()];
    let mut y = 0.;
    for (section, &count) in sections.iter().enumerate() {
        let whole = HEADING + count as f64 * LINE;
        let start = if whole > tall {
            HEADING + count.min(2) as f64 * LINE
        } else {
            whole
        };
        if y > 0. && y + start > tall {
            columns.push(Column::new());
            y = 0.;
        }
        let last = columns.len() - 1;
        columns[last].push(Piece::Heading { section, top: y });
        y += HEADING;
        let mut first = 0;
        while first < count {
            if y > 0. && y + LINE > tall {
                columns.push(Column::new());
                y = 0.;
            }
            let fit = ((tall - y) / LINE).floor() as usize;
            let lines = first..count.min(first + fit);
            let last = columns.len() - 1;
            columns[last].push(Piece::Lines {
                section,
                lines: lines.clone(),
                top: y,
            });
            y += lines.len() as f64 * LINE;
            first = lines.end;
        }
        y += LINE / 2.;
    }
    columns
}

/// As low as so many columns can be.
fn columns(sections: &[usize], most: usize) -> Vec<Column> {
    let lines = |&count: &usize| HEADING + count as f64 * LINE + LINE / 2.;
    let total: f64 = sections.iter().map(lines).sum();
    let mut rows = (total / most as f64 / LINE).ceil();
    loop {
        let columns = flow(sections, rows * LINE);
        if columns.len() <= most {
            return columns;
        }
        rows += 1.;
    }
}

/// The screen, and what only the drawn texts and controls can say.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Room {
    pub width: f64,
    pub height: f64,
    /// The widest text of a key box.
    pub key_text: f64,
    /// The height of the hold time's slider, once the game has told of it.
    pub hold_time: Option<f64>,
}

/// The window laid out, from its own corner.
#[derive(Clone, PartialEq, Debug)]
pub struct Board {
    /// The window's corner on the screen and its size there: `scale` is
    /// under 1 only on a screen too small for the least key.
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub width: f64,
    pub height: f64,
    /// The side of a key.
    pub unit: f64,
    pub desk: (f64, f64),
    pub mouse: (f64, f64),
    /// The left edge and the width of the chips, the slider and the lists.
    pub left: f64,
    pub inside: f64,
    pub chips: f64,
    pub hold_time: f64,
    pub lists: f64,
    pub key_box: f64,
    pub column_width: f64,
    pub columns: Vec<Column>,
}

/// Halves go up, as the movie rounded.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

impl Board {
    /// `sections` are the numbers of lines of the sections in order.
    pub fn new(room: Room, sections: &[usize]) -> Self {
        let edge = FRAME_SIDE + SIDE;
        let inside = (room.width - 2. * MARGIN - 2. * edge).min(MOST_WIDTH);
        let hold = room
            .hold_time
            .map_or(0., |height| height.ceil() + 2. * SPACE);
        let key_box = LEAST_BOX.max(room.key_text.ceil() + 12.);
        let least = LEAST_COLUMN + key_box - LEAST_BOX;
        let most = ((inside + COLUMN_GAP) / (least + COLUMN_GAP)).floor();
        let columns = columns(sections, (most as usize).max(1));
        let bottoms = columns.iter().filter_map(|column| column.last());
        let tallest = bottoms.map(Piece::bottom).fold(0., f64::max);

        // The keyboard is as large as the lists leave room for.
        let above = FRAME_TOP + SPACE;
        let between = SPACE + CHIPS + 2. * SPACE + hold;
        let below = SPACE + FRAME_BOTTOM;
        let free = room.height - 2. * MARGIN - above - between - below - tallest;
        let across = DESK_WIDTH + MOUSE_GAP + MOUSE_WIDTH;
        let unit = (inside / across).min(free / DESK_HEIGHT).min(MOST_UNIT);
        let unit = unit.floor().max(LEAST_UNIT);

        let chips = above + unit * DESK_HEIGHT + SPACE;
        let hold_time = chips + CHIPS + 2. * SPACE;
        let lists = hold_time + hold;
        let width = inside + 2. * edge;
        let height = lists + tallest + below;
        let fits = |size: f64, room: f64| (room - 2. * MARGIN) / size;
        let scale = fits(width, room.width)
            .min(fits(height, room.height))
            .min(1.);
        let desk = edge + round((inside - unit * across) / 2.);
        let gaps = (columns.len() - 1) as f64 * COLUMN_GAP;
        Self {
            x: round((room.width - width * scale) / 2.),
            y: round((room.height - height * scale) / 2.),
            scale,
            width,
            height,
            unit,
            desk: (desk, above),
            mouse: (desk + unit * (DESK_WIDTH + MOUSE_GAP), above),
            left: edge,
            inside,
            chips,
            hold_time,
            lists,
            key_box,
            column_width: ((inside - gaps) / columns.len() as f64).floor(),
            columns,
        }
    }

    pub fn column(&self, index: usize) -> f64 {
        self.left + index as f64 * (self.column_width + COLUMN_GAP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The match's 63 actions and 28 holds in the five kinds.
    const SECTIONS: [usize; 5] = [9, 27, 46, 6, 3];

    fn board(width: f64, height: f64, key_text: f64, hold_time: Option<f64>) -> Board {
        let room = Room {
            width,
            height,
            key_text,
            hold_time,
        };
        Board::new(room, &SECTIONS)
    }

    /// The numbers are of `build`, `listColumns` and `flow` of
    /// SrpKeysWindow.as, computed from that source apart from this one.
    #[test]
    fn the_window_is_laid_out_as_the_old_one() {
        let hd = board(1920., 1080., 52., Some(41.5));
        assert_eq!((hd.columns.len(), hd.unit, hd.scale), (6, 61., 1.));
        assert_eq!((hd.width, hd.height), (1456., 892.25));
        assert_eq!((hd.x, hd.y), (232., 94.));
        assert_eq!((hd.desk, hd.column_width), ((30., 48.), 216.));
        assert_eq!((hd.chips, hd.hold_time, hd.lists), (438.25, 478.25, 538.25));
        let bare = board(1920., 1080., 52., None);
        assert_eq!((bare.unit, bare.height, bare.lists), (61., 832.25, 478.25));

        // Five columns at 1280, with the widest key texts of any language.
        for key_text in [52., 91.] {
            let small = board(1280., 720., key_text, Some(41.5));
            assert_eq!((small.columns.len(), small.unit), (5, 32.));
            assert_eq!((small.width, small.height), (1256., 787.));
            assert!((small.scale - 0.884_371).abs() < 1e-6);
            assert_eq!((small.x, small.y), (85., 12.));
            assert_eq!((small.desk.0, small.column_width), (262., 224.));
            assert_eq!(small.column(1), 272.);
        }
        assert_eq!(board(1280., 720., 91., None).key_box, 103.);
        let tight = board(1024., 768., 52., None);
        assert_eq!((tight.columns.len(), tight.height), (4, 822.));
        assert_eq!((tight.x, tight.column_width), (59., 221.));
    }

    #[test]
    fn a_section_goes_on_in_the_next_column_only_when_none_can_hold_it() {
        let lines = |section, lines, top| Piece::Lines {
            section,
            lines,
            top,
        };
        let heading = |section, top| Piece::Heading { section, top };
        let small = board(1280., 720., 52., Some(41.5));
        assert_eq!(
            small.columns,
            [
                vec![
                    heading(0, 0.),
                    lines(0, 0..9, 24.),
                    heading(1, 204.5),
                    lines(1, 0..8, 228.5)
                ],
                vec![lines(1, 8..27, 0.)],
                vec![heading(2, 0.), lines(2, 0..19, 24.)],
                vec![lines(2, 19..40, 0.)],
                vec![
                    lines(2, 40..46, 0.),
                    heading(3, 123.5),
                    lines(3, 0..6, 147.5),
                    heading(4, 271.),
                    lines(4, 0..3, 295.)
                ],
            ]
        );
        let hd = board(1920., 1080., 52., None);
        assert_eq!(hd.columns[0][3], lines(1, 0..4, 228.5));
        assert_eq!(hd.columns[5][0], lines(2, 43..46, 0.));
        // Before the game has listed anything.
        assert_eq!(columns(&[], 6), [vec![]]);
        assert_eq!(
            columns(&[1], 1),
            [vec![heading(0, 0.), lines(0, 0..1, 24.)]]
        );
    }

    #[test]
    fn the_drawn_keys_stand_side_by_side() {
        let desk = desk();
        assert_eq!(desk.len(), 87);
        for (i, spot) in desk.iter().enumerate() {
            assert!(spot.x + spot.width <= DESK_WIDTH, "{}", spot.key);
            assert!(spot.y + spot.height <= DESK_HEIGHT, "{}", spot.key);
            for other in &desk[..i] {
                assert_ne!(spot.key, other.key);
                let apart = spot.y >= other.y + 1. || spot.x >= other.x + other.width;
                assert!(apart, "{} and {}", spot.key, other.key);
            }
        }
        let up = desk.iter().find(|spot| spot.key == "kUP").unwrap();
        let down = desk.iter().find(|spot| spot.key == "kDOWN").unwrap();
        assert_eq!((up.x, up.y + 1.), (down.x, down.y));
    }
}
