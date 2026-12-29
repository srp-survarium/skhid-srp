//! Typed views of the game's binary configs. The item cook can select shot
//! sounds in its exclusive copy before handing out a read-only config.
use core::{ffi::CStr, marker::PhantomData, num::NonZeroU16};
use crate::raw;
use super::Thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError { Missing, WrongType, MissingChildren }

/// The items dictionary on its configuration callback, borrowed for this hook.
pub fn dictionary<'t>(ctx: &'t super::Context<'_>) -> Option<ConfigTable<'t>> {
    // SAFETY: the site's ESP, on_configs_loaded's entry: [esp+4] its
    // queries_result, alive while the callback runs on this thread; the
    // results' count, which the callback reads too (0x2C8AF5); the first,
    // the static dictionary, a binary config (class 1Fh) whose root its
    // loader relocated; the views of it do not outlive this call.
    unsafe {
        let results = raw::site::attachments_dictionary_configs::frame(ctx)?.results()?;
        if super::world::read(results.count()) == 0 {
            return None;
        }
        let root = results.results().binary_config()?.root()?;
        ConfigValue::read(root).and_then(ConfigValue::table).ok()
    }
}

pub enum ConfigValue<'t> {
    /// A boolean (type 0): its u32 not 0 (0.10b binary_config_value::operator bool).
    Boolean(bool),
    Integer(u32),
    Number(f32),
    Table(ConfigTable<'t>),
    Array(ConfigEntries<'t>),
    /// A text (type 5): its bytes, without the zero.
    Text(&'t CStr),
    /// A native float2 (type 6).
    Pair([f32; 2]),
    /// A float3 (type 7): its three floats.
    Vector([f32; 3]),
    /// A float4 (type 8): its four floats.
    Quad([f32; 4]),
    Unsupported,
}

impl<'t> ConfigValue<'t> {
    /// The binary config resource is alive and immutable during this hook;
    /// its loader has relocated every node and child array.
    pub(super) unsafe fn read(node: raw::EngineCfg) -> Result<Self, ConfigError> {
        // SAFETY: the caller owns the resource for this view's lifetime.
        unsafe {
            Ok(match node.node_type().read() {
                0 => Self::Boolean(node.data().read() != 0),
                1 => Self::Integer(node.data().read()),
                2 => Self::Number(f32::from_bits(node.data().read())),
                kind @ (3 | 4) => {
                    let entries = match NonZeroU16::new(node.count().read()) {
                        None => Entries::Empty,
                        Some(count) => Entries::Populated {
                            first: node.children().ok_or(ConfigError::MissingChildren)?, count,
                            lifetime: PhantomData,
                        },
                    };
                    let entries = ConfigEntries(entries);
                    if kind == 3 { Self::Table(ConfigTable { node, entries }) } else { Self::Array(entries) }
                }
                // a text's count is its bytes with the zero: the string is
                // read no further than that.
                5 => super::ui::c_string(node.text(), usize::from(node.count().read()))
                    .map_or(Self::Unsupported, Self::Text),
                6 if node.count().read() == 8 => match node.vector() {
                    at if at.is_null() => Self::Unsupported,
                    at => Self::Pair(super::world::floats(at)),
                },
                7 => match node.vector() {
                    at if at.is_null() => Self::Unsupported,
                    at => Self::Vector(super::world::floats(at)),
                },
                8 if node.count().read() == 16 => match node.vector() {
                    at if at.is_null() => Self::Unsupported,
                    at => Self::Quad(super::world::floats(at)),
                },
                _ => Self::Unsupported,
            })
        }
    }
    pub fn boolean(self) -> Result<bool, ConfigError> {
        match self { Self::Boolean(b) => Ok(b), _ => Err(ConfigError::WrongType) }
    }
    pub fn integer(self) -> Result<u32, ConfigError> {
        match self { Self::Integer(n) => Ok(n), _ => Err(ConfigError::WrongType) }
    }
    /// A flag as the game's own readers take one (a test of the value's
    /// data against 0): a boolean, or an integer that is not 0.
    pub fn flag(self) -> Result<bool, ConfigError> {
        match self {
            Self::Boolean(flag) => Ok(flag), Self::Integer(n) => Ok(n != 0),
            _ => Err(ConfigError::WrongType),
        }
    }
    pub fn number(self) -> Result<f32, ConfigError> {
        match self {
            Self::Integer(n) => Ok((n as i32) as f32), Self::Number(n) => Ok(n),
            _ => Err(ConfigError::WrongType),
        }
    }
    pub fn text(self) -> Result<&'t CStr, ConfigError> {
        match self { Self::Text(text) => Ok(text), _ => Err(ConfigError::WrongType) }
    }
    pub fn vector(self) -> Result<[f32; 3], ConfigError> {
        match self { Self::Vector(v) => Ok(v), _ => Err(ConfigError::WrongType) }
    }
    pub fn table(self) -> Result<ConfigTable<'t>, ConfigError> {
        match self { Self::Table(table) => Ok(table), _ => Err(ConfigError::WrongType) }
    }
    pub fn entries(self) -> Result<ConfigEntries<'t>, ConfigError> {
        match self {
            Self::Table(table) => Ok(table.entries), Self::Array(entries) => Ok(entries),
            _ => Err(ConfigError::WrongType),
        }
    }
    /// The values of a table or an array.
    pub fn as_entries(&self) -> Option<&ConfigEntries<'t>> {
        match self {
            Self::Table(table) => Some(&table.entries), Self::Array(entries) => Some(entries),
            _ => None,
        }
    }
}

/// More than any key has.
const KEY_BYTES: usize = u16::MAX as usize;

pub struct ConfigTable<'t> { node: raw::EngineCfg, entries: ConfigEntries<'t> }

impl<'t> ConfigTable<'t> {
    pub fn get(&self, name: &CStr) -> Result<Option<ConfigValue<'t>>, ConfigError> {
        // SAFETY: this node was parsed as a table; its binary config lives
        // for 't and name is a terminated string for both native calls.
        unsafe {
            if raw::engine_cfg_has(Some(self.node), name.as_ptr().cast()) == 0 { return Ok(None); }
            let child = raw::engine_cfg_child(Some(self.node), name.as_ptr().cast()).ok_or(ConfigError::Missing)?;
            ConfigValue::read(child).map(Some)
        }
    }
    pub fn required(&self, name: &CStr) -> Result<ConfigValue<'t>, ConfigError> {
        self.get(name)?.ok_or(ConfigError::Missing)
    }
    pub fn entries(self) -> ConfigEntries<'t> { self.entries }
}

pub struct ConfigEntries<'t>(Entries<'t>);

enum Entries<'t> {
    Empty,
    Populated { first: raw::EngineCfg, count: NonZeroU16, lifetime: PhantomData<&'t Thread> },
}

impl<'t> ConfigEntries<'t> {
    pub fn len(&self) -> usize {
        match &self.0 { Entries::Empty => 0, Entries::Populated { count, .. } => usize::from(count.get()) }
    }
    pub fn is_empty(&self) -> bool { matches!(self.0, Entries::Empty) }
    fn node_at(&self, index: usize) -> Option<raw::EngineCfg> {
        let Entries::Populated { first, count, .. } = &self.0 else { return None };
        (index < usize::from(count.get())).then(|| {
            // SAFETY: the index is inside the relocated records owned by this config.
            unsafe { first.at(index) }
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = Result<ConfigValue<'t>, ConfigError>> + '_ {
        (0..self.len()).map(|i| {
            let child = self.node_at(i).ok_or(ConfigError::Missing)?;
            // SAFETY: the entry belongs to this config and lives for its lifetime.
            unsafe { ConfigValue::read(child) }
        })
    }

    /// The values with their keys. One of an array has none.
    pub fn keyed(&self) -> impl Iterator<Item = (Option<&'t CStr>, Result<ConfigValue<'t>, ConfigError>)> + '_ {
        (0..self.len()).filter_map(|i| self.node_at(i)).map(|node| {
            // SAFETY: the entry belongs to this config and lives for its lifetime, and so does its key, a C string.
            unsafe { (super::ui::c_string(node.name(), KEY_BYTES), ConfigValue::read(node)) }
        })
    }
}

/// A checked replacement for one string in an unpublished config. The text is
/// already owned by that same config, so both views can keep using it after publication.
struct ShotText<'a> {
    destination: raw::EngineCfg,
    sound: &'a CStr,
    bytes: u16,
}

impl<'a> ShotText<'a> {
    fn view(sounds: &ConfigTable<'a>, alternative: &ConfigTable<'a>, view: &CStr) -> Option<Self> {
        let ConfigValue::Array(events) = sounds.required(view).ok()? else { return None };
        let ConfigValue::Array(first) = events.iter().next()?.ok()? else { return None };
        // A composite shot event is [257, resource name]. Later events can be reloads.
        if first.iter().next()?.ok()?.integer().ok()? != 257 { return None; }
        let destination = first.node_at(1)?;
        // SAFETY: node_at returned an in-bounds record in the same live config.
        unsafe { ConfigValue::read(destination) }.ok()?.text().ok()?;
        let sound = alternative.required(view).ok()?.text().ok()?;
        let bytes = u16::try_from(sound.to_bytes_with_nul().len()).ok()?;
        Some(Self { destination, sound, bytes })
    }

    /// The caller has exclusive access to the config that owns both records.
    unsafe fn apply(self) {
        // SAFETY: the checked destination is a text node; the terminated string is
        // inside this same config and stays alive as long as the destination.
        unsafe { self.destination.set_text(self.sound.as_ptr().cast_mut().cast()) };
        // SAFETY: this text node's length includes the terminating zero.
        unsafe { self.destination.count().write(self.bytes) };
    }
}

fn muzzle_shots(root: ConfigTable<'_>) -> Option<[ShotText<'_>; 2]> {
    let data = root.required(c"data").ok()?.table().ok()?;
    let alternative = data.get(c"srp_muzzle_shot").ok()??.table().ok()?;
    let muzzle = data.get(c"srp_muzzle").ok()??.integer().ok()?;
    NonZeroU16::new(u16::try_from(muzzle).ok()?)?;
    let states = root.required(c"states").ok()?.table().ok()?;
    let fire = states.required(c"fire").ok()?.table().ok()?;
    let sounds = fire.required(c"sounds").ok()?.table().ok()?;
    Some([ShotText::view(&sounds, &alternative, c"first_view")?,
          ShotText::view(&sounds, &alternative, c"third_view")?])
}

/// # Safety
/// The item cook exclusively owns this relocated, unpublished config. Change
/// both views together, and only on a weapon that defines a factory muzzle.
pub(super) unsafe fn apply_muzzle_shot(node: raw::EngineCfg) {
    // SAFETY: the caller holds the complete, relocated allocation.
    let Ok(ConfigValue::Table(root)) = (unsafe { ConfigValue::read(node) }) else { return };
    if let Some(shots) = muzzle_shots(root) {
        for shot in shots {
            // SAFETY: validation is complete; each destination is in this private copy.
            unsafe { shot.apply() };
        }
    }
}
