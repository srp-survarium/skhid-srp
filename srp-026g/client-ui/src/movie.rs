//! Read the game's eight movies. Work on a private copy only. Graphics and
//! timeline data come from the mounted movie, including content-pack edits.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use flate2::{Decompress, FlushDecompress, Status};
use ruffle_core::swf::{
    TagCode,
    avm2::{read, types::*, write},
    extensions::ReadSwfExt,
    read::Reader,
};
use ruffle_core::tag_utils::SwfMovie;

use crate::{Error, Result};

mod compat;
mod fonts;
mod guides;
mod skins;
pub(crate) use fonts::Fonts;
pub(crate) use guides::Guides;

/// The archive name and document class are a pair. A lobby movie cannot
/// accidentally be installed in place of a login movie or shared by cursors.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Movie {
    Cursor,
    DebugAnimations,
    Hud,
    LobbyMenu,
    LoginMenu,
    MainMenu,
    PlayerIcons,
    ReplayPlayer,
}

impl Movie {
    pub const ALL: [Movie; 8] = [
        Self::Cursor,
        Self::DebugAnimations,
        Self::Hud,
        Self::LobbyMenu,
        Self::LoginMenu,
        Self::MainMenu,
        Self::PlayerIcons,
        Self::ReplayPlayer,
    ];

    fn identity(self) -> (&'static str, &'static str) {
        match self {
            Self::Cursor => ("cursor", "cursor_fla.MainTimeline"),
            Self::DebugAnimations => ("debug_animations", "debug_animations_fla.MainTimeline"),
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

    pub(crate) fn load(self, bytes: &[u8]) -> Result<(SwfMovie, Guides, Fonts)> {
        let (data, guides, fonts) = prepare(self, bytes)?;
        Ok((
            SwfMovie::from_data(&data, format!("file:///{}", self.path()), None)?,
            guides,
            fonts,
        ))
    }
}

// Revision 111's largest movie (lobby) is 93,093,979 bytes uncompressed.
// Limit before allocating, including when a zlib stream lies about its size.
pub(crate) const MAX_BYTES: usize = 128 * 1024 * 1024;
const PORT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/SkhidMoviePort.tag"));
const FOCUS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/FocusManager.tag"));
const EXTENSIONS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/Extensions.tag"));

fn expand(bytes: &[u8]) -> Result<Vec<u8>> {
    let (header, data) = bytes
        .split_at_checked(8)
        .ok_or(Error::Movie("short header"))?;
    let size = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
    if !(14..=MAX_BYTES).contains(&size) || bytes.len() > MAX_BYTES {
        return Err(Error::Movie("size outside UI limits"));
    }
    let mut expanded = Vec::new();
    expanded
        .try_reserve_exact(size)
        .map_err(|_| Error::Memory)?;
    expanded.extend_from_slice(b"FWS");
    expanded.extend_from_slice(&header[3..]);
    match &header[..3] {
        b"FWS" if size == bytes.len() => expanded.extend_from_slice(data),
        b"CWS" => {
            let mut zlib = Decompress::new(true);
            let result = zlib.decompress_vec(data, &mut expanded, FlushDecompress::Finish);
            if !matches!(result, Ok(Status::StreamEnd))
                || zlib.total_in() != data.len() as u64
                || expanded.len() != size
            {
                return Err(Error::Movie("invalid compressed data or size"));
            }
        }
        _ => return Err(Error::Movie("unsupported signature or size")),
    }
    Ok(expanded)
}

pub(crate) struct Tag<'a> {
    pub kind: Option<TagCode>,
    pub body: &'a [u8],
    raw: &'a [u8],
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
    images: BTreeSet<u16>,
    skins: skins::Skins,
    root_tag: String,
}

fn prepare(kind: Movie, bytes: &[u8]) -> Result<(Vec<u8>, Guides, Fonts)> {
    let swf = expand(bytes)?;
    let version = swf[3];
    let mut reader = Reader::new(&swf[8..], version);
    reader.read_rectangle()?;
    // Frame rate and frame count.
    let stream = reader
        .get_ref()
        .get(4..)
        .ok_or(Error::Movie("short stage"))?;
    let mut symbols = BTreeMap::new();
    let mut images = BTreeSet::new();
    let mut skins = skins::Skins::default();
    let mut document = None;
    tags(stream, version, |tag| {
        skins.index(&tag, version)?;
        if matches!(
            tag.kind,
            Some(
                TagCode::DefineBits
                    | TagCode::DefineBitsJpeg2
                    | TagCode::DefineBitsJpeg3
                    | TagCode::DefineBitsJpeg4
                    | TagCode::DefineBitsLossless
                    | TagCode::DefineBitsLossless2
            )
        ) {
            images.insert(Reader::new(tag.body, version).read_character_id()?);
        }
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
        images,
        skins,
        root_tag: root.replace('.', "/"),
    };
    let mut output = Vec::new();
    output
        .try_reserve_exact(swf.len() + PORT.len() + 65536)
        .map_err(|_| Error::Memory)?;
    let start = swf.len() - stream.len();
    output.extend_from_slice(&swf[..start]);
    let mut attached = false;
    tags(stream, version, |tag| {
        if tag.kind == Some(TagCode::DoAbc2) {
            let script = Reader::new(tag.body, version).read_do_abc_2()?;
            if script.name.as_bytes() == b"scaleform/gfx/FocusManager" {
                output.extend_from_slice(FOCUS);
                return Ok(());
            }
            if kind == Movie::LobbyMenu && script.name.as_bytes() == b"scaleform/gfx/Extensions" {
                output.extend_from_slice(EXTENSIONS);
                return Ok(());
            }
            let head = tag.body.len() - script.data.len();
            let mut body = tag.body[..head].to_vec();
            if let Some(control) = Control::for_script(kind, script.name.as_bytes()) {
                control.adapt(script.data, &mut body)?;
            } else if script.name.as_bytes() == library.root_tag.as_bytes() {
                if attached {
                    return Err(Error::Movie("multiple root scripts"));
                }
                output.extend_from_slice(PORT);
                attach(script.data, root, &mut body)?;
                attached = true;
            }
            let listeners = unused_arguments(kind, script.name.as_bytes());
            if !listeners.is_empty() {
                let code = if body.len() > head {
                    &body[head..]
                } else {
                    script.data
                };
                let code = compat::event_listeners(code, listeners)?;
                body.truncate(head);
                body.extend_from_slice(&code);
            }
            let adapted = body.len() > head;
            let code = if adapted { &body[head..] } else { script.data };
            if let Some(code) = compat::gfx_methods(code)? {
                body.truncate(head);
                body.extend_from_slice(&code);
            } else if !adapted {
                return library.translate(tag, &mut output, None, 0);
            }
            emit(&mut output, TagCode::DoAbc2, &body);
            return Ok(());
        }
        library.translate(tag, &mut output, None, 0)
    })?;
    if !attached || output.len() > MAX_BYTES {
        return Err(Error::Movie("missing root script or oversized movie"));
    }
    let size = output.len() as u32;
    output[4..8].copy_from_slice(&size.to_le_bytes());
    let guides = guides::read(&output[start..], version)?;
    let fonts = fonts::read(&output[start..], version)?;
    Ok((output, guides, fonts))
}

/// The private copy's tags and its SWF version, for a native screen:
/// placements name their characters and each has its visible flag.
pub(crate) fn pictures(kind: Movie, bytes: &[u8]) -> Result<(u8, Vec<u8>)> {
    let (mut data, _, _) = prepare(kind, bytes)?;
    let version = data[3];
    let mut reader = Reader::new(&data[8..], version);
    reader.read_rectangle()?;
    // Frame rate and frame count.
    let start = data.len() + 4 - reader.get_ref().len();
    data.drain(..start.min(data.len()));
    Ok((version, data))
}

impl Library {
    fn translate(
        &mut self,
        tag: Tag<'_>,
        out: &mut Vec<u8>,
        parent: Option<u16>,
        depth: u8,
    ) -> Result<()> {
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
                        || self.images.contains(&entry.id)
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

/// Methods that declare no parameter and are called with one: listeners
/// of button events, and the callback the buy dialog hands its data to.
/// GFx drops the argument. AVM2 throws #1063 and the press did nothing:
/// the corner buttons, the match settings toggle, and Buy and Sell under
/// the item card.
fn unused_arguments(kind: Movie, script: &[u8]) -> &'static [&'static [u8]] {
    match (kind, script) {
        (Movie::LobbyMenu, b"LobbyMenu") => &[b"onMatchSettigsToggle"],
        (Movie::LobbyMenu, b"survarium/controls/StatusPanel") => {
            &[b"onClickSettings", b"onClickOff"]
        }
        (Movie::LobbyMenu, b"survarium/controls/ItemCard") => {
            &[b"onBtnClick1", b"onBtnClick2", b"onItemBuyAccept"]
        }
        _ => &[],
    }
}

fn name_of(pool: &ConstantPool, index: Index<Multiname>) -> Option<&[u8]> {
    let name = match pool.multinames.get(index.0.checked_sub(1)? as usize)? {
        Multiname::QName { name, .. } | Multiname::Multiname { name, .. } => name,
        _ => return None,
    };
    Some(pool.strings.get(name.0.checked_sub(1)? as usize)?)
}

/// Select by the owning movie, exact script and method. CLIK can probe
/// sealed Sprite layers and draw before the renderer, text or artwork
/// is available. The chat also needs GFx lookup and scrolling behavior.
enum Control {
    Slider,
    TextArea,
    VerticalAlign,
    ChatTab,
    BottomTab,
    Layout,
    Renderer,
    Play,
    Status,
    Tab,
    PlayerRow,
    Ammo,
    Confirmation,
    Inventory,
    Notification,
}

impl Control {
    fn for_script(kind: Movie, name: &[u8]) -> Option<Self> {
        if matches!(
            kind,
            Movie::MainMenu | Movie::ReplayPlayer | Movie::LobbyMenu
        ) && name == b"scaleform/gfx/TextFieldEx"
        {
            return Some(Self::VerticalAlign);
        }
        if matches!(
            kind,
            Movie::MainMenu | Movie::ReplayPlayer | Movie::LobbyMenu
        ) && name == b"scaleform/clik/controls/Slider"
        {
            return Some(Self::Slider);
        }
        if matches!(kind, Movie::MainMenu | Movie::LoginMenu | Movie::LobbyMenu)
            && name == b"survarium/messages/MessageApply"
        {
            return Some(Self::Confirmation);
        }
        if matches!(kind, Movie::LoginMenu | Movie::LobbyMenu)
            && name == b"scaleform/clik/controls/TextArea"
        {
            return Some(Self::TextArea);
        }
        if kind != Movie::LobbyMenu {
            return None;
        }
        match name {
            b"survarium/buttons/BottomTab" => Some(Self::BottomTab),
            b"survarium/chat/LobbyChatTab" => Some(Self::ChatTab),
            b"scaleform/clik/layout/Layout" => Some(Self::Layout),
            b"survarium/controls/ButtonBarDynam" => Some(Self::Renderer),
            b"survarium/buttons/ButtonClickPlay" => Some(Self::Play),
            b"survarium/controls/StatusPanel" => Some(Self::Status),
            b"survarium/buttons/TabToggleButton" => Some(Self::Tab),
            b"survarium/controls/PlayerListRenderer" => Some(Self::PlayerRow),
            b"survarium/ammo/AmmoShareControll" => Some(Self::Ammo),
            b"survarium/ammo/AmmoSlider" => Some(Self::Slider),
            b"survarium/messages/MessageExit" => Some(Self::Confirmation),
            b"survarium/controls/InventoryList" => Some(Self::Inventory),
            b"survarium/buttons/ButtonNotificationLog" => Some(Self::Notification),
            _ => None,
        }
    }

    fn adapt(self, bytes: &[u8], output: &mut Vec<u8>) -> Result<()> {
        let name: &[u8] = match self {
            Self::Slider => b"draw",
            Self::TextArea => b"configUI",
            Self::VerticalAlign => b"setVerticalAlign",
            Self::ChatTab => b"addMessage",
            Self::Layout => b"evaluateLayoutForSprite",
            Self::Renderer => b"updateRenderers",
            Self::BottomTab | Self::Play | Self::Tab | Self::Notification => b"updateText",
            Self::Status => b"updateButtons",
            Self::PlayerRow => b"updateData",
            Self::Ammo => b"showShareComponent",
            Self::Confirmation => b"onMessageAccept",
            Self::Inventory => b"setupInventoryData",
        };
        let mut abc = read::Reader::new(bytes).read()?;
        let pool = &mut abc.constant_pool;
        // TextFieldEx exposes class methods. All other controls here
        // override instance methods, even if a namesake exists on the class.
        let (method, member) = abc
            .instances
            .iter_mut()
            .zip(&mut abc.classes)
            .flat_map(|(instance, class)| {
                if matches!(self, Self::VerticalAlign) {
                    &mut class.traits
                } else {
                    &mut instance.traits
                }
            })
            .find_map(|item| {
                if let TraitKind::Method { method, .. } = item.kind
                    && name_of(pool, item.name) == Some(name)
                {
                    Some((method, item))
                } else {
                    None
                }
            })
            .ok_or(Error::Movie("missing CLIK method"))?;
        let body = abc
            .method_bodies
            .iter_mut()
            .find(|b| b.method == method && b.exceptions.is_empty())
            .ok_or(Error::Movie("unexpected CLIK method"))?;
        let mut code = Vec::new();
        let mut writer = write::Writer::new(&mut code);
        match self {
            Self::Slider => compat::slider(pool, body)?,
            Self::TextArea => {
                install_port(pool, body, "watchScroll", &[0])?;
            }
            Self::VerticalAlign => {
                install_port(pool, body, "alignText", &[1, 2])?;
            }
            Self::ChatTab => compat::receive_message(pool, member)?,
            Self::BottomTab => compat::tab_background(pool, body)?,
            Self::Tab | Self::PlayerRow => compat::tint(pool, body)?,
            Self::Ammo => compat::legacy_slots(pool, body)?,
            Self::Confirmation => compat::confirmation(pool, body)?,
            Self::Inventory => compat::inventory(pool, body)?,
            Self::Notification => compat::notification(pool, body)?,
            Self::Status => {
                // LocalizationData.updateCallbacks supplies a single String.
                // This one callback declares two untyped, unused arguments.
                // GFx supplies undefined for the second, AVM2 throws #1063.
                let signature = &mut abc.methods[method.0 as usize];
                if let [_, extra] = &mut signature.params[..] {
                    extra.default_value = Some(DefaultValue::Undefined);
                    signature.flags.insert(MethodFlags::HAS_OPTIONAL);
                } else {
                    return Err(Error::Movie("unexpected status callback"));
                }
            }
            Self::Layout => {
                pool.strings.push(b"layoutData".to_vec());
                for op in [
                    Op::GetLocal { index: 1 },
                    Op::IfTrue { offset: 1 },
                    Op::ReturnVoid,
                    Op::PushString {
                        value: Index::new(pool.strings.len() as u32),
                    },
                    Op::GetLocal { index: 1 },
                    Op::In,
                    Op::IfTrue { offset: 1 },
                    Op::ReturnVoid,
                ] {
                    writer.write_op(&op)?;
                }
            }
            Self::Renderer | Self::Play => {
                let field: &[u8] = match self {
                    Self::Play => b"_label",
                    _ => b"_itemRendererClass",
                };
                let mut reader = read::Reader::new(&body.code);
                let index = loop {
                    if reader.as_slice().is_empty() {
                        return Err(Error::Movie("missing CLIK property"));
                    }
                    if let Op::GetLex { index } | Op::GetProperty { index } = reader.read_op()?
                        && name_of(pool, index) == Some(field)
                    {
                        break index;
                    }
                };
                for op in [
                    Op::GetLocal { index: 0 },
                    Op::GetProperty { index },
                    Op::PushNull,
                    Op::IfNe { offset: 1 },
                    Op::ReturnVoid,
                ] {
                    writer.write_op(&op)?;
                }
            }
        }
        // The layout and label guards are straight-line prefixes on
        // void methods. Existing branches keep their relative offsets.
        code.append(&mut body.code);
        body.code = code;
        body.max_stack = body.max_stack.max(2);
        write::Writer::new(output).write(abc)?;
        Ok(())
    }
}

/// Stage.visible and Stage.focusRect are writable in GFx but throw #2071
/// in Flash. The host already withholds presentation until initialization,
/// and the lobby disables stageFocusRect just before clearing focusRect.
/// Consume the receiver and value at just these assignments, retaining
/// instruction positions (branches and exception ranges are relative).
fn stage_writes(pool: &ConstantPool, body: &mut MethodBody, root: &str) -> Result<()> {
    let mut reader = read::Reader::new(&body.code);
    let mut edits = Vec::new();
    let mut previous = (Op::Nop, Op::Nop);
    while !reader.as_slice().is_empty() {
        let start = reader.pos(&body.code);
        let op = reader.read_op()?;
        if let Op::SetProperty { index } = op
            && let Op::GetLex { index: object } | Op::GetProperty { index: object } = previous.0
            && name_of(pool, object) == Some(b"stage")
            && matches!(
                (root, name_of(pool, index), &previous.1),
                ("HUD", Some(b"visible"), Op::PushTrue | Op::PushFalse)
                    | ("LobbyMenu", Some(b"focusRect"), Op::PushNull)
            )
        {
            edits.push(start..reader.pos(&body.code));
        }
        previous = (previous.1, op);
    }
    for edit in edits {
        let mut writer = write::Writer::new(&mut body.code[edit.clone()]);
        writer.write_op(&Op::Pop)?;
        writer.write_op(&Op::Pop)?;
        for _ in 2..edit.len() {
            writer.write_op(&Op::Nop)?;
        }
    }
    Ok(())
}

fn public(pool: &mut ConstantPool, name: &str) -> Index<Multiname> {
    pool.namespaces.push(Namespace::Package(Index::new(0)));
    pool.strings.push(name.as_bytes().to_vec());
    pool.multinames.push(Multiname::QName {
        namespace: Index::new(pool.namespaces.len() as u32),
        name: Index::new(pool.strings.len() as u32),
    });
    Index::new(pool.multinames.len() as u32)
}

// Leave existing instructions and branch targets in place. The
// rewritten return now calls a method of the per-movie bridge.
fn install_port(
    pool: &mut ConstantPool,
    method: &mut MethodBody,
    callback: &str,
    locals: &[u32],
) -> Result<Index<Multiname>> {
    if method.code.pop() != Some(0x47) {
        return Err(Error::Movie("expected a final returnvoid"));
    }
    let port = public(pool, "SkhidMoviePort");
    let mut writer = write::Writer::new(&mut method.code);
    writer.write_op(&Op::GetLex { index: port })?;
    for &index in locals {
        if index >= method.num_locals {
            return Err(Error::Movie("missing port argument"));
        }
        writer.write_op(&Op::GetLocal { index })?;
    }
    writer.write_op(&Op::CallPropVoid {
        index: public(pool, callback),
        num_args: locals.len() as u32,
    })?;
    writer.write_op(&Op::ReturnVoid)?;
    method.max_stack = method.max_stack.max(1 + locals.len() as u32);
    Ok(port)
}

/// Append SkhidMoviePort.attach(this) immediately before the document
/// constructor's final return. No existing instruction or target is moved.
fn attach(bytes: &[u8], root: &str, output: &mut Vec<u8>) -> Result<()> {
    let mut abc = read::Reader::new(bytes).read()?;
    let pool = &mut abc.constant_pool;
    let class = root.rsplit('.').next().unwrap().as_bytes();
    let instance = abc
        .instances
        .iter()
        .find(|instance| name_of(pool, instance.name) == Some(class))
        .ok_or(Error::Movie("document class not defined"))?;
    if matches!(root, "HUD" | "LobbyMenu") {
        for body in &mut abc.method_bodies {
            stage_writes(pool, body, root)?;
        }
    }
    let method = abc
        .method_bodies
        .iter_mut()
        .find(|body| body.method == instance.init_method)
        .ok_or(Error::Movie("no document constructor"))?;
    let port = install_port(pool, method, "attach", &[0])?;
    if root == Movie::ReplayPlayer.identity().1 {
        let order = public(pool, "orderPlayers");
        for item in &instance.traits {
            if let TraitKind::Method { method, .. } = item.kind
                && name_of(pool, item.name) == Some(b"set_players_list")
                && let Some(body) = abc.method_bodies.iter_mut().find(|b| b.method == method)
            {
                compat::roster(pool, body, port, order)?;
            }
        }
    }
    write::Writer::new(output).write(abc)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_lobby_tab_art_is_tolerated_only_in_the_unused_hud_template() {
        let mut library = Library {
            kind: Movie::Hud,
            version: 11,
            symbols: BTreeMap::from([
                ("SrvPlayerProfileTab".into(), 5),
                ("SrvPlayerProfileTabHUD".into(), 6),
            ]),
            images: BTreeSet::new(),
            skins: skins::Skins::default(),
            root_tag: "HUD".into(),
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
