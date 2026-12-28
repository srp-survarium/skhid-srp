//! `schema.txt` read into the lists.

use std::collections::{BTreeMap, BTreeSet};

use super::rows::{BadRow, Row, rows};
use super::{
    Block, Event, File, Holds, Kind, Line, Lists, Need, ROW, Reading, Slot, State, Thing, Times,
    Word,
};

impl Lists {
    /// The lists that `text` writes down, or every row that does not read. The head of `schema.txt` tells the
    /// kinds of rows and their fields.
    pub fn read(text: &'static str) -> Result<Lists, Vec<BadRow>> {
        let rows = rows(text);
        let mut build = Build::default();
        let mut bad = Vec::new();
        // A proposed form needs its family, an include and a count need the lines.
        for step in [
            Build::family,
            Build::member,
            Build::form,
            Build::include,
            Build::count,
        ] {
            for row in &rows {
                bad.extend(step(&mut build, row).err().map(|why| BadRow {
                    line: row.line,
                    why,
                }));
            }
        }
        // What a bad row should have given, others would miss.
        if bad.is_empty() {
            bad = build.loose_ends();
        }
        bad.sort_by_key(|row| row.line);
        if bad.is_empty() {
            Ok(build.lists)
        } else {
            Err(bad)
        }
    }
}

#[derive(Default)]
struct Build {
    lists: Lists,
    /// What will be built with a family of proposed forms.
    families: BTreeMap<&'static str, &'static str>,
    /// The proposed forms, as the families call them.
    members: BTreeMap<&'static str, Member>,
    /// The lines that a count names, by their block.
    counted: BTreeSet<(&'static str, &'static str)>,
    /// What the rows speak of, with the rows' lines.
    spoken_of: Vec<(u32, Part)>,
    /// What the rows give.
    given: BTreeMap<Part, u32>,
}

struct Member {
    line: u32,
    later: &'static str,
    used: bool,
}

/// What one row gives and others speak of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Block(&'static str),
    Words(&'static str),
    Table(&'static str),
    Thing(Thing),
}

type Done = Result<(), String>;

impl Build {
    fn family(&mut self, row: &Row) -> Done {
        if row.kind != "family" {
            return Ok(());
        }
        let [name, what, _where, _cost] = row.fields()?;
        once(self.families.insert(name, what), name)
    }

    fn member(&mut self, row: &Row) -> Done {
        if row.kind != "member" {
            return Ok(());
        }
        let [family, form] = row.fields()?;
        let later = self
            .families
            .get(family)
            .ok_or_else(|| format!("there is no family '{family}'"))?;
        once(
            self.members.insert(
                form,
                Member {
                    line: row.line,
                    later,
                    used: false,
                },
            ),
            form,
        )
    }

    fn form(&mut self, row: &Row) -> Done {
        match row.kind {
            "file" => self.file(row),
            "node" => self.line(row),
            "event" => self.event(row),
            "reading" => self.reading(row),
            "enum" => self.words(row),
            "column" => self.column(row),
            "family" | "member" | "include" | "count" => Ok(()),
            other => Err(format!("no kind of row is called '{other}'")),
        }
    }

    fn file(&mut self, row: &Row) -> Done {
        let [state, path, holds, _meaning] = row.fields()?;
        let state = self.state(state, &format!("file {path}"))?;
        let (holds, part) = match holds.strip_prefix("table:") {
            Some(table) => (Holds::Table(table), Part::Table(table)),
            None => (Holds::Lines(holds), Part::Block(holds)),
        };
        self.spoken_of.push((row.line, part));
        self.lists.files.push(File { path, state, holds });
        Ok(())
    }

    fn line(&mut self, row: &Row) -> Done {
        let [state, blocks, word, values, named, block, _meaning] = row.fields()?;
        // The families call a line by the first block it stands in.
        let home = blocks.split(',').next().unwrap_or_default();
        let state = self.state(state, &format!("node {home} {word}"))?;
        let event = named.strip_prefix("$event");
        let line = Line {
            word,
            state,
            times: Times::Any,
            values: self.values(row, values, state)?,
            named: self.named(
                row,
                event.unwrap_or(named),
                state,
                &format!("prop {home} {word}"),
            )?,
            on_event: event.is_some(),
            block: self.block(row, block)?,
        };
        let mut names = BTreeSet::new();
        if let Some(slot) = line
            .values
            .iter()
            .chain(&line.named)
            .find(|slot| !names.insert(slot.name))
        {
            return Err(format!("two values are called '{}'", slot.name));
        }
        for block in blocks.split(',') {
            self.stand(row, block, line.clone())?;
        }
        Ok(())
    }

    /// Puts `line` into `block`.
    fn stand(&mut self, row: &Row, block: &'static str, line: Line) -> Done {
        self.given.entry(Part::Block(block)).or_insert(row.line);
        let lines = self.lists.blocks.entry(block).or_default();
        if lines.iter().any(|other| other.word == line.word) {
            return Err(format!(
                "the block '{block}' has a line '{}' already",
                line.word
            ));
        }
        lines.push(line);
        Ok(())
    }

    fn event(&mut self, row: &Row) -> Done {
        let [state, name, value, named, _meaning, lasting] = row.fields()?;
        let state = self.state(state, &format!("event {name}"))?;
        let own = if value == "-" {
            None
        } else {
            Some(Slot {
                name,
                state,
                kind: self.kind(row, value)?,
                need: Need::One,
            })
        };
        let named = self.named(row, named, state, &format!("eprop {name}"))?;
        let lasting = match lasting {
            "lasting" => true,
            "moment" => false,
            other => return Err(format!("an event is lasting or a moment, not '{other}'")),
        };
        let line = Line {
            word: name,
            state,
            times: Times::Any,
            values: Vec::new(),
            named: own.into_iter().chain(named).collect(),
            on_event: false,
            block: Block::None,
        };
        once(
            self.lists.events.insert(name, Event { line, lasting }),
            name,
        )
    }

    fn reading(&mut self, row: &Row) -> Done {
        let [state, name, of, gives, _meaning] = row.fields()?;
        let state = self.state(state, &format!("reading {name}"))?;
        let of = of
            .split_whitespace()
            .map(|kind| self.kind(row, kind))
            .collect::<Result<_, _>>()?;
        let gives = self.kind(row, gives)?;
        once(
            self.lists
                .readings
                .insert(name, Reading { state, of, gives }),
            name,
        )
    }

    fn words(&mut self, row: &Row) -> Done {
        let [state, list, written, _meaning] = row.fields()?;
        let mut words: Vec<Word> = Vec::new();
        for written in written.split_whitespace() {
            let word = written.trim_start_matches('~');
            let state = if word == written { state } else { "proposed" };
            let state = self.state(state, &format!("enum {list} {word}"))?;
            if words.iter().any(|other| other.word == word) {
                return Err(format!("'{word}' stands twice"));
            }
            words.push(Word { word, state });
        }
        self.given.insert(Part::Words(list), row.line);
        once(self.lists.words.insert(list, words), list)
    }

    fn column(&mut self, row: &Row) -> Done {
        let [state, table, name, signed, _meaning] = row.fields()?;
        let state = self.state(state, &format!("column {table} {name}"))?;
        let (kind, need) = match signed.strip_suffix('!') {
            Some(kind) => (kind, Need::One),
            None => (signed, Need::AtMostOne),
        };
        let column = Slot {
            name,
            state,
            kind: self.kind(row, kind)?,
            need,
        };
        self.given.entry(Part::Table(table)).or_insert(row.line);
        let block = self.lists.blocks.entry(table).or_insert_with(|| {
            vec![Line {
                word: ROW,
                state: State::Built,
                times: Times::Any,
                values: Vec::new(),
                named: Vec::new(),
                on_event: false,
                block: Block::None,
            }]
        });
        let [
            Line {
                word: ROW, named, ..
            },
        ] = block.as_mut_slice()
        else {
            return Err(format!("a block is called '{table}', like this table"));
        };
        if named.iter().any(|column| column.name == name) {
            return Err(format!("the table '{table}' has a column '{name}' already"));
        }
        named.push(column);
        Ok(())
    }

    /// Gives a block every line of another one, too.
    fn include(&mut self, row: &Row) -> Done {
        if row.kind != "include" {
            return Ok(());
        }
        let ["built", block, other, _meaning] = row.fields()? else {
            return Err("an include is always built".to_owned());
        };
        self.spoken_of.push((row.line, Part::Block(other)));
        for line in self.lists.blocks.get(other).cloned().unwrap_or_default() {
            self.stand(row, block, line)?;
        }
        Ok(())
    }

    /// How often some lines stand in some blocks.
    fn count(&mut self, row: &Row) -> Done {
        if row.kind != "count" {
            return Ok(());
        }
        let [blocks, times, words] = row.fields()?;
        let times = match times {
            "once" => Times::Once,
            "at-most-once" => Times::AtMostOnce,
            "at-least-once" => Times::AtLeastOnce,
            other => return Err(format!("no count is called '{other}'")),
        };
        for block in blocks.split(',') {
            for word in words.split_whitespace() {
                let line = self
                    .lists
                    .blocks
                    .get_mut(block)
                    .and_then(|lines| lines.iter_mut().find(|line| line.word == word));
                line.ok_or_else(|| format!("the block '{block}' has no line '{word}'"))?
                    .times = times;
                if !self.counted.insert((block, word)) {
                    return Err(format!("'{word}' is counted twice in the block '{block}'"));
                }
            }
        }
        Ok(())
    }

    /// The state that is `written` beside a form; `form` is what the families call it.
    fn state(&mut self, written: &str, form: &str) -> Result<State, String> {
        match (written, self.members.get_mut(form)) {
            ("built", None) => Ok(State::Built),
            ("built", Some(_)) => Err(format!(
                "'{form}' is built and still in a family of what is built later"
            )),
            ("proposed", Some(member)) => {
                member.used = true;
                Ok(State::Proposed {
                    later: member.later,
                })
            }
            ("proposed", None) => Err(format!("'{form}' is proposed and in no family")),
            (other, _) => Err(format!("a form is built or proposed, not '{other}'")),
        }
    }

    /// The values of a line: `name:type`, with `?` for one that may be left out and `*` for one or more.
    fn values(&mut self, row: &Row, cell: &'static str, state: State) -> Result<Vec<Slot>, String> {
        let mut slots: Vec<Slot> = Vec::new();
        for written in cell.split_whitespace() {
            let (name, kind, sign) = self.slot(row, written)?;
            let need = match sign {
                "" => Need::One,
                "?" => Need::AtMostOne,
                "*" => Need::Many,
                other => return Err(format!("a value has no sign '{other}'")),
            };
            if slots.last().is_some_and(|before| {
                before.need == Need::Many || before.need == Need::AtMostOne && need == Need::One
            }) {
                return Err(format!(
                    "'{name}' stands behind a value that may be left out or stand many times"
                ));
            }
            slots.push(Slot {
                name,
                state,
                kind,
                need,
            });
        }
        Ok(slots)
    }

    /// The named values of a line or an event: `name:type`, with `!` for one it cannot go without and `~`
    /// before a proposed one. `form` is what the families call the line or the event.
    fn named(
        &mut self,
        row: &Row,
        cell: &'static str,
        state: State,
        form: &str,
    ) -> Result<Vec<Slot>, String> {
        let mut slots = Vec::new();
        for written in cell.split_whitespace() {
            let bare = written.trim_start_matches('~');
            let (name, kind, sign) = self.slot(row, bare)?;
            let built = bare == written && state == State::Built;
            let state = self.state(
                if built { "built" } else { "proposed" },
                &format!("{form} {name}"),
            )?;
            let need = match sign {
                "" => Need::AtMostOne,
                "!" => Need::One,
                other => return Err(format!("a named value has no sign '{other}'")),
            };
            slots.push(Slot {
                name,
                state,
                kind,
                need,
            });
        }
        Ok(slots)
    }

    /// `name:type` and the sign after it.
    fn slot(
        &mut self,
        row: &Row,
        written: &'static str,
    ) -> Result<(&'static str, Kind, &'static str), String> {
        let (name, signed) = written
            .split_once(':')
            .ok_or_else(|| format!("'{written}' has no type"))?;
        let kind = signed.trim_end_matches(['?', '!', '*']);
        Ok((name, self.kind(row, kind)?, &signed[kind.len()..]))
    }

    fn kind(&mut self, row: &Row, written: &'static str) -> Result<Kind, String> {
        let kind = Kind::read(written).ok_or_else(|| format!("'{written}' is no type"))?;
        self.note(row, &kind);
        Ok(kind)
    }

    /// Notes what a slot of this kind gives or speaks of.
    fn note(&mut self, row: &Row, kind: &Kind) {
        match kind {
            Kind::New(thing) => {
                self.given.insert(Part::Thing(*thing), row.line);
            }
            Kind::NameOf(things) => {
                self.spoken_of
                    .extend(things.iter().map(|thing| (row.line, Part::Thing(*thing))));
            }
            Kind::Word(list) => self.spoken_of.push((row.line, Part::Words(list))),
            Kind::Names(kind) => self.note(row, kind),
            _ => {}
        }
    }

    /// What a line's block holds: `-` for none, `?` behind one that may be left out, `list(<thing>)`.
    fn block(&mut self, row: &Row, written: &'static str) -> Result<Block, String> {
        if written == "-" {
            return Ok(Block::None);
        }
        if let Some(thing) = written
            .strip_prefix("list(")
            .and_then(|written| written.strip_suffix(')'))
        {
            self.spoken_of.push((row.line, Part::Thing(Thing(thing))));
            return Ok(Block::Names(Kind::NameOf(vec![Thing(thing)])));
        }
        let (name, block) = match written.strip_suffix('?') {
            Some(name) => (name, Block::May(name)),
            None => (written, Block::Must(written)),
        };
        self.spoken_of.push((row.line, Part::Block(name)));
        Ok(block)
    }

    /// The rows that speak of something no row gives, and those whose form nothing uses.
    fn loose_ends(&self) -> Vec<BadRow> {
        let mut bad = Vec::new();
        for (line, part) in &self.spoken_of {
            if !self.given.contains_key(part) {
                bad.push(BadRow {
                    line: *line,
                    why: format!("there is no {part}"),
                });
            }
        }
        for (part, line) in &self.given {
            // A thing whose name nothing asks for is still a thing.
            if !matches!(part, Part::Thing(_))
                && self.spoken_of.iter().all(|(_, other)| other != part)
            {
                bad.push(BadRow {
                    line: *line,
                    why: format!("nothing uses the {part}"),
                });
            }
        }
        for (form, member) in &self.members {
            if !member.used {
                bad.push(BadRow {
                    line: member.line,
                    why: format!("no proposed form is called '{form}'"),
                });
            }
        }
        bad
    }
}

/// Refuses a name whose row took the place of an `earlier` one.
fn once<T>(earlier: Option<T>, name: &str) -> Done {
    if earlier.is_some() {
        Err(format!("'{name}' stands twice"))
    } else {
        Ok(())
    }
}

impl std::fmt::Display for Part {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Part::Block(name) => write!(f, "block '{name}'"),
            Part::Words(name) => write!(f, "list of words '{name}'"),
            Part::Table(name) => write!(f, "table '{name}'"),
            Part::Thing(Thing(name)) => write!(f, "line that names a '{name}'"),
        }
    }
}
