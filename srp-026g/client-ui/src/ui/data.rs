//! Plain game data used by the compiled screens. Populate a list only when
//! a panel asks for that table. Large room and weapon pictures stay encoded
//! until the matching tile, loading screen or preview is visible.
use super::*;

enum Item {
    String(Name),
    Int(i32),
    Constant(Name, Name),
}

type Row = &'static [(Name, Item)];
enum Series {
    Rows(&'static [Row]),
    Column(&'static [(Name, Name)]),
}
type Table = (Name, &'static [(Name, Series)]);

pub(super) struct Picture {
    pub name: Name,
    pub jpeg: &'static [u8],
    pub alpha: Option<&'static [u8]>,
}

include!(concat!(env!("OUT_DIR"), "/ui_data.rs"));

pub(super) fn picture(name: &str) -> Option<&'static Picture> {
    PICTURES.iter().find(|p| p.name == name)
}

pub(super) fn name(key: &str) -> Option<Name> {
    TABLES
        .iter()
        .find_map(|&(name, _)| (name == key).then_some(name))
        .or_else(|| picture(key).map(|p| p.name))
}

impl View {
    pub(in crate::ui) fn load_table(&self, class: Name, target: V) -> Reply {
        if let Some(p) = picture(class) {
            let (w, h) = ruffle_render::utils::decode_define_bits_jpeg_dimensions(p.jpeg)
                .map_err(|_| Fault::Artwork)?;
            self.write_field(target, "WIDTH", Number(w.into()))?;
            self.write_field(target, "HEIGHT", Number(h.into()))?;
        }
        if let Some((_, series)) = TABLES.iter().find(|(name, _)| *name == class) {
            for (name, entries) in *series {
                let value = match entries {
                    Series::Column(column) => {
                        let map = self.record(&[]);
                        for &(key, value) in *column {
                            self.write_field(map, key, self.text(value))?;
                        }
                        map
                    }
                    Series::Rows(source) => {
                        let mut rows = Vec::with_capacity(source.len());
                        for &fields in *source {
                            let row = self.record(&[]);
                            for (field, cell) in fields {
                                let value = match *cell {
                                    Item::Int(n) => Number(n.into()),
                                    Item::String(text) => self.text(text),
                                    Item::Constant(owner, key) => {
                                        self.get(self.class(owner)?, key)?
                                    }
                                };
                                self.write_field(row, field, value)?;
                            }
                            rows.push(row);
                        }
                        self.array(rows)
                    }
                };
                self.write_field(target, name, value)?;
            }
        }
        Ok(Undefined)
    }
}
