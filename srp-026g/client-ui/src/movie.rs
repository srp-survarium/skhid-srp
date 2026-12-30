//! Read the mounted movies without changing the game's bytes.
//! Keep picture data separately from the normalized display lists.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use swf::{TagCode, read::Reader};

use crate::{Error, Result};

mod guides;
mod input;
mod pictures;
mod skins;
pub(crate) use guides::Guides;
pub(crate) use pictures::Encoded;

/// The archive name and document class are a pair. A lobby movie cannot
/// accidentally be installed in place of a login movie or shared by cursors.
///
/// The game mounts one more, `debug_animations`: the network statistics of
/// `-net_stats`, which it cannot draw (`docs/notes/native-ui/small-movies.md`).
/// It has no view, and its file is refused like an unknown one.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Movie {
    Cursor,
    Hud,
    LobbyMenu,
    LoginMenu,
    MainMenu,
    PlayerIcons,
    ReplayPlayer,
}

impl Movie {
    pub const ALL: [Movie; 7] = [
        Self::Cursor,
        Self::Hud,
        Self::LobbyMenu,
        Self::LoginMenu,
        Self::MainMenu,
        Self::PlayerIcons,
        Self::ReplayPlayer,
    ];

    pub(crate) fn identity(self) -> (&'static str, &'static str) {
        match self {
            Self::Cursor => ("cursor", "cursor_fla.MainTimeline"),
            Self::Hud => ("hud", "HUD"),
            Self::LobbyMenu => ("lobby_menu", "LobbyMenu"),
            Self::LoginMenu => ("login_menu", "LoginMenu"),
            Self::MainMenu => ("main_menu", "MainMenu"),
            Self::PlayerIcons => ("player_icons", "player_icons_fla.MainTimeline"),
            Self::ReplayPlayer => ("replay_player", "replay_player_fla.MainTimeline"),
        }
    }

    pub fn name(self) -> &'static str {
        self.identity().0
    }

    pub fn path(self) -> String {
        format!("flash_movies/{}.swf", self.name())
    }

    pub fn from_path(path: &[u8]) -> Option<Self> {
        let file = path.rsplit(|c| matches!(c, b'/' | b'\\')).next()?;
        let (stem, ext) = file.split_at_checked(file.len().checked_sub(4)?)?;
        if !ext.eq_ignore_ascii_case(b".swf") {
            return None;
        }
        Self::ALL
            .into_iter()
            .find(|movie| stem.eq_ignore_ascii_case(movie.name().as_bytes()))
    }

    pub(crate) fn load(self, bytes: &[u8]) -> Result<Artwork> {
        prepare(self, bytes)
    }
}

/// A checked, data-only view of the current mount. No executable tags
/// enter the artwork library, even inside sprite timelines.
pub(crate) struct Artwork {
    pub kind: Movie,
    pub version: u8,
    pub rate: f64,
    pub stream: Vec<u8>,
    pub guides: Guides,
    pub symbols: BTreeMap<String, u16>,
    pub pictures: BTreeMap<u16, Encoded>,
}

// The largest mounted movie in revision 116 is 93,365,056 bytes
// uncompressed. Bound both the input and the declared output.
pub(crate) const MAX_BYTES: usize = 128 * 1024 * 1024;

pub(crate) struct Tag<'a> {
    pub kind: Option<TagCode>,
    pub body: &'a [u8],
    raw: &'a [u8],
}

fn is_script(kind: Option<TagCode>) -> bool {
    matches!(
        kind,
        Some(TagCode::DoAbc | TagCode::DoAbc2 | TagCode::DoAction | TagCode::DoInitAction)
    )
}

pub(crate) fn tags(
    mut data: &[u8],
    version: u8,
    mut visit: impl FnMut(Tag<'_>) -> Result<()>,
) -> Result<()> {
    while !data.is_empty() {
        let mut reader = Reader::new(data, version);
        let (code, size) = reader.read_tag_code_and_length()?;
        let (body, rest) = reader
            .get_ref()
            .split_at_checked(size)
            .ok_or(Error::Movie("truncated tag"))?;
        let kind = TagCode::from_u16(code);
        visit(Tag {
            kind,
            body,
            raw: &data[..data.len() - rest.len()],
        })?;
        data = rest;
        if kind == Some(TagCode::End) {
            return if body.is_empty() && data.is_empty() {
                Ok(())
            } else {
                Err(Error::Movie("trailing data after End"))
            };
        }
    }
    Err(Error::Movie("missing End"))
}

fn emit(output: &mut Vec<u8>, kind: TagCode, body: &[u8]) {
    output.extend_from_slice(&(((kind as u16) << 6) | 63).to_le_bytes());
    output.extend_from_slice(&(body.len() as u32).to_le_bytes());
    output.extend_from_slice(body);
}

struct Library {
    kind: Movie,
    version: u8,
    symbols: BTreeMap<String, u16>,
    pictures: BTreeMap<u16, Encoded>,
    skins: skins::Skins,
}

fn prepare(kind: Movie, bytes: &[u8]) -> Result<Artwork> {
    let mut symbols = BTreeMap::new();
    let mut pictures = pictures::Index::default();
    let mut skins = skins::Skins::default();
    let mut document = None;
    let mut stream = Vec::new();
    let (version, rate) = input::read(bytes, |tag, version| {
        skins.index(&tag, version)?;
        if pictures.read(&tag, version)? {
            return Ok(());
        }
        stream
            .try_reserve(tag.raw.len())
            .map_err(|_| Error::Memory)?;
        stream.extend_from_slice(tag.raw);
        if tag.kind == Some(TagCode::SymbolClass) {
            // SymbolClass and ExportAssets use the same id/name encoding.
            for symbol in Reader::new(tag.body, version).read_export_assets()? {
                let name = std::str::from_utf8(symbol.name.as_bytes())
                    .map_err(|_| Error::Movie("invalid symbol name"))?
                    .to_owned();
                if symbol.id == 0 && document.replace(name.clone()).is_some() {
                    return Err(Error::Movie("multiple document classes"));
                }
                symbols.insert(name, symbol.id);
            }
        }
        Ok(())
    })?;
    let root = kind.identity().1;
    if document.as_deref() != Some(root) {
        return Err(Error::Movie("unexpected document class"));
    }
    let mut library = Library {
        kind,
        version,
        symbols,
        pictures: pictures.images,
        skins,
    };
    let mut output = Vec::new();
    output
        .try_reserve_exact(stream.len())
        .map_err(|_| Error::Memory)?;
    tags(&stream, version, |tag| {
        library.translate(tag, &mut output, None, 0)
    })?;
    if output.len() > MAX_BYTES {
        return Err(Error::Movie("oversized artwork"));
    }
    Ok(Artwork {
        kind,
        version,
        rate,
        guides: guides::read(&output, version)?,
        stream: output,
        symbols: library.symbols,
        pictures: library.pictures,
    })
}

impl Library {
    fn translate(
        &mut self,
        tag: Tag<'_>,
        out: &mut Vec<u8>,
        parent: Option<u16>,
        depth: u8,
    ) -> Result<()> {
        if is_script(tag.kind) {
            return Ok(());
        }
        match tag.kind {
            Some(TagCode::DefineSprite) => {
                if depth >= 16 {
                    return Err(Error::Movie("too many nested definitions"));
                }
                let (header, timeline) = tag
                    .body
                    .split_at_checked(4)
                    .ok_or(Error::Movie("short sprite"))?;
                let mut body = header.to_vec();
                let id = u16::from_le_bytes([header[0], header[1]]);
                tags(timeline, self.version, |child| {
                    if depth == 0
                        && let Some(place) = self.skins.place(id, &child, self.version, out)?
                    {
                        emit(&mut body, TagCode::PlaceObject3, &place);
                        return Ok(());
                    }
                    self.translate(child, &mut body, Some(id), depth + 1)
                })?;
                emit(out, TagCode::DefineSprite, &body);
            }
            Some(TagCode::PlaceObject3) => self.place(tag.body, out, parent)?,
            Some(TagCode::ExportAssets) if self.kind == Movie::LobbyMenu => {
                // Old map pictures replaced by independent tiles still have
                // AS2 exports in the source art. Preserve all live entries.
                let mut assets = Reader::new(tag.body, self.version).read_export_assets()?;
                assets.retain(|entry| {
                    !entry.name.as_bytes().starts_with(b"Level")
                        || self.pictures.contains_key(&entry.id)
                        || self.symbols.values().any(|&id| id == entry.id)
                });
                let mut body = (assets.len() as u16).to_le_bytes().to_vec();
                for entry in assets {
                    body.extend_from_slice(&entry.id.to_le_bytes());
                    body.extend_from_slice(entry.name.as_bytes());
                    body.push(0);
                }
                emit(out, TagCode::ExportAssets, &body);
            }
            Some(TagCode::DefineEditText) => {
                let mut reader = Reader::new(tag.body, self.version);
                reader.read_character_id()?;
                reader.read_rectangle()?;
                let offset = tag.body.len() - reader.get_ref().len();
                let flags = reader
                    .get_ref()
                    .get(..2)
                    .ok_or(Error::Movie("short text flags"))?;
                if flags[0] & 1 == 0 && flags[1] & 128 != 0 {
                    let mut b = tag.body.to_vec();
                    self.resolve(&mut b, offset + 2)?;
                    b[offset] |= 1;
                    b[offset + 1] &= !128;
                    emit(out, TagCode::DefineEditText, &b);
                } else {
                    out.extend_from_slice(tag.raw);
                }
            }
            _ => out.extend_from_slice(tag.raw),
        }
        Ok(())
    }

    fn resolve(&self, body: &mut Vec<u8>, at: usize) -> Result<()> {
        let size = body[at..]
            .iter()
            .position(|&b| b == 0)
            .ok_or(Error::Movie("unterminated class"))?;
        let name =
            std::str::from_utf8(&body[at..at + size]).map_err(|_| Error::Movie("invalid class"))?;
        let id = self
            .symbols
            .get(name)
            .ok_or(Error::Movie("unresolved class"))?;
        body.splice(at..=at + size, id.to_le_bytes());
        Ok(())
    }

    fn place(&self, bytes: &[u8], out: &mut Vec<u8>, parent: Option<u16>) -> Result<()> {
        const CHARACTER: u8 = 2;
        const CLASS: u8 = 8;
        const IMAGE: u8 = 16;
        const VISIBLE: u8 = 32;

        if bytes.len() < 4 {
            return Err(Error::Movie("short placement"));
        }
        let mut b = bytes.to_vec();
        if b[1] & CLASS != 0 && b[0] & CHARACTER == 0 {
            // The unused lobby template in the HUD (sprite 910 in rev
            // 111) references four lobby-only assets. HUDProfileSelector
            // instantiates SrvProfileSelectorHUD, whose renderer is
            // SrvPlayerProfileTabHUD. Never skip one of its placements.
            if self.kind == Movie::Hud
                && parent.is_some_and(|id| self.symbols.get("SrvPlayerProfileTab") == Some(&id))
                && let Some(end) = b[4..].iter().position(|&c| c == 0)
                && let Ok(name) = std::str::from_utf8(&b[4..4 + end])
                && matches!(
                    name,
                    "tab_normal" | "tab_norma_glass" | "tab_disabled" | "tab_pressed"
                )
                && !self.symbols.contains_key(name)
            {
                return Ok(());
            }
            self.resolve(&mut b, 4)?;
            b[1] &= !CLASS;
            b[0] |= CHARACTER;
        }
        if b[0] & CHARACTER != 0 && b[1] & CLASS == 0 {
            b[1] &= !IMAGE;
        }
        if b[1] & VISIBLE != 0 {
            // The GFx exporter omits the final byte for visible=false.
            // Leave an explicit byte, including true, unchanged.
            if Reader::new(&b, self.version)
                .read_place_object_2_or_3(3)
                .is_err()
            {
                b.push(0);
                Reader::new(&b, self.version).read_place_object_2_or_3(3)?;
            }
        }
        emit(out, TagCode::PlaceObject3, &b);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mounted_path_opens_its_movie_and_the_network_statistics_are_refused() {
        let mounted =
            |name| Movie::from_path(format!("resources/flash_movies/{name}.swf").as_bytes());
        assert_eq!(mounted("login_menu"), Some(Movie::LoginMenu));
        assert_eq!(mounted("debug_animations"), None);
    }

    fn sample(script: Option<&[u8]>) -> Vec<u8> {
        // FWS header, zero rectangle, 30 Hz, one frame.
        let mut file = b"FWS\x0b\0\0\0\0\x08\0\0\x1e\x01\0".to_vec();
        emit(&mut file, TagCode::SymbolClass, b"\x01\0\0\0LoginMenu\0");
        let mut clip = vec![1, 0, 1, 0];
        if let Some(bytes) = script {
            for tag in [
                TagCode::DoAbc,
                TagCode::DoAbc2,
                TagCode::DoAction,
                TagCode::DoInitAction,
            ] {
                emit(&mut file, tag, bytes);
                emit(&mut clip, tag, bytes);
            }
        }
        emit(&mut clip, TagCode::FrameLabel, b"start\0");
        emit(&mut clip, TagCode::ShowFrame, &[]);
        emit(&mut clip, TagCode::End, &[]);
        emit(&mut file, TagCode::DefineSprite, &clip);
        emit(&mut file, TagCode::ShowFrame, &[]);
        emit(&mut file, TagCode::End, &[]);
        let length = file.len() as u32;
        file[4..8].copy_from_slice(&length.to_le_bytes());
        file
    }

    #[test]
    fn embedded_code_cannot_affect_the_artwork_or_its_linkage() {
        let clean = Movie::LoginMenu.load(&sample(None)).unwrap();
        assert_eq!(clean.rate, 30.);
        assert!(clean.stream.windows(6).any(|s| s == b"start\0"));
        for code in [&[][..], b"\xff\x07", b"unreadable program data"] {
            let bytes = sample(Some(code));
            let art = Movie::LoginMenu.load(&bytes).unwrap();
            assert_eq!(art.stream, clean.stream);
            assert_eq!(art.symbols, clean.symbols);
            assert!(Movie::Hud.load(&bytes).is_err());
        }
    }

    #[test]
    fn streaming_separates_large_code_and_images_from_the_control_tree() {
        use flate2::{Compression, write::ZlibEncoder};
        use std::io::Write;

        let plain = sample(None);
        let mut bytes = plain[..14].to_vec();
        let data = vec![0x37; 65539];
        emit(&mut bytes, TagCode::DoAbc2, &data);
        let mut bitmap = vec![19, 0, 5, 1, 0, 1, 0];
        bitmap.extend_from_slice(&data);
        emit(&mut bytes, TagCode::DefineBitsLossless2, &bitmap);
        emit(&mut bytes, TagCode::DoAction, &data);
        bytes.extend_from_slice(&plain[14..]);
        let len = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&len.to_le_bytes());
        let mut header = bytes[..8].to_vec();
        header[0] = b'C';
        let mut encoder = ZlibEncoder::new(header, Compression::fast());
        encoder.write_all(&bytes[8..]).unwrap();
        let packed = encoder.finish().unwrap();
        let expected = Movie::LoginMenu.load(&plain).unwrap();
        for input in [bytes, packed] {
            let actual = Movie::LoginMenu.load(&input).unwrap();
            assert_eq!(expected.stream, actual.stream);
            assert_eq!(actual.pictures.len(), 1);
            let Encoded::Lossless(bits) = &actual.pictures[&19] else {
                panic!("unexpected image type")
            };
            assert_eq!(&*bits.data, data);
        }
    }

    #[test]
    fn compressed_mount_has_to_end_at_the_declared_size() {
        use flate2::{Compression, write::ZlibEncoder};
        use std::io::Write;
        let plain = sample(None);
        let mut header = plain[..8].to_vec();
        header[0] = b'C';
        let mut encoder = ZlibEncoder::new(header, Compression::fast());
        encoder.write_all(&plain[8..]).unwrap();
        let compressed = encoder.finish().unwrap();
        let load = |bytes: &[u8]| Movie::LoginMenu.load(bytes);
        assert_eq!(
            load(&compressed).unwrap().stream,
            load(&plain).unwrap().stream
        );
        for size in [plain.len() - 1, plain.len() + 1, MAX_BYTES + 1] {
            let mut bad = compressed.clone();
            bad[4..8].copy_from_slice(&(size as u32).to_le_bytes());
            assert!(load(&bad).is_err());
        }
        for n in 0..compressed.len() {
            assert!(load(&compressed[..n]).is_err(), "accepted {n} bytes");
        }
        let mut checksum = compressed.clone();
        *checksum.last_mut().unwrap() ^= 1;
        assert!(load(&checksum).is_err());
        let mut trailing = compressed;
        trailing.push(0);
        assert!(load(&trailing).is_err());
    }

    #[test]
    fn missing_lobby_tab_art_is_tolerated_only_in_the_unused_hud_template() {
        let mut library = Library {
            kind: Movie::Hud,
            version: 11,
            symbols: BTreeMap::from([
                ("SrvPlayerProfileTab".into(), 5),
                ("SrvPlayerProfileTabHUD".into(), 6),
            ]),
            pictures: BTreeMap::new(),
            skins: skins::Skins::default(),
        };
        let mut output = Vec::new();
        let placement = b"\x04\x18\x01\x00tab_normal\x00\x02\x00";
        assert!(library.place(placement, &mut output, Some(6)).is_err());
        assert!(library.place(placement, &mut output, None).is_err());
        library.place(placement, &mut output, Some(5)).unwrap();
        assert!(output.is_empty());
        library.symbols.insert("tab_normal".into(), 10);
        library.place(placement, &mut output, Some(5)).unwrap();
        assert!(!output.is_empty());
    }
}
