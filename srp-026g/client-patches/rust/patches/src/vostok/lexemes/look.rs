//! Who looks at the clips that play (0x39EDE0): a dumper of the game's is told of each record of a tree, in the order
//! the records lie in, until it has enough. The jump asks so how far its sprint's step is, and a player who takes
//! something in hand which leg they stand on. The tree stays as it is.

use core::marker::PhantomData;

use animation::lexeme::Lexeme;
use animation::order::Identity;
use animation::{speed, weight};
use engine_math::GameTime;

use super::{Context, Node, PinnedClip, Tree, raw, read, site};

/// What every clip is called: the game has no names of them (0x39EFCE).
const NAME: &[u8] = b"<names are not serialized>";
/// How much of a name or a path is told (0x39EF8D, 0x39EFA9).
const ROOM: usize = 0x100;

pub fn look(ctx: &Context<'_>) {
    use site::lexemes_look as at;
    // SAFETY: at dump_animation_states' start: a live tree on its thread, and the asker's dumper, whose methods are the
    // game's own and are called as the game calls them.
    unsafe {
        let told = at::arguments(ctx).expect("lexemes: the arguments");
        let resolver = told.resolver().expect("lexemes: where a resolver is");
        // The one who asks, the player (0x2D78D5), has a tree with its clips.
        assert!(read(resolver.manager()) == 0, "lexemes: a tree a world brought is looked at");
        let tree = Tree::of(ctx, at::tree(ctx).expect("lexemes: a tree")).tree;
        let dumper = told.dumper().expect("lexemes: who looks");
        raw::engine_dumper_begin(Some(dumper), read(tree.actual_time()));
        for at in 0..read(tree.animation_count()) as usize {
            let record = tree.animations().expect("lexemes: a tree's records").at(at);
            let lexeme = Node(record.node().expect("lexemes: a record's lexeme"), PhantomData);
            if !tell(dumper, lexeme, record) {
                break;
            }
        }
        raw::engine_dumper_end(Some(dumper));
    }
}

/// Whether the dumper wants the next one.
///
/// # Safety
/// A lexeme of a live tree and its record, on the tree's thread; the dumper is the asker's.
unsafe fn tell(dumper: raw::AnimationStatesDumper, lexeme: Node<'_>, record: raw::AnimationState) -> bool {
    let node = lexeme.0;
    // SAFETY: the caller's. The clip is kept in its place, and held once more, for as long as the dumper has it
    // (0x39EE87, 0x39F0AF).
    unsafe {
        let playing = read(record.interval());
        let interval = lexeme.raw_interval(playing);
        let clip = interval.clip().expect("lexemes: the clip of an interval");
        let pinned = PinnedClip::from_clip(clip);
        PinnedClip::keep(clip);
        let mut held = Some(clip);

        let now = GameTime(read(dumper.now()));
        // its leader's speed, by how long the two take for the interval; without one it is 1 whoever leads (0x39F1C8)
        let leader = lexeme.driver().unwrap_or(lexeme);
        let (speed, speed_changes) = match leader.speed() {
            Some(leads) => {
                let (leads, changes) = speed::seen(leads, now);
                (read(interval.length()) / read(leader.raw_interval(playing).length()) * leads, changes)
            }
            None => (1.0, 0),
        };
        let (_, weight_changes) = weight::seen(lexeme, now);

        let mut info = raw::AnimationStateInfoStorage::zeroed();
        let info = info.handle();
        let name = info.name();
        info.name_start().write(name as usize as u32);
        info.name_end().write(text(name, NAME) as usize as u32);
        info.name_limit().write(name.add(ROOM) as usize as u32);
        info.unique_id().write(read(node.unique_id()));
        let driven = read(node.time_driver_object()) != 0 || read(node.time_driver_method()) != 0;
        info.is_driven().write(u8::from(driven));

        let mut made = raw::ResourcePathStorage::zeroed();
        let of_clip = raw::engine_resource_path(Some(clip), Some(made.handle())).expect("lexemes: a clip's path");
        let from = of_clip.text();
        let path = info.path();
        info.path_start().write(path as usize as u32);
        let end = if from.is_null() {
            path.write(0);
            path
        } else {
            let length = (0..ROOM).find(|&at| from.add(at).read() == 0).unwrap_or(ROOM);
            text(path, core::slice::from_raw_parts(from, length))
        };
        info.path_end().write(end as usize as u32);
        info.path_limit().write(path.add(ROOM) as usize as u32);

        info.animated_object().write(read(node.animated_object()));
        info.parts().write(read(node.parts()));
        info.group().write(read(node.group()) as u32);
        info.weight_group().write(read(node.weight_group()));
        info.layer().write(read(node.layer()));
        info.weight().write(read(record.weight()));
        info.speed().write(speed);
        info.clip_seconds().write(read(record.clip_seconds()));
        info.past().write(read(record.past()));
        let length = (0..lexeme.intervals()).fold(0.0, |all, at| read(lexeme.raw_interval(at).length()) + all);
        info.length().write(length);
        info.set_intervals(node.intervals());
        info.interval_count().write(read(node.interval_count()));
        info.interval().write(playing);
        info.seconds().write(read(record.seconds()));
        info.playback().write(read(node.playback()));
        info.speed_changes().write(speed_changes as u8);
        info.weight_changes().write(weight_changes as u8);
        info.moves_object().write(read(node.moves_object()));

        let more = raw::engine_dumper_state(Some(dumper), Some(info)) != 0;
        raw::engine_managed_release((&raw mut held).cast());
        drop(pinned);
        more
    }
}

/// A text into its room with its nought, and where it ends. One longer than the room ends one behind it, where what
/// follows the room is written next.
///
/// # Safety
/// `ROOM` bytes and one more are writable at `to`.
unsafe fn text(to: *mut u8, text: &[u8]) -> *mut u8 {
    let count = text.len().min(ROOM);
    // SAFETY: the caller's.
    unsafe {
        to.copy_from_nonoverlapping(text.as_ptr(), count);
        let end = to.add(count);
        end.write(0);
        end
    }
}
