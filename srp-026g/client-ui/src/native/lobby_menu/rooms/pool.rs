//! The maps: those a private room may hold, and those only shown on an open
//! room's card.
use super::super::ranking::Row;
use super::super::wire::digits;
use super::fields::read;
use super::terms::{LevelId, MapId, Mode, TeamSize, Weather};
use ui_model::{Fault, Reply};

/// The entries a create can name, one bit each.
pub(super) const NAMED: usize = 512;

/// The addresses a pool's pages have.
pub(super) const PAGES: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Entry {
    pub map: MapId,
    pub level: LevelId,
    pub weather: Weather,
    pub mode: Mode,
    /// An experimental map: in no room unless its maker adds it.
    pub extra: bool,
    /// The server's bots play it.
    pub bots: bool,
}

/// The sizes of rooms with bots.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct BotRooms {
    pub sizes: Vec<TeamSize>,
    /// The one a new room starts with.
    pub first: TeamSize,
    /// The players in all of a free-for-all with bots.
    pub alone: Option<u8>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Counted {
    index: usize,
    offered: bool,
    entry: Entry,
}

/// `S1;M;<total>;<page>;<sizes>;<size>;<sizes taking newcomers>;<alone>`,
/// then a row an entry. The offered come first, over all pages.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Page {
    pub(super) number: usize,
    total: usize,
    bots: BotRooms,
    entries: Vec<Counted>,
}

fn sizes(text: &str) -> Reply<Vec<TeamSize>> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    text.split('.')
        .map(|size| digits(size).map(TeamSize::new))
        .collect()
}

impl Page {
    pub(super) fn parse(page: u32, head: &str, rows: &[Row]) -> Reply<Self> {
        let entries = rows
            .iter()
            .map(|row| {
                read(&row.line, "", |f| {
                    let index = f.number()?;
                    let entry = Entry {
                        map: f.a_map()?,
                        level: f.number().map(LevelId::new)?,
                        weather: f.weather()?,
                        mode: f.mode()?,
                        extra: f.flag()?,
                        bots: f.flag()?,
                    };
                    Ok(Counted {
                        index,
                        offered: f.flag()?,
                        entry,
                    })
                })
            })
            .collect::<Reply<_>>()?;
        read(head, "S1;M;", |f| {
            let total = f.number()?;
            f.known(page as usize)?;
            let offered = sizes(f.text()?)?;
            let first = f.team_size()?;
            // The match settings' own rows say who takes newcomers.
            sizes(f.text()?)?;
            let alone = match f.text()? {
                "" => None,
                players => Some(digits(players)?),
            };
            Ok(Self {
                number: page as usize,
                total,
                bots: BotRooms {
                    sizes: offered,
                    first,
                    alone,
                },
                entries,
            })
        })
    }

    /// Only the first page says it: every page but the last is as long.
    pub(super) fn pages(&self) -> usize {
        match self.entries.len() {
            0 => 1,
            rows => self.total.div_ceil(rows),
        }
    }
}

/// A map in one weather: what the create window ticks, for all its modes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Tile {
    pub level: LevelId,
    pub weather: Weather,
}

/// A tile of the one pool there is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct TileId(u16);

/// Some of the pool's tiles.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct TileSet([u64; NAMED / 64]);

impl TileSet {
    pub(super) const NONE: Self = Self([0; NAMED / 64]);

    pub fn has(&self, tile: TileId) -> bool {
        let at = usize::from(tile.0);
        self.0[at / 64] & (1 << (at % 64)) != 0
    }

    pub(super) fn set(&mut self, tile: TileId, within: bool) {
        let at = usize::from(tile.0);
        let bit = 1 << (at % 64);
        if within {
            self.0[at / 64] |= bit;
        } else {
            self.0[at / 64] &= !bit;
        }
    }
}

/// Every page, put together once.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Pool {
    offered: Vec<(Entry, TileId)>,
    only_shown: Vec<Entry>,
    /// In the pool's order. There are no more than offered entries.
    tiles: Vec<Tile>,
    modes: Vec<Mode>,
    /// None while the server plays no matches with bots.
    pub bots: Option<BotRooms>,
}

impl Pool {
    /// The pages in their order, a pool only if they are of one.
    pub(super) fn of(pages: Vec<Page>) -> Reply<Self> {
        let first = pages.first().ok_or(Fault::Argument)?;
        let (total, bots) = (first.total, first.bots.clone());
        let counted: Vec<Counted> = pages.into_iter().flat_map(|page| page.entries).collect();
        let whole = counted.len() == total
            && counted.iter().enumerate().all(|(at, row)| row.index == at)
            && counted.is_sorted_by_key(|row| !row.offered);
        if !whole {
            return Err(Fault::Argument);
        }
        let mut pool = Self {
            offered: Vec::new(),
            only_shown: Vec::new(),
            tiles: Vec::new(),
            modes: Vec::new(),
            bots: None,
        };
        for row in counted {
            // One past what a create can name is offered to nobody.
            if row.offered && row.index < NAMED {
                pool.offer(row.entry);
            } else {
                pool.only_shown.push(row.entry);
            }
        }
        let has = |mode: &Mode| pool.offered.iter().any(|(entry, _)| entry.mode == *mode);
        pool.modes = Mode::ALL.into_iter().filter(has).collect();
        let played = pool.offered.iter().any(|(entry, _)| entry.bots);
        pool.bots = played.then_some(bots).filter(|bots| !bots.sizes.is_empty());
        Ok(pool)
    }

    fn offer(&mut self, entry: Entry) {
        let tile = Tile {
            level: entry.level,
            weather: entry.weather,
        };
        let at = self.tiles.iter().position(|&known| known == tile);
        let at = at.unwrap_or_else(|| {
            self.tiles.push(tile);
            self.tiles.len() - 1
        });
        self.offered.push((entry, TileId(at as u16)));
    }

    /// What a private room may hold, by the bit a create names each with.
    pub(super) fn offered(&self) -> impl Iterator<Item = (usize, &Entry, TileId)> {
        let entries = self.offered.iter().enumerate();
        entries.map(|(index, (entry, tile))| (index, entry, *tile))
    }

    /// The modes of its entries, in the create window's order.
    pub fn modes(&self) -> &[Mode] {
        &self.modes
    }

    pub fn tiles(&self) -> impl Iterator<Item = (TileId, Tile)> {
        (0..).map(TileId).zip(self.tiles.iter().copied())
    }

    /// The map a card, a room or a match is on, also one only shown.
    pub fn entry(&self, map: MapId) -> Option<&Entry> {
        let offered = self.offered.iter().map(|(entry, _)| entry);
        offered
            .chain(&self.only_shown)
            .find(|entry| entry.map == map)
    }
}

/// The pool on its way: nobody sees half of it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(super) enum Loading {
    /// Its first page says how many there are.
    #[default]
    Asked,
    Pages(Vec<Option<Page>>),
}

pub(super) enum Loaded {
    /// The first page came: these are asked for, all at once.
    Ask(std::ops::Range<u8>),
    Part,
    Whole(Pool),
}

impl Loading {
    pub fn take(&mut self, page: Page) -> Loaded {
        let at = page.number;
        let mut answer = Loaded::Part;
        if at == 0 {
            let pages = page.pages().min(PAGES);
            *self = Self::Pages(vec![None; pages]);
            answer = Loaded::Ask(1..pages as u8);
        }
        let Self::Pages(pages) = self else {
            return Loaded::Part;
        };
        if let Some(place) = pages.get_mut(at) {
            *place = Some(page);
        }
        if pages.iter().any(Option::is_none) {
            return answer;
        }
        // Pages of two pools, as the server was started anew between them:
        // the clock asks for the first one again.
        match Pool::of(std::mem::take(self).into_pages()) {
            Ok(pool) => Loaded::Whole(pool),
            Err(_) => Loaded::Part,
        }
    }

    fn into_pages(self) -> Vec<Page> {
        match self {
            Self::Asked => Vec::new(),
            Self::Pages(pages) => pages.into_iter().flatten().collect(),
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::message::{Answer, tests::*};
    use super::*;

    pub const PLACE: u32 = 2_060_000_010;

    pub fn page(number: u32, rows: &[&str]) -> Page {
        match parse(PLACE + number, rows) {
            Ok(Answer::Pool(page)) => page,
            other => panic!("{other:?}"),
        }
    }

    pub fn pool(rows: &[&str]) -> Pool {
        Pool::of(vec![page(0, rows)]).unwrap()
    }

    #[test]
    fn a_pool_of_one_page_is_the_servers() {
        let Answer::Pool(page) = server_rows("pool") else {
            panic!()
        };
        assert_eq!(page.pages(), 1);
        let pool = Pool::of(vec![page]).unwrap();
        assert_eq!(pool.offered().count(), 5);
        assert_eq!(
            pool.modes(),
            [
                Mode::ProtectiveDevice,
                Mode::TeamDeathmatch,
                Mode::FreezeTag,
                Mode::FreeForAll
            ]
        );
        let tiles: Vec<_> = pool.tiles().map(|(_, tile)| tile.weather).collect();
        assert_eq!(tiles, [Weather::Day, Weather::Evening]);
        let bots = pool.bots.as_ref().unwrap();
        assert_eq!(bots.sizes, [6, 8].map(TeamSize::new));
        assert_eq!((bots.first, bots.alone), (TeamSize::new(8), Some(10)));
        // A map only shown is on cards, and in no window's list.
        let shown = pool.only_shown[0];
        assert_eq!(shown.mode, Mode::CatchTheArtefact);
        assert_eq!(pool.entry(shown.map), Some(&shown));
    }

    #[test]
    fn no_match_with_bots_is_offered_without_a_map_they_play() {
        let head = "S1;M;2;0;6.8;8;6.8;10";
        let none = ["0;61;1;1;2;0;0;1", "1;600;1;1;19;0;1;0"];
        assert_eq!(pool(&[&[head], &none[..]].concat()).bots, None);
        assert!(pool(&[head, "0;61;1;1;2;0;1;1", none[1]]).bots.is_some());
    }

    /// 255 entries, the last one only shown: the server's two pages
    /// (`the_pool_lists_the_offered_entries_then_the_shown_ones`).
    fn two_pages() -> [Page; 2] {
        let head = |page| format!("S1;M;255;{page};6.8;8;6.8;10");
        let mut first = vec![head(0)];
        first.extend((0..254).map(|i| format!("{i};{};1;1;8;0;{};1", 100 + i, u8::from(i == 0))));
        let first: Vec<&str> = first.iter().map(String::as_str).collect();
        [page(0, &first), page(1, &[&head(1), "254;43;16;1;8;0;0;0"])]
    }

    #[test]
    fn pages_come_in_any_order_and_count_only_together() {
        let [first, second] = two_pages();
        assert_eq!(first.pages(), 2);
        let mut loading = Loading::default();
        // A page before the first one is of a pool given up.
        assert!(matches!(loading.take(second.clone()), Loaded::Part));
        assert!(matches!(loading.take(first.clone()), Loaded::Ask(rest) if rest == (1..2)));
        assert!(matches!(loading.take(first.clone()), Loaded::Ask(_)));
        let Loaded::Whole(pool) = loading.take(second.clone()) else {
            panic!()
        };
        assert_eq!((pool.offered().count(), pool.only_shown.len()), (254, 1));
        assert_eq!(pool.tiles().count(), 1);

        // The server's maps changed between the two.
        loading.take(first.clone());
        let mut other = second.clone();
        other.entries[0].index = 200;
        assert!(matches!(loading.take(other), Loaded::Part));
        assert_eq!(loading, Loading::Asked);
        assert!(Pool::of(vec![second, first]).is_err());
    }

    #[test]
    fn an_empty_pool_is_a_pool() {
        let mut loading = Loading::default();
        let empty = page(0, &["S1;M;0;0;6.8;8;6.8;10"]);
        let Loaded::Whole(pool) = loading.take(empty) else {
            panic!()
        };
        assert!(pool.modes().is_empty() && pool.bots.is_none());
    }

    #[test]
    fn an_entry_a_create_cannot_name_is_offered_to_nobody() {
        let pages = (0..3).map(|number| {
            let mut rows = vec![format!("S1;M;600;{number};8;8;8;10")];
            let of = |i: usize| format!("{i};{};{};1;4;0;0;1", i + 1, i % 200);
            rows.extend((number * 254..600.min((number + 1) * 254)).map(of));
            let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
            page(number as u32, &rows)
        });
        let pool = Pool::of(pages.collect()).unwrap();
        assert_eq!((pool.offered().count(), pool.only_shown.len()), (512, 88));
        assert_eq!(pool.tiles().count(), 200);
    }

    #[test]
    fn a_page_of_another_shape_is_refused() {
        let head = "S1;M;1;0;6.8;8;6.8;10";
        let entry = "0;61;1;1;2;0;1;1";
        assert!(parse(PLACE, &[head, entry]).is_ok());
        for rows in [
            // tests/movies.rs: a server's before the sizes and the maps
            // only shown.
            ["S1;M;13;0;4.8;8", entry],
            [head, "0;1;1;1;2;0;0"],
            ["S1;M;1;1;6.8;8;6.8;10", entry],
            ["S1;M;1;0;6,8;8;6.8;10", entry],
            [head, "0;0;1;1;2;0;1;1"],
            [head, "0;61;1;6;2;0;1;1"],
            [head, "0;61;1;1;1;0;1;1"],
            [head, "0;61;1;1;2;2;1;1"],
        ] {
            assert!(parse(PLACE, &rows).is_err(), "{rows:?}");
        }
    }
}
