//! The cooks of animation resources, from where the resource manager gives a cook what it asked for to where it takes
//! back what was made. A cook runs on the resource manager's own thread, one at a time, and nobody else has what it
//! makes before its query is finished.

use core::ffi::CStr;
use core::marker::PhantomData;
use core::sync::atomic::{AtomicU32, Ordering};

use animation::cook;
use animation::skeleton::{Cooked, Told};
use animation::spline::Spline;

use super::config::{ConfigEntries, ConfigValue};
use super::context::{Context, Reg};
use super::crc32;
use super::pose::PinnedClip;
use super::world::read;
use crate::raw::{self, site};

/// What a cook asked for, at the start of its callback.
pub(super) struct Asked<'t> {
    results: raw::QueriesResult,
    hook: PhantomData<&'t Context<'t>>,
}

/// A cook's own query, which is finished once.
pub(super) struct Query(raw::QueryResultForCook);

/// What a query is finished with.
pub(super) enum Outcome {
    /// A resource of the cook's own, how many bytes it takes and whose memory they are.
    Made {
        resource: Unmanaged,
        bytes: u32,
        memory: u32,
    },
    /// It is in the room the manager gave.
    Filled,
    Failed(Failure),
    /// No memory for so many bytes. The manager lets go of what nobody uses and asks the cook again.
    NoMemory(u32),
}

pub(super) enum Unmanaged {
    Skeleton(raw::Skeleton),
    ClipFile(raw::SplineClip),
    Scene(raw::ClipScene),
}

/// Why a file did not come, 0 for no reason, and whether who asked is told of it.
pub(super) struct Failure {
    error: u32,
    told: bool,
}

/// The error of a cook whose own files are not there.
pub(super) const NO_FILES: Failure = Failure { error: 11, told: true };

/// Another holder of a resource.
///
/// # Safety
/// The count of a live resource.
pub(super) unsafe fn hold(references: *mut u32) {
    // SAFETY: the caller's; every thread counts in it so.
    unsafe { AtomicU32::from_ptr(references) }.fetch_add(1, Ordering::AcqRel);
}

/// A reference of a config is let go, and the config with the last one.
///
/// # Safety
/// The reference is the caller's.
pub(super) unsafe fn release_config(config: raw::ConfigResource) {
    // SAFETY: the caller's; every thread counts in it so.
    unsafe {
        if AtomicU32::from_ptr(config.references()).fetch_sub(1, Ordering::AcqRel) == 1 {
            raw::engine_release_config(Some(config), config.references());
        }
    }
}

impl Unmanaged {
    /// # Safety
    /// The resource was made for this query, which is not finished.
    unsafe fn give(self, query: raw::QueryResultForCook, bytes: u32, memory: u32) {
        let memory = memory as usize as *mut _;
        // SAFETY: the caller's; the manager takes one reference, as an argument by value, and keeps another.
        unsafe {
            match self {
                Self::Skeleton(skeleton) => {
                    hold(skeleton.references());
                    raw::engine_set_skeleton_resource(Some(query), Some(skeleton), memory, bytes);
                }
                Self::ClipFile(clip) => {
                    hold(clip.references());
                    raw::engine_set_clip_file_resource(Some(query), Some(clip), memory, bytes);
                }
                Self::Scene(scene) => {
                    hold(scene.references());
                    raw::engine_set_scene_resource(Some(query), Some(scene), memory, bytes);
                }
            }
        }
    }
}

impl Query {
    /// What a cook does last (0x3AD07B..0x3AD093, 0x3AD1E0..0x3AD217).
    pub(super) fn finish(self, outcome: Outcome) {
        const FAILED: u32 = 1;
        const DONE: u32 = 3;
        const NO_MEMORY: u32 = 5;
        // SAFETY: the query waits for its cook, which owns it here and lets it go below.
        unsafe {
            let (result, told, error) = match outcome {
                Outcome::Made { resource, bytes, memory } => {
                    resource.give(self.0, bytes, memory);
                    (DONE, true, 0)
                }
                Outcome::Filled => (DONE, true, 0),
                // a failure with no reason is none to the game, and there is no resource then
                Outcome::Failed(Failure { error: 0, told }) => (DONE, told, 0),
                Outcome::Failed(Failure { error, told }) => (FAILED, told, error),
                Outcome::NoMemory(bytes) => {
                    self.0.short_of().write(raw::image::UNMANAGED_MEMORY);
                    self.0.short_by().write(bytes);
                    (NO_MEMORY, true, 0)
                }
            };
            raw::engine_finish_query(Some(self.0), result, u32::from(told), error);
        }
    }

    /// Whether who asked for this wants to hear that it failed.
    fn tells(&self) -> bool {
        // SAFETY: the query is live, and the request it is one of too, if there is one.
        unsafe { self.0.asked_with().is_none_or(|asked| read(asked.tells()) != 0) }
    }
}

/// The value of a config that a live result or resource holds.
///
/// # Safety
/// The config lives and is not changed as long as the value is used.
pub(super) unsafe fn root<'t>(config: raw::ConfigResource) -> ConfigValue<'t> {
    // SAFETY: the caller's; its loader relocated it.
    unsafe { ConfigValue::read(config.root().expect("a config's root")) }.expect("a config's root value")
}

impl<'t> Asked<'t> {
    /// # Safety
    /// What the resource manager calls a cook's callback with, at its start.
    pub(super) unsafe fn of(results: Option<raw::QueriesResult>, _hook: &'t Context<'_>) -> Self {
        Self { results: results.expect("the results of a request"), hook: PhantomData }
    }

    pub(super) fn query(&self) -> Query {
        // SAFETY: the results of a cook's request name the query the cook works for.
        Query(unsafe { self.results.cook_query() }.expect("a cook's own query"))
    }

    pub(super) fn succeeded(&self) -> bool {
        // SAFETY: the results are there until the callback is over.
        unsafe { read(self.results.succeeded()) == 1 }
    }

    /// The clips asked for, by their resources' addresses. The results hold them until the callback is over.
    pub(super) fn clips(&self) -> impl Iterator<Item = u32> {
        // SAFETY: as many results as requests, side by side; a clip is a managed resource.
        let (first, count) = unsafe { (self.results.loaded(), read(self.results.count()) as usize) };
        // SAFETY: as above.
        (0..count).map(move |at| unsafe { first.at(at).managed() }.expect("a clip that was found").address())
    }

    /// The config that was the only file asked for.
    fn config(&self) -> Option<ConfigValue<'t>> {
        // SAFETY: the results hold the config until the callback is over, and nothing changes it any more.
        self.succeeded().then(|| unsafe { root(self.results.results().config().expect("a config that was found")) })
    }
}

/// A clip's file as it was read, for whoever cooks it.
struct ClipFile(raw::SplineClip);

impl ClipFile {
    fn spline(&self) -> Spline<'_> {
        // SAFETY: the file follows the resource's head, as many bytes as `loaded` wrote down, and is only read.
        let file = unsafe {
            let first = self.0.address() as usize as *const u8;
            core::slice::from_raw_parts(first.add(raw::SplineClip::SIZE), read(self.0.file_bytes()) as usize)
        };
        Spline::read(file).expect("a clip's file")
    }

    /// Its bones' names, by their numbers.
    fn names(&self) -> ConfigEntries<'_> {
        // SAFETY: the file holds the config from `named` on.
        unsafe { root(self.0.names().expect("a clip's names")) }
            .table()
            .and_then(|table| table.required(c"bones_names"))
            .and_then(ConfigValue::entries)
            .expect("an array of bone names")
    }

    /// How large it will be when it is cooked.
    fn cooked_bytes(&self) -> usize {
        cook::size(self.spline())
    }

    fn cook(&self, out: &mut [u8]) {
        let names = self.names();
        let names = names.iter().map(|name| name.and_then(ConfigValue::text).expect("a bone's name").to_bytes());
        cook::cook(self.spline(), names, checksum, out);
    }
}

fn checksum(name: &[u8]) -> u32 {
    !crc32::update(!0, name)
}

/// A clip's file is in its memory, behind the room for the resource (0x3AAB90).
pub fn clip_file_loaded(ctx: &mut Context<'_>) {
    // SAFETY: at the entry: the query, and memory of so many bytes that only this cook has. Its head is made here.
    let (query, clip, bytes) = unsafe {
        let told = site::clip_file_loaded::arguments(ctx).expect("the arguments");
        let clip = raw::engine_make_clip_file(told.memory().cast()).expect("a clip in its memory");
        (Query(told.query().expect("the query of a clip")), clip, read(told.bytes()))
    };
    let head = raw::SplineClip::SIZE as u32;
    // SAFETY: a word of the head that nobody else uses.
    unsafe { clip.file_bytes().write(bytes.checked_sub(head).expect("room for a clip's head")) };
    // a file that is no clip stops the game here, where its name is still in the query
    ClipFile(clip).spline();
    query.finish(Outcome::Made { resource: Unmanaged::ClipFile(clip), bytes, memory: raw::image::MANAGED_MEMORY });
}

/// A clip's file and its bones' names are there: the file holds the names from now on (0x3AA6B0).
pub fn clip_file_named(ctx: &mut Context<'_>) {
    // SAFETY: at the entry: the results of the cook's request, and its query.
    let (asked, query) = unsafe {
        let told = site::clip_file_named::arguments(ctx).expect("the arguments");
        (Asked::of(told.results(), ctx), Query(told.query().expect("the query of a clip")))
    };
    // SAFETY: the request was for these two; the results are there until the callback is over.
    let [file, names] = unsafe { [0, 1].map(|at| asked.results.results().at(at)) };
    if !asked.succeeded() {
        // SAFETY: as above. The first that failed says why.
        let error = unsafe {
            let first = read(file.error()) != 0 || read(file.outcome()) == 1;
            read(if first { file } else { names }.error())
        };
        let told = query.tells();
        return query.finish(Outcome::Failed(Failure { error, told }));
    }
    // SAFETY: as above. The file is this cook's to change: who asks for a clip twice gets it with the same names.
    let clip = unsafe {
        let clip = file.clip().expect("a clip's file that was found");
        let names = names.config().expect("the names' config that was found");
        hold(names.references());
        let before = clip.names();
        clip.set_names(Some(names));
        if let Some(before) = before {
            release_config(before);
        }
        clip
    };
    query.finish(Outcome::Made {
        resource: Unmanaged::ClipFile(clip),
        bytes: raw::SplineClip::SIZE as u32,
        memory: raw::image::UNMANAGED_RESOURCE_ALLOCATOR,
    });
}

/// How much room the manager has to have for a cooked clip (0x3AACF0).
pub fn measure_clip(ctx: &mut Context<'_>) {
    // SAFETY: at the entry: the clip's file, held by the cook that asked for the cooked one.
    let file = unsafe { site::clip_cook_measure::arguments(ctx).and_then(|told| told.source()) };
    ctx.set_reg(Reg::Eax, ClipFile(file.expect("a clip's file")).cooked_bytes() as u32);
}

/// A clip is cooked into its room (0x3AAD00).
pub fn cook_clip(ctx: &mut Context<'_>) {
    // SAFETY: at the entry: the query, the clip's file, and the room with a reference to let go.
    let (query, file, mut room) = unsafe {
        let told = site::clip_cook_make::arguments(ctx).expect("the arguments");
        let file = ClipFile(told.source().expect("a clip's file"));
        (Query(told.query().expect("the query of a clip")), file, told.resource())
    };
    // SAFETY: the room is a live resource that nobody else has yet.
    let mut pinned = unsafe { PinnedClip::from_clip(room.expect("room for a clip")) };
    // SAFETY: as above.
    file.cook(unsafe { pinned.fresh() });
    query.finish(Outcome::Filled);
    drop(pinned);
    // SAFETY: the reference that came with the call, let go once.
    unsafe { raw::engine_managed_release((&raw mut room).cast()) };
}

/// A bone's table in a skeleton's config, by its key.
struct BoneTable<'t> {
    name: &'t CStr,
    table: ConfigValue<'t>,
}

impl<'t> BoneTable<'t> {
    /// The bones among the values of a table: those that are tables themselves.
    fn among<'e>(entries: Option<&'e ConfigEntries<'t>>) -> impl Iterator<Item = Self> + use<'e, 't> {
        entries.into_iter().flat_map(ConfigEntries::keyed).filter_map(|(key, value)| match value {
            Ok(table @ (ConfigValue::Table(_) | ConfigValue::Array(_))) => {
                Some(Self { name: key.expect("a bone's name"), table })
            }
            _ => None,
        })
    }
}

impl<'t> Told<'t> for BoneTable<'t> {
    fn name(&self) -> &'t [u8] {
        self.name.to_bytes()
    }

    fn parts(&self) -> Option<u32> {
        let ConfigValue::Table(table) = &self.table else { return None };
        let mask = table.get(c"mask").expect("a bone's table")?;
        Some(mask.integer().expect("a bone's mask is a whole number"))
    }

    fn children(&self) -> impl Iterator<Item = Self> {
        Self::among(self.table.as_entries())
    }
}

/// Puts a skeleton into memory of its own: its bones, and behind them their names in the order the config tells them.
fn lay(cooked: &Cooked<'_>) -> Outcome {
    let bones = cooked.bones();
    let names: usize = bones.iter().map(|bone| bone.name.len() + 1).sum();
    let records = bones.len() * raw::SkeletonBone::SIZE;
    let bytes = (raw::Skeleton::SIZE + records + names) as u32;
    // SAFETY: the allocator of unmanaged resources, as every cook asks it.
    let memory = unsafe {
        raw::engine_malloc(raw::image::UNMANAGED_ALLOCATOR as usize as *mut _, bytes, c"skeleton".as_ptr().cast())
    };
    if memory.is_null() {
        return Outcome::NoMemory(bytes);
    }
    // SAFETY: the room just taken holds a resource's head, the records and the names; the constructor writes the head.
    let (skeleton, first, mut name) = unsafe {
        let skeleton = raw::engine_make_skeleton(memory, bones.len() as u32).expect("a skeleton in its memory");
        let first = skeleton.bones();
        let table = memory.cast::<u8>().add(raw::Skeleton::SIZE);
        table.write_bytes(0, records + names);
        (skeleton, first, table.add(records))
    };
    for bone in cooked.as_told() {
        let text = bones[bone].name;
        // SAFETY: the names were counted with a zero after each, and the zeros are there.
        unsafe {
            name.copy_from_nonoverlapping(text.as_ptr(), text.len());
            first.at(bone).set_name(name);
            name = name.add(text.len() + 1);
        }
    }
    for (at, named) in bones.iter().enumerate() {
        let bone = &named.bone;
        // SAFETY: a record of the table above, and others of the same table that it points to.
        unsafe {
            let record = first.at(at);
            record.set_parent(named.parent.map(|parent| first.at(parent)));
            if !bone.children.is_empty() {
                record.set_children(Some(first.at(bone.children.start)));
                record.set_children_end(Some(first.at(bone.children.end)));
            }
            record.parts().write(bone.parts);
            record.track().write(bone.track);
            record.computed_layers().write(bone.computed_for.0);
        }
    }
    let memory = raw::image::UNMANAGED_RESOURCE_ALLOCATOR;
    Outcome::Made { resource: Unmanaged::Skeleton(skeleton), bytes, memory }
}

/// A skeleton of its config (0x3ACFB0).
pub fn make_skeleton(ctx: &mut Context<'_>) {
    // SAFETY: at the callback's start, whose only argument is the results of the cook's request.
    let asked = unsafe { Asked::of(site::skeleton_cook_make::arguments(ctx).and_then(|told| told.results()), ctx) };
    let made = asked.config().map_or(Outcome::Failed(NO_FILES), |config| {
        let mut roots = BoneTable::among(config.as_entries());
        let root = roots.next().expect("a skeleton's root bone");
        assert!(roots.next().is_none(), "a skeleton has one root bone");
        lay(&Cooked::new(&root, checksum))
    });
    asked.query().finish(made);
}
