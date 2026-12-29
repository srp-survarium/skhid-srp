//! Making a room: what is chosen for it, what it still lacks, and the
//! request it makes.
use super::super::ranking::Row;
use super::super::wire::digits;
use super::fields::read;
use super::pool::{Entry, NAMED, Pool, Tile, TileId, TileSet};
use super::terms::{LevelId, Mode, ModeSet, TeamSize, Version, Weather};
use super::wire::Create;
use std::fmt;
use ui_model::rooms::Pin;
use ui_model::{Fault, Reply};

/// What is typed of a PIN: up to four digits.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Digits {
    count: u8,
    value: u16,
}

impl Digits {
    pub fn parse(text: &str) -> Option<Self> {
        let short = text.len() <= 4 && text.bytes().all(|byte| byte.is_ascii_digit());
        short.then(|| Self {
            count: text.len() as u8,
            value: text
                .bytes()
                .fold(0, |sum, digit| sum * 10 + u16::from(digit - b'0')),
        })
    }

    pub fn is_empty(self) -> bool {
        self.count == 0
    }

    pub fn text(self) -> String {
        if self.is_empty() {
            return String::new();
        }
        format!("{:0width$}", self.value, width = usize::from(self.count))
    }

    pub fn pin(self) -> Option<Pin> {
        Pin::parse(&self.text())
    }
}

/// A PIN is not written out.
impl fmt::Debug for Digits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} digits", self.count)
    }
}

/// The settings of the last room the player made, as the server keeps them
/// and fits them to its maps now: `S1;F;<saved>;<size>;<min side>;<max
/// level>;<wait>;<modes off>;<pin>;<bots>;<version>`, then `E;<chunk>;<bits>`
/// for each 16 entries of the pool.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct LastRoom {
    /// None: the player has made none, and these are the defaults.
    made: Option<Made>,
    modes_out: ModeSet,
    pin: Digits,
    entries_in: Vec<u16>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Made {
    bots: Option<TeamSize>,
    version: Option<Version>,
}

const CHUNK: usize = 16;

impl LastRoom {
    pub(super) fn parse(head: &str, rows: &[Row]) -> Reply<Self> {
        let chunk = |(at, row): (usize, &Row)| {
            read(&row.line, "E;", |f| {
                f.known(at)?;
                f.number()
            })
        };
        let entries_in: Vec<u16> = rows.iter().enumerate().map(chunk).collect::<Reply<_>>()?;
        if !(1..=NAMED / CHUNK).contains(&entries_in.len()) {
            return Err(Fault::Argument);
        }
        read(head, "S1;F;", |f| {
            let saved = f.flag()?;
            // An open room's, which only Play makes: its size, its least
            // players, its cap and its wait.
            for _ in 0..4 {
                f.skip_number()?;
            }
            let modes_out = match f.text()? {
                "" => ModeSet::default(),
                modes => modes
                    .split(',')
                    .map(|mode| Mode::of(digits(mode)?).ok_or(Fault::Argument))
                    .collect::<Reply<_>>()?,
            };
            let pin = f.text()?;
            let bots = match f.team_size()? {
                size if size.get() == 0 => None,
                size => Some(size),
            };
            let version = match f.number()? {
                0 => None,
                version => Some(Version::of(version).ok_or(Fault::Argument)?),
            };
            Ok(Self {
                made: saved.then_some(Made { bots, version }),
                modes_out,
                pin: Digits::parse(pin)
                    .filter(|pin| pin.is_empty() || pin.pin().is_some())
                    .ok_or(Fault::Argument)?,
                entries_in,
            })
        })
    }

    fn has(&self, index: usize) -> bool {
        let bits = self.entries_in.get(index / CHUNK).copied().unwrap_or(0);
        bits & (1 << (index % CHUNK)) != 0
    }
}

/// What a room is made with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Settings {
    tiles_out: TileSet,
    modes_out: ModeSet,
    pub pin: Digits,
    /// The size its teams are filled to with bots. None: players alone.
    pub bots: Option<TeamSize>,
    /// What its free-for-alls are played as, None for any. It counts with
    /// bots and the free-for-all in, and is kept while they are not.
    pub version: Option<Version>,
}

/// The columns of the maps. The hour before the rain has the rain's place:
/// no map has both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Column {
    Day,
    Evening,
    Rain,
}

impl Column {
    pub const ALL: [Self; 3] = [Self::Day, Self::Evening, Self::Rain];

    /// None for the night, which has no column.
    pub fn of(weather: Weather) -> Option<Self> {
        match weather {
            Weather::Day => Some(Self::Day),
            Weather::Evening => Some(Self::Evening),
            Weather::Rain | Weather::BeforeRain => Some(Self::Rain),
            Weather::Night => None,
        }
    }
}

/// What a control of the window did. A greyed one says nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Change {
    Bots(Option<TeamSize>),
    /// The PIN's field holds this now.
    Pin(Digits),
    Mode(Mode),
    /// This one and none of the others.
    OnlyMode(Mode),
    AllModes,
    NoModes,
    Version(Option<Version>),
    Tile(TileId),
    /// A map's row: all its weathers.
    Map(LevelId),
    OnlyMap(LevelId),
    /// A weather's head: all its maps.
    Weather(Column),
    AllMaps,
    NoMaps,
}

/// Why no room can be made yet, the first reason alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Missing {
    Mode,
    Map,
    Pin,
    PinDigits,
}

impl Missing {
    pub fn key(self) -> &'static str {
        match self {
            Self::Mode => "st_srp_rooms_need_mode",
            Self::Map => "st_srp_rooms_need_map",
            Self::Pin => "st_srp_rooms_need_pin",
            Self::PinDigits => "st_srp_rooms_pin_4_digits",
        }
    }
}

/// How a tile is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Look {
    In,
    Out,
    /// None of the chosen modes is played on it. Its tick is kept.
    Useless,
}

/// A map's row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct MapRow {
    pub level: LevelId,
    pub tiles: Vec<(TileId, Weather, Look)>,
}

impl MapRow {
    pub fn is_useless(&self) -> bool {
        self.tiles.iter().all(|&(_, _, look)| look == Look::Useless)
    }

    pub fn is_ticked(&self) -> bool {
        self.tiles.iter().any(|&(_, _, look)| look == Look::In)
    }
}

/// The settings against the maps there are.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Form<'a> {
    pub pool: &'a Pool,
    pub settings: Settings,
}

impl<'a> Form<'a> {
    /// No room made yet: bots at the server's first size, every mode, the
    /// maps without the experimental ones, no PIN.
    pub fn defaults(pool: &'a Pool) -> Self {
        let mut tiles_out = TileSet::NONE;
        for (_, entry, tile) in pool.offered() {
            if entry.extra {
                tiles_out.set(tile, true);
            }
        }
        Self {
            pool,
            settings: Settings {
                tiles_out,
                modes_out: ModeSet::default(),
                pin: Digits::default(),
                bots: pool.bots.as_ref().map(|bots| bots.first),
                version: None,
            },
        }
    }

    /// The last room, a tile in if an entry of it is. A size not offered
    /// now gives way to the first one.
    pub fn of_last_room(pool: &'a Pool, last: &LastRoom) -> Self {
        let mut tiles_out = TileSet::NONE;
        for (tile, _) in pool.tiles() {
            tiles_out.set(tile, true);
        }
        for (index, _, tile) in pool.offered() {
            if last.has(index) {
                tiles_out.set(tile, false);
            }
        }
        let first = pool.bots.as_ref().map(|bots| bots.first);
        let offered = |size: &TeamSize| {
            let sizes = pool.bots.as_ref().map(|bots| &bots.sizes);
            sizes.is_some_and(|sizes| sizes.contains(size))
        };
        let bots = match last.made {
            Some(Made { bots: None, .. }) => None,
            Some(Made { bots: size, .. }) => size.filter(offered).or(first),
            None => first,
        };
        Self {
            pool,
            settings: Settings {
                tiles_out,
                modes_out: last.modes_out,
                pin: last.pin,
                bots,
                version: last.made.and_then(|made| made.version),
            },
        }
    }

    /// With bots, only the modes they play.
    pub fn is_usable(&self, mode: Mode) -> bool {
        let played = |(_, entry, _): (_, &Entry, _)| entry.bots && entry.mode == mode;
        self.settings.bots.is_none() || self.pool.offered().any(played)
    }

    pub fn has_mode(&self, mode: Mode) -> bool {
        self.is_usable(mode) && !self.settings.modes_out.has(mode)
    }

    /// The version its free-for-alls are made in, None for any.
    fn version(&self) -> Option<Version> {
        let counts = self.settings.bots.is_some() && self.has_mode(Mode::FreeForAll);
        self.settings.version.filter(|_| counts)
    }

    /// The version's own row is there to choose from.
    pub fn has_versions(&self) -> bool {
        let offered = self.pool.modes().contains(&Mode::FreeForAll);
        offered && self.settings.bots.is_some() && self.has_mode(Mode::FreeForAll)
    }

    /// Whether an entry is drawn if its tile is in.
    fn is_drawn(&self, entry: &Entry) -> bool {
        !self.settings.modes_out.has(entry.mode) && (self.settings.bots.is_none() || entry.bots)
    }

    /// The entries of the room made.
    fn chosen(&self) -> impl Iterator<Item = (usize, &'a Entry, TileId)> {
        let form = *self;
        self.pool.offered().filter(move |&(_, entry, tile)| {
            !form.settings.tiles_out.has(tile) && form.is_drawn(entry)
        })
    }

    pub fn look(&self, tile: TileId) -> Look {
        let drawn = |(_, entry, of): (_, &Entry, _)| of == tile && self.is_drawn(entry);
        if !self.pool.offered().any(drawn) {
            Look::Useless
        } else if self.settings.tiles_out.has(tile) {
            Look::Out
        } else {
            Look::In
        }
    }

    /// The maps in the pool's order.
    pub fn maps(&self) -> Vec<MapRow> {
        let mut rows: Vec<MapRow> = Vec::new();
        for (id, Tile { level, weather }) in self.pool.tiles() {
            let tile = (id, weather, self.look(id));
            match rows.iter_mut().find(|row| row.level == level) {
                Some(row) => row.tiles.push(tile),
                None => rows.push(MapRow {
                    level,
                    tiles: vec![tile],
                }),
            }
        }
        rows
    }

    /// Whether every tile of the column that can be drawn from is in.
    pub fn has_all(&self, column: Column) -> bool {
        let mut looks = self
            .pool
            .tiles()
            .filter(|(_, tile)| Column::of(tile.weather) == Some(column))
            .map(|(id, _)| self.look(id))
            .filter(|&look| look != Look::Useless)
            .peekable();
        looks.peek().is_some() && looks.all(|look| look == Look::In)
    }

    pub fn missing(&self) -> Option<Missing> {
        if !self.pool.modes().iter().any(|&mode| self.has_mode(mode)) {
            return Some(Missing::Mode);
        }
        if self.chosen().next().is_none() {
            return Some(Missing::Map);
        }
        let Settings { pin, bots, .. } = self.settings;
        match pin.pin() {
            Some(_) => None,
            // Anyone may join a room with bots.
            None if pin.is_empty() && bots.is_some() => None,
            None if pin.is_empty() => Some(Missing::Pin),
            None => Some(Missing::PinDigits),
        }
    }

    fn set_tiles(&mut self, out: bool, of: impl Fn(TileId, Tile) -> bool) {
        for (id, tile) in self.pool.tiles() {
            if of(id, tile) {
                self.settings.tiles_out.set(id, out);
            }
        }
    }

    fn set_modes(&mut self, out: impl Fn(Mode) -> bool) {
        for &mode in self.pool.modes() {
            self.settings.modes_out.set(mode, out(mode));
        }
    }

    pub fn change(&mut self, change: Change) {
        let settings = &mut self.settings;
        match change {
            Change::Bots(size) => settings.bots = size,
            Change::Pin(digits) => settings.pin = digits,
            Change::Version(version) => settings.version = version,
            Change::Mode(mode) => settings.modes_out.set(mode, !settings.modes_out.has(mode)),
            Change::Tile(tile) => settings.tiles_out.set(tile, !settings.tiles_out.has(tile)),
            Change::OnlyMode(only) => self.set_modes(|mode| mode != only),
            Change::AllModes => self.set_modes(|_| false),
            Change::NoModes => self.set_modes(|_| true),
            Change::AllMaps => self.set_tiles(false, |_, _| true),
            Change::NoMaps => self.set_tiles(true, |_, _| true),
            Change::OnlyMap(only) => {
                self.set_tiles(true, |_, tile| tile.level != only);
                self.set_tiles(false, |_, tile| tile.level == only);
            }
            Change::Map(level) => {
                // A tile that cannot be drawn from keeps its tick.
                let form = *self;
                let of = |id, tile: Tile| tile.level == level && form.look(id) != Look::Useless;
                let any = self
                    .pool
                    .tiles()
                    .any(|(id, tile)| of(id, tile) && form.look(id) == Look::In);
                self.set_tiles(any, of);
            }
            Change::Weather(column) => {
                let out = self.has_all(column);
                self.set_tiles(out, |_, tile| Column::of(tile.weather) == Some(column));
            }
        }
    }

    /// The settings as the server keeps them of the room made, and the next
    /// one begins with: a tile or a mode is in if an entry of the room has
    /// it.
    pub fn made(&self) -> Settings {
        let mut kept = Settings {
            tiles_out: TileSet::NONE,
            version: self.version(),
            ..self.settings
        };
        for (tile, _) in self.pool.tiles() {
            kept.tiles_out.set(tile, true);
        }
        for &mode in self.pool.modes() {
            kept.modes_out.set(mode, true);
        }
        for (_, entry, tile) in self.chosen() {
            kept.tiles_out.set(tile, false);
            kept.modes_out.set(entry.mode, false);
        }
        kept
    }

    /// `S1C;<P or B><PIN>;<entries>`, and with bots `;<size>[;<version>]`.
    /// An entry is a bit, four to a hex digit, the first the lowest.
    pub fn create(&self) -> Create {
        let mut entries = Vec::new();
        for (index, _, _) in self.chosen() {
            entries.resize(entries.len().max(index / 4 + 1), 0u32);
            entries[index / 4] |= 1 << (index % 4);
        }
        let Settings { pin, bots, .. } = self.settings;
        let door = if bots.is_some() { 'B' } else { 'P' };
        let mut text = format!("S1C;{door}{};", pin.text());
        text.extend(
            entries
                .iter()
                .filter_map(|&digit| char::from_digit(digit, 16)),
        );
        if let Some(size) = bots {
            text.push_str(&format!(";{}", size.get()));
        }
        if let Some(version) = self.version() {
            text.push_str(&format!(";{}", version.mode().number()));
        }
        Create(text)
    }
}

#[cfg(test)]
mod tests {
    use super::super::message::{Answer, tests::*};
    use super::super::pool::tests::pool;
    use super::*;

    const FORM: u32 = 2_060_000_009;

    /// The maps of server_rows.tsv: one level by day for Protective Device,
    /// Team Deathmatch, Freeze Tag, which the bots do not play, and the
    /// free-for-all, and in the evening for Protective Device.
    fn servers_pool() -> Pool {
        let Answer::Pool(page) = server_rows("pool") else {
            panic!()
        };
        Pool::of(vec![page]).unwrap()
    }

    fn last(rows: &[&str]) -> LastRoom {
        match parse(FORM, rows) {
            Ok(Answer::LastRoom(last)) => last,
            other => panic!("{other:?}"),
        }
    }

    fn servers_last(case: &str) -> LastRoom {
        match server_rows(case) {
            Answer::LastRoom(last) => last,
            other => panic!("{other:?}"),
        }
    }

    fn digits(text: &str) -> Digits {
        Digits::parse(text).unwrap()
    }

    fn text(form: Form<'_>) -> String {
        form.create().0
    }

    #[test]
    fn a_pin_is_typed_digit_by_digit() {
        for typed in ["", "0", "00", "0042", "9999"] {
            assert_eq!(digits(typed).text(), typed);
            assert_eq!(digits(typed).pin().is_some(), typed.len() == 4);
        }
        for refused in ["12345", "12a", " 1", "١٢"] {
            assert_eq!(Digits::parse(refused), None);
        }
        assert_eq!(format!("{:?}", digits("0042")), "4 digits");
    }

    #[test]
    fn a_new_room_begins_as_the_last_one() {
        let pool = servers_pool();
        // Made with bots, without the evening and Team Deathmatch.
        let bots = Form::of_last_room(&pool, &servers_last("form.bots"));
        assert_eq!(bots.settings.pin.text(), "0042");
        assert_eq!(bots.settings.bots, Some(TeamSize::new(6)));
        assert_eq!(
            bots.settings.version.map(Version::mode),
            Some(Mode::Pistols)
        );
        let on: Vec<_> = pool
            .modes()
            .iter()
            .map(|&mode| bots.has_mode(mode))
            .collect();
        // Freeze Tag is not the bots'.
        assert_eq!(on, [true, false, false, true]);
        let looks: Vec<_> = bots.maps()[0].tiles.iter().map(|tile| tile.2).collect();
        assert_eq!(looks, [Look::In, Look::Out]);
        assert_eq!(bots.missing(), None);
        // Entries 0 and 4: `RoomsWire.createText`.
        assert_eq!(text(bots), "S1C;B0042;11;6;18");

        let players = Form::of_last_room(&pool, &servers_last("form.players"));
        assert_eq!(players.settings.bots, None);
        assert_eq!(players.missing(), Some(Missing::Pin));
        assert!(!players.has_versions());
    }

    #[test]
    fn a_first_room_begins_with_bots_and_no_experimental_map() {
        let pool = pool(&[
            "S1;M;3;0;6.8;8;6.8;10",
            "0;61;1;1;2;0;1;1",
            "1;62;1;2;2;1;1;1",
            "2;63;2;1;4;1;0;1",
        ]);
        let defaults = Form::defaults(&pool);
        assert_eq!(defaults.settings.bots, Some(TeamSize::new(8)));
        assert_eq!(defaults.missing(), None);
        assert_eq!(text(defaults), "S1C;B;1;8");
        // `S1;F;0`: the server's defaults have the same maps.
        let asked = Form::of_last_room(&pool, &last(&["S1;F;0;8;1;0;30;;;0;0", "E;0;1"]));
        assert_eq!(asked.settings, defaults.settings);
        // A size no longer offered.
        let row = ["S1;F;1;8;1;0;30;;;10;0", "E;0;1"];
        let old = Form::of_last_room(&pool, &last(&row));
        assert_eq!(old.settings.bots, Some(TeamSize::new(8)));
    }

    #[test]
    fn a_room_of_players_needs_a_mode_a_map_and_four_digits() {
        // `lobby_rooms` of tests/movies.rs: 13 maps without bots.
        let mut rows = vec!["S1;M;13;0;4.8;8;4.8;".to_owned()];
        rows.push("0;1;1;1;2;0;0;1".to_owned());
        rows.extend((5..=16).map(|id| format!("{};{id};{id};1;2;0;0;1", id - 4)));
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let pool = pool(&rows);
        let mut form = Form::defaults(&pool);
        assert_eq!(form.settings.bots, None);
        assert_eq!(form.missing(), Some(Missing::Pin));
        form.change(Change::Pin(digits("123")));
        assert_eq!(form.missing(), Some(Missing::PinDigits));
        form.change(Change::Pin(digits("1234")));
        assert_eq!(form.missing(), None);
        assert_eq!(text(form), "S1C;P1234;fff1");
        form.change(Change::NoMaps);
        assert_eq!(form.missing(), Some(Missing::Map));
        form.change(Change::AllMaps);
        assert_eq!(form.missing(), None);
        form.change(Change::NoModes);
        assert_eq!(form.missing(), Some(Missing::Mode));
        form.change(Change::Mode(Mode::ProtectiveDevice));
        assert_eq!(form.missing(), None);
        form.change(Change::OnlyMap(LevelId::new(8)));
        assert_eq!(text(form), "S1C;P1234;01");
    }

    #[test]
    fn a_tick_that_cannot_count_now_is_kept() {
        let pool = servers_pool();
        let mut form = Form::defaults(&pool);
        let evening = pool.tiles().nth(1).unwrap().0;
        form.change(Change::OnlyMode(Mode::TeamDeathmatch));
        assert_eq!(form.look(evening), Look::Useless);
        // The map's row takes only the tiles that can be drawn from.
        form.change(Change::Map(LevelId::new(1)));
        assert!(!form.maps()[0].is_ticked() && !form.maps()[0].is_useless());
        form.change(Change::AllModes);
        assert_eq!(form.look(evening), Look::In);
        assert_eq!(text(form), "S1C;B;2;8");
        // Not with bots, and there again without them.
        assert!(!form.is_usable(Mode::FreezeTag) && !form.has_mode(Mode::FreezeTag));
        form.change(Change::Bots(None));
        assert!(form.has_mode(Mode::FreezeTag));
    }

    #[test]
    fn a_weathers_head_takes_all_its_maps_or_none() {
        let pool = pool(&[
            "S1;M;4;0;8;8;8;10",
            "0;61;1;1;2;0;1;1",
            "1;62;2;1;4;0;1;1",
            "2;63;1;5;2;0;1;1",
            "3;64;2;2;4;0;1;1",
        ]);
        let mut form = Form::defaults(&pool);
        assert!(form.has_all(Column::Day) && form.has_all(Column::Rain));
        assert!(!form.has_all(Column::Evening));
        // The hour before the rain is with the rain.
        form.change(Change::Weather(Column::Rain));
        assert_eq!(text(form), "S1C;B;3;8");
        form.change(Change::Tile(pool.tiles().next().unwrap().0));
        assert!(!form.has_all(Column::Day));
        form.change(Change::Weather(Column::Day));
        assert!(form.has_all(Column::Day));
        // It counts by what can be drawn from, and takes the others along.
        form.change(Change::OnlyMode(Mode::ProtectiveDevice));
        form.change(Change::Weather(Column::Day));
        form.change(Change::AllModes);
        assert_eq!(form.missing(), Some(Missing::Map));
        assert_eq!(
            [Column::of(Weather::Night), Column::of(Weather::BeforeRain)],
            [None, Some(Column::Rain)]
        );
    }

    #[test]
    fn the_next_room_begins_with_what_this_one_has() {
        let pool = servers_pool();
        let mut form = Form::defaults(&pool);
        form.change(Change::Version(Version::of(20)));
        assert!(form.has_versions());
        // `create` of server_rows.tsv.
        form.change(Change::OnlyMode(Mode::FreeForAll));
        assert_eq!(text(form), "S1C;B;01;8;20");
        let kept = Form {
            settings: form.made(),
            pool: &pool,
        };
        // The evening has no free-for-all: it is out from now on.
        let looks: Vec<_> = kept.maps()[0].tiles.iter().map(|tile| tile.2).collect();
        assert_eq!(looks, [Look::In, Look::Useless]);
        assert_eq!(text(kept), text(form));
        assert_eq!(kept.settings.version, Version::of(20));
        // Without the free-for-all the version does not count.
        form.change(Change::OnlyMode(Mode::TeamDeathmatch));
        assert_eq!(form.settings.version, Version::of(20));
        assert_eq!(form.made().version, None);
        assert_eq!(text(form), "S1C;B;4;8");
    }

    #[test]
    fn a_last_room_of_another_shape_is_refused() {
        // `a_form_says_its_settings_and_its_tiles_by_chunk`.
        let head = "S1;F;1;9;2;7;45;3,4;0042;0;0";
        let whole = last(&[head, "E;0;5", "E;1;88"]);
        let within: Vec<_> = (0..40).filter(|&index| whole.has(index)).collect();
        assert_eq!(within, [0, 2, 19, 20, 22]);
        for rows in [
            &[head][..],
            &[head, "E;1;5"],
            &[head, "E;0;65536"],
            &["S1;F;1;9;2;7;45;3,4;42;0;0", "E;0;5"],
            &["S1;F;1;9;2;7;45;3,7;0042;0;0", "E;0;5"],
            &["S1;F;1;9;2;7;45;3,4;0042;8;4", "E;0;5"],
            &["S1;F;1;9;2;7;45;3,4;0042", "E;0;5"],
        ] {
            assert!(parse(FORM, rows).is_err(), "{rows:?}");
        }
    }
}
