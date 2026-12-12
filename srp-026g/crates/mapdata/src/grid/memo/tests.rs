use super::*;
use crate::grid::tests::two_rooms;

/// A folder of its own under the system's temporary folder.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("srp-memo-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn modes_parse() {
    assert_eq!(Mode::parse("off"), Ok(Mode::Off));
    assert_eq!(Mode::parse(""), Ok(Mode::Off));
    assert_eq!(Mode::parse("use"), Ok(Mode::Use));
    assert_eq!(Mode::parse("write-only"), Ok(Mode::WriteOnly));
    assert_eq!(Mode::parse("verify=0.02"), Ok(Mode::Verify { per_million: 20_000 }));
    assert_eq!(Mode::parse("verify=1"), Ok(Mode::Verify { per_million: 1_000_000 }));
    assert!(Mode::parse("verify=2").is_err());
    assert!(Mode::parse("on").is_err());
}

#[test]
fn a_segment_reads_back_and_a_damaged_one_is_left_out_whole() {
    let dir = scratch("segments");
    std::fs::create_dir_all(&dir).unwrap();
    let records = vec![(1u128, vec![1, 2, 3]), (u128::from_le_bytes(*b"END\0END\0END\0END\0"), vec![]), (7, vec![9; 40])];
    let path = dir.join("s.seg");
    let bytes = segment_bytes("s", 5, &records);
    std::fs::write(&path, &bytes).unwrap();
    assert_eq!(read_segment(&path, "s", 5).unwrap(), records);
    assert!(read_segment(&path, "t", 5).is_err(), "another site's");
    assert!(read_segment(&path, "s", 6).is_err(), "another result type's");
    for at in (0..bytes.len()).step_by(7).chain([bytes.len() - 1]) {
        let mut damaged = bytes.clone();
        damaged[at] ^= 0x41;
        std::fs::write(&path, &damaged).unwrap();
        assert!(read_segment(&path, "s", 5).is_err(), "byte {at}");
    }
    for cut in [bytes.len() / 2, bytes.len() - 1] {
        std::fs::write(&path, &bytes[..cut]).unwrap();
        assert!(read_segment(&path, "s", 5).is_err(), "cut at {cut}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_site_opens_its_own_segments_and_not_a_longer_named_site_s() {
    assert!(segment_of("gap.clip.18ee91b448a2925c-257586.seg", "gap.clip"));
    assert!(!segment_of("gap.clip.fast.18ee91b95c6a58b6-257586.seg", "gap.clip"));
    assert!(segment_of("gap.clip.fast.18ee91b95c6a58b6-257586.seg", "gap.clip.fast"));
    assert!(!segment_of("gap.clipped.1-2.seg", "gap.clip"));
    assert!(!segment_of(".part-gap.clip.1-2.seg", "gap.clip"));
    assert!(!segment_of("gap.clip.1-2.seg.tmp", "gap.clip"));

    let dir = scratch("longer-site");
    let memo = Memo::new(Mode::Use, dir.clone(), 42);
    memo.write("s", 5, &[(1, vec![1])]).unwrap();
    memo.write("s.fast", 5, &[(2, vec![2, 2])]).unwrap();
    let mut stats = SiteStats::default();
    let entries = memo.load("s", 5, &mut stats);
    assert_eq!((entries.len(), stats.loaded, stats.segments_refused), (1, 1, 0));
    assert_eq!(entries.get(&1), Some(&vec![vec![1]]));
    let mut fast = SiteStats::default();
    let entries = memo.load("s.fast", 5, &mut fast);
    assert_eq!((entries.len(), fast.loaded, fast.segments_refused), (1, 1, 0));
    assert_eq!(entries.get(&2), Some(&vec![vec![2, 2]]));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn stable_ids_name_each_floor_both_ways() {
    let grid = two_rooms().memo_unpacked();
    let ids = StableIds::of(&grid).expect("one floor a height in a cell");
    for a in (0..grid.len() as NodeId).step_by(13) {
        assert_eq!(ids.node(ids.id(a)), Some(a));
    }
    assert_eq!(ids.node(StableId { cell: u32::MAX, height: 0 }), None);
}

/// The test job's result: the floor `step` floors on, if the grid has it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Next(Option<NodeId>);

/// [incremental grids] The tests' items are floors with no world to query.
impl super::Placed for NodeId {
    fn bound(&self) -> Option<crate::controller::query_bound::WorldBox> {
        None
    }
}

impl MemoCodec for Next {
    const TAG: u32 = 0x7e57;
    fn encode(&self, out: &mut Codec<'_>) {
        match self.0 {
            None => out.put_u8(0),
            Some(n) => {
                out.put_u8(1);
                out.put_node(n);
            }
        }
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        match input.u8()? {
            0 => Some(Next(None)),
            1 => Some(Next(Some(input.node()?))),
            _ => None,
        }
    }
}

crate::memo_ctx! {
    struct Ctx { step: u32, floors: u32 }
}

fn job(ctx: &Ctx, &a: &NodeId) -> Next {
    let b = a + ctx.step;
    Next((b < ctx.floors).then_some(b))
}

/// The item's stable id: enough for this job, whose answer depends on the item and the context only.
fn key(_: &Ctx, ids: &StableIds, &a: &NodeId) -> u128 {
    let mut d = Digest128::default();
    ids.id(a).feed(&mut d);
    d.finish()
}

const SITE: Site = Site { id: "test.next", source: 1 };

fn run(memo: &mut Memo, grid: &WalkGrid, ctx: &Ctx) -> Vec<Next> {
    let items: Vec<NodeId> = (0..grid.len() as NodeId).collect();
    memo.run(SITE, grid, ctx, &items, key, job)
}

#[test]
fn a_warm_memo_gives_the_cold_build_s_results() {
    let grid = two_rooms().memo_unpacked();
    let dir = scratch("warm");
    let ctx = Ctx { step: 3, floors: grid.len() as u32 };
    let reference: Vec<Next> = (0..grid.len() as NodeId).map(|a| job(&ctx, &a)).collect();
    let n = grid.len();

    let mut cold = Memo::new(Mode::Use, dir.clone(), 42);
    assert_eq!(run(&mut cold, &grid, &ctx), reference);
    assert_eq!((cold.stats[0].hits, cold.stats[0].misses, cold.stats[0].written), (0, n, n));

    let mut warm = Memo::new(Mode::Use, dir.clone(), 42);
    assert_eq!(run(&mut warm, &grid, &ctx), reference);
    assert_eq!((warm.stats[0].hits, warm.stats[0].misses, warm.stats[0].written), (n, 0, 0));
    assert!(warm.table().contains("site test.next"), "{}", warm.table());

    let mut verify = Memo::new(Mode::Verify { per_million: 1_000_000 }, dir.clone(), 42);
    assert_eq!(run(&mut verify, &grid, &ctx), reference);
    assert_eq!((verify.stats[0].hits, verify.stats[0].verified), (n, n));

    // Another context, other global inputs: other keys, all misses.
    let mut other = Memo::new(Mode::Use, dir.clone(), 42);
    let ctx5 = Ctx { step: 5, floors: grid.len() as u32 };
    run(&mut other, &grid, &ctx5);
    assert_eq!(other.stats[0].misses, n);
    let mut global = Memo::new(Mode::Use, dir.clone(), 43);
    run(&mut global, &grid, &ctx);
    assert_eq!(global.stats[0].misses, n);

    // Write-only runs everything; off is `parallel` itself and writes nothing.
    let mut write_only = Memo::new(Mode::WriteOnly, dir.clone(), 42);
    assert_eq!(run(&mut write_only, &grid, &ctx), reference);
    assert_eq!(write_only.stats[0].misses, n);
    let mut off = Memo::new(Mode::Off, scratch("off"), 42);
    assert_eq!(run(&mut off, &grid, &ctx), reference);
    assert!(!scratch("off").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_stored_floor_the_grid_does_not_have_is_an_error_and_a_miss() {
    // Under-keyed on purpose: the key leaves out where the floors are, so a grid with fewer floors finds results naming floors
    // it does not have.
    let grid = two_rooms().memo_unpacked();
    let dir = scratch("errors");
    let ctx = Ctx { step: 0, floors: u32::MAX };
    let items: Vec<NodeId> = (0..grid.len() as NodeId).collect();
    fn by_index(_: &Ctx, _: &StableIds, &a: &NodeId) -> u128 {
        u128::from(a)
    }
    let mut memo = Memo::new(Mode::Use, dir.clone(), 1);
    memo.run(SITE, &grid, &ctx, &items, by_index, job);
    // The same indices on a grid whose floors are elsewhere (moved up by a centimetre).
    let mut moved = two_rooms().memo_unpacked();
    moved.height.raw_mut().iter_mut().for_each(|h| *h += 0.01);
    let mut memo = Memo::new(Mode::Use, dir.clone(), 1);
    let out = memo.run(SITE, &moved, &ctx, &items, by_index, job);
    assert_eq!(out, items.iter().map(|&a| Next(Some(a))).collect::<Vec<_>>(), "the misses ran");
    assert_eq!((memo.stats[0].hits, memo.stats[0].errors), (0, items.len()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[should_panic(expected = "VERIFY FAILED at site test.next")]
fn verify_stops_at_a_stored_result_the_job_does_not_give() {
    let grid = two_rooms().memo_unpacked();
    let dir = scratch("verify");
    let items: Vec<NodeId> = (0..grid.len() as NodeId).collect();
    // A key that leaves out the context: a context change finds the old results.
    fn no_ctx(_: &Ctx, ids: &StableIds, &a: &NodeId) -> u128 {
        let mut d = Digest128::default();
        ids.id(a).feed(&mut d);
        d.finish()
    }
    let ctx = Ctx { step: 1, floors: grid.len() as u32 };
    Memo::new(Mode::Use, dir.clone(), 1).run(SITE, &grid, &ctx, &items, no_ctx, job);
    // The same keys, another answer: a job reading an input its key misses is what verify catches.
    fn other_job(_: &Ctx, &a: &NodeId) -> Next {
        Next(Some(a))
    }
    Memo::new(Mode::Verify { per_million: 1_000_000 }, dir, 1).run(SITE, &grid, &ctx, &items, no_ctx, other_job);
}

#[test]
fn a_context_field_is_in_the_key() {
    let a = Ctx { step: 1, floors: 2 };
    let b = Ctx { step: 2, floors: 1 };
    let digest = |c: &Ctx| {
        let mut d = Digest128::default();
        MemoCtx::feed(c, &mut d);
        d.finish()
    };
    assert_ne!(digest(&a), digest(&b));
    assert_eq!(digest(&a), digest(&Ctx { step: 1, floors: 2 }));
}

#[test]
fn every_body_field_is_in_a_memo_key() {
    let digest = |b: &crate::Body| {
        let mut d = Digest128::default();
        b.feed(&mut d);
        d.finish()
    };
    let base = crate::Body::default();
    let mut cap = base;
    cap.fastest_walk_cap *= 1.1;
    assert_ne!(digest(&base), digest(&cap), "the game data's fastest walk cap");
    let mut steps = base;
    steps.capsule_steps = !steps.capsule_steps;
    assert_ne!(digest(&base), digest(&steps));
    assert_eq!(digest(&base), digest(&crate::Body::default()));
}

crate::memo_ctx! {
    struct FloorCtx<'a> { step: u32, floors: u32 } through { grid: &'a WalkGrid }
}

/// [read-set keys] A job that reads two floors' heights: its item's and the one `step` floors on (when the grid has it), and
/// answers that one when it is not lower.
fn floor_job(ctx: &FloorCtx<'_>, &a: &NodeId) -> Next {
    let b = a + ctx.step;
    Next((b < ctx.floors && ctx.grid.height[b as usize] >= ctx.grid.height[a as usize]).then_some(b))
}

fn floor_key(_: &FloorCtx<'_>, ids: &StableIds, &a: &NodeId) -> u128 {
    let mut d = Digest128::default();
    ids.id(a).feed(&mut d);
    d.finish()
}

/// [read-set keys] The cells a [`floor_job`] reads on `grid`.
fn floor_job_cells(grid: &WalkGrid, step: u32, a: NodeId) -> Vec<u32> {
    let cell_of = grid.cell_of.raw();
    let mut cells = vec![cell_of[a as usize]];
    if let Some(&c) = cell_of.get((a + step) as usize) {
        cells.push(c);
    }
    cells
}

#[test]
fn a_job_misses_only_where_a_cell_it_read_changed() {
    let grid = two_rooms().memo_unpacked();
    let n = grid.len();
    let dir = scratch("read-cells");
    let step = 7;
    let items: Vec<NodeId> = (0..n as NodeId).collect();
    let ctx = FloorCtx { step, floors: n as u32, grid: &grid };
    let reference: Vec<Next> = items.iter().map(|a| floor_job(&ctx, a)).collect();
    let mut fill = Memo::new(Mode::Use, dir.clone(), 9);
    assert_eq!(fill.run(SITE, &grid, &ctx, &items, floor_key, floor_job), reference);
    assert_eq!((fill.stats[0].misses, fill.stats[0].written), (n, n));
    // One floor raised: only the jobs that read a floor of its cell miss, and every answer is the full build's.
    let changed = n / 3;
    let mut moved = two_rooms().memo_unpacked();
    moved.height.raw_mut()[changed] += 0.25;
    let cell = moved.cell_of.raw()[changed];
    let ctx_moved = FloorCtx { step, floors: n as u32, grid: &moved };
    let full: Vec<Next> = items.iter().map(|a| floor_job(&ctx_moved, a)).collect();
    let mut warm = Memo::new(Mode::Verify { per_million: 1_000_000 }, dir.clone(), 9);
    assert_eq!(warm.run(SITE, &moved, &ctx_moved, &items, floor_key, floor_job), full);
    let read_it = items.iter().filter(|&&a| floor_job_cells(&moved, step, a).contains(&cell)).count();
    let s = &warm.stats[0];
    assert!(read_it > 1, "the changed floor is read by more than its own job");
    assert_eq!((s.misses, s.hits, s.verified, s.errors), (read_it, n - read_it, n - read_it, 0), "{s:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// [read-set keys] A job that reads a floor table whole.
fn whole_table_job(ctx: &FloorCtx<'_>, _: &NodeId) -> Next {
    Next(Some(ctx.grid.len() as NodeId))
}

#[test]
#[should_panic]
fn a_job_reading_a_floor_table_whole_is_refused() {
    let grid = two_rooms().memo_unpacked();
    let ctx = FloorCtx { step: 1, floors: 1, grid: &grid };
    Memo::new(Mode::WriteOnly, scratch("whole"), 9).run(SITE, &grid, &ctx, &[0], floor_key, whole_table_job);
}

#[test]
fn a_read_set_reads_back_and_holds_only_on_its_floors() {
    let grid = two_rooms().memo_unpacked();
    let states: Vec<u128> = (0..grid.nx * grid.nz).map(|c| cell_state(&grid, c)).collect();
    let cell_of = grid.cell_of.raw().to_vec();
    // Floors of three cells, two of them next to each other, read in any order and more than once.
    // The first floor with a floor in the next cell (the exact erosion leaves the very first one none).
    let (a, next) = (0..grid.len())
        .find_map(|f| (0..grid.len()).find(|&g| cell_of[g] == cell_of[f] + 1).map(|g| (f, g)))
        .expect("a floor in the next cell");
    let b = grid.len() - 1;
    let reads = super::super::readset::Reads { nodes: vec![b as u32, a as u32, next as u32, a as u32], cells: vec![] };
    let read = ReadSet::of(&grid, &states, None, &reads, None);
    assert_eq!(read.runs.len(), 2, "{:?}", read.runs);
    assert_eq!(read.runs[0], (cell_of[a], 2));
    let ids = StableIds::of(&grid).unwrap();
    let mut w = Codec::writer(&ids);
    read.encode(&mut w);
    let mut input = Codec::reader(&ids, &w.bytes);
    assert_eq!(ReadSet::decode(&mut input), Some(read.clone()));
    assert!(input.done());
    assert!(read.holds(&states, None));
    let mut changed = states.clone();
    changed[cell_of[b] as usize] ^= 1;
    assert!(!read.holds(&changed, None), "a floor of a cell read changed");
    let mut elsewhere = states.clone();
    let far = (0..states.len()).find(|&c| !read.runs.iter().any(|&(f, n)| (f..f + n).contains(&(c as u32)))).unwrap();
    elsewhere[far] ^= 1;
    assert!(read.holds(&elsewhere, None), "a cell not read changed");
}

/// [incremental grids] A site run on a grid whose packed tables hold something (a built grid) reads and stores nothing: such a
/// table is made from the whole map's geometry, which no key holds (each job's window holds the geometry in its box only).
#[test]
fn a_site_on_a_grid_with_a_packed_table_filled_runs_with_the_memo_off() {
    let built = two_rooms();
    let table = built.memo_packed_filled().expect("a built grid fills a packed table");
    let dir = scratch("packed");
    let ctx = Ctx { step: 3, floors: built.len() as u32 };
    let reference: Vec<Next> = (0..built.len() as NodeId).map(|a| job(&ctx, &a)).collect();
    let n = built.len();
    // The same floors unpacked fill the memo; on the built grid every job runs again, none is read or written.
    let mut fill = Memo::new(Mode::Use, dir.clone(), 42);
    assert_eq!(run(&mut fill, &two_rooms().memo_unpacked(), &ctx), reference);
    assert_eq!((fill.stats[0].off, fill.stats[0].written), (None, n));
    for mode in [Mode::Use, Mode::WriteOnly, Mode::Verify { per_million: 1_000_000 }] {
        let mut memo = Memo::new(mode, dir.clone(), 42);
        assert_eq!(run(&mut memo, &built, &ctx), reference, "{mode:?}");
        let s = &memo.stats[0];
        assert_eq!(s.off, Some(Off::PackedFilled(table)), "{mode:?}: {s:?}");
        assert_eq!((s.hits, s.misses, s.written, s.loaded, s.verified), (0, n, 0, 0, 0), "{mode:?}: {s:?}");
        assert!(memo.table().contains(&format!("OFF (packed table {table} filled")), "{}", memo.table());
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// [tie-safe] A job's counts of the tie rule's plays come back with its stored result: a build that takes the result counts
/// what the build that ran the job counted, and a build that runs it again to verify counts it once.
#[test]
fn a_taken_job_gives_its_tie_counts_again() {
    use crate::controller::ties;
    fn tied_job(ctx: &Ctx, &a: &NodeId) -> Next {
        // Every third floor's job settles a play the orders differ on; the rule makes another answer of every other one.
        if a % 3 == 0 {
            ties::note_kept(ties::Site::HeldKept, a % 2 == 0);
        }
        job(ctx, &a)
    }
    let grid = two_rooms().memo_unpacked();
    let dir = scratch("tally");
    let ctx = Ctx { step: 3, floors: grid.len() as u32 };
    let items: Vec<NodeId> = (0..grid.len() as NodeId).collect();
    let built = |mode: Mode| {
        let _ = ties::take_counts();
        let mut memo = Memo::new(mode, dir.clone(), 42);
        memo.run(SITE, &grid, &ctx, &items, key, tied_job);
        (ties::take_counts(), memo.stats[0].hits)
    };
    let (cold, _) = built(Mode::Use);
    let rows = ties::named(cold);
    assert!(rows.iter().any(|&(_, plays, again, decided)| plays > 0 && again > 0 && decided > 0), "the jobs count plays: {rows:?}");
    let (warm, hits) = built(Mode::Use);
    assert_eq!(hits, items.len(), "every job taken");
    assert_eq!(warm, cold, "a build that takes every job counts as the build that ran them");
    let (verified, hits) = built(Mode::Verify { per_million: 1_000_000 });
    assert_eq!(hits, items.len());
    assert_eq!(verified, cold, "a job taken and run again is counted once");
    let _ = std::fs::remove_dir_all(dir);
}
