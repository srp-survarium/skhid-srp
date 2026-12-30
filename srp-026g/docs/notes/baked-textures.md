# Baked camouflage and decal textures

Players reported short freezes in matches at a steady ~100 fps (2026-10-25, revision 33). Exe patch 70
fixes them; the RE is in `client_patch.md` section 3.57.

## The cause

- **Stock: every game baked everything again.** `game::game` (0x1E9455) and `game::exit` (0x1EC832)
  delete `Documents\Survarium\streamed_textures` (0x1E8DA0: SHFileOperationA, FO_DELETE). The baker's
  list of saved textures exists only in memory. So the first time a game sees an item with camouflage
  or decals, it bakes that item's textures on the spot (d, n, f and s for each surface: about
  5–20 ms each, plus the CRC and the save). In a match that happens when a player joins or enters with
  a kit nobody in this game has seen yet.
- **Stock: one texture baked once per player object.** A texture goes into the list only when its bake
  is done (process_compression 0x12EC40). Every query that arrives before then bakes the same texture
  again. A player has one player object for each kit (three since #148), and their kits often share
  items. Each burst therefore baked each texture 2–3 times: 15:06:54, 18 bakes for 6 files; the whole
  first match, 115 bakes for 62 files (the owner's log, 2026-10-25).
- **Everyone at once.** Every game builds a joining player's objects at the same tick, so every game
  bakes or loads the same textures in the same frame. The freeze is the same moment for everyone,
  including in the countdown when players come in (the owner's log: 15:27:23.62, one player's
  armour loaded three times and his four painted weapons, ~300 ms, 1.3 s before the start).
- **Revision 32 made it worse for new players** (#400, server only): a new account has three kits
  wearing the same seven items, so a newcomer who joins costs three times the same bakes. The delete
  and the per-object bakes are stock. Our weapon camouflage and decals (patches 44, 47) bake up to
  20 textures for each painted weapon (5 surfaces × d, n, f, s; with a camouflage and no decal,
  d and s only since 2026-11-11, 10) the first time it is seen. They are
  not new in revision 32.
- **Not the cause:** "cook of '' [class 107] failed" is the fresnel query of a surface that has no
  fresnel layer (and, since 2026-11-11, a painted weapon's normal query: the weapon keeps its own). "new id = N" is a texture loaded from the folder (a cache hit), not a bake.
  remove_unwanted_files deletes only past 1 GiB, or past 350/50 MB when the disk has less than 50 MB
  free (3 GiB and 50 MB since 2026-11-12, "The folder's size" below).

## The rules (patch 70)

- The folder is kept from game to game, and from release to release. It is deleted (the stock delete)
  only when its stamp `srp_baked_textures.txt` ("Skhid baked textures, format F, inputs H") names
  another bake format or other game data, or when it has no stamp:
  - **The format** (`BAKE_FORMAT`, 2 since 2026-11-11: a weapon's bake without the camouflage's
    weave, `weapon-camo.md`; 1 was revision 54's) is what the bake code makes. A change of that code that makes
    other bytes bumps it (every player bakes once more). The test `the_bake_code_is_this_format`
    fails at any change of the files it names (patch 121's bake, `vostok::baker`, the weapons'
    camouflage and decals) until its hash is set again, so each such change is weighed. An exe patch
    of the baker's own code needs the same.
  - **The game data** (`inputs`, 16 hex digits) is a fingerprint of what a bake reads that its file
    name does not say. The name says what differs from item to item (the model and surface, the
    camouflage, the decals' values); the rest is the same for every bake of one game data: the
    models, material instances, textures, shaders and the camouflage and decal items
    (`gameplay/items/upgrades`). `resources.db` never changes; each `resources.db.patch_<n>` is
    released once and never changed. So at the start every patch's file table is read (not its
    files) and the fingerprint folds, for each patch with a file in those folders, its number and
    those files (path, size and the table's CRC). A patch of Flash movies, item stats, maps or sounds
    leaves it as it was. Of the patches 24 to 54, 14 changed it (27, 28, 30, 31, 38-41, 43-45, 49,
    51, 54) and 17 releases would have kept the folder.
  - A table this walk does not follow (anything `resources-db` refuses, a hard link) is hashed whole,
    and a patch that cannot be read counts as one: either only deletes the folder too often. With no
    `resources.db` where the game mounts it from (`..\..\` of its working folder) nothing is known:
    deleted and not stamped.
  - Revision 54's stamp ("Skhid baked textures, revision 54", before formats) was format 1's and
    was kept while the format was 1; since format 2 it is no stamp, and its folder is deleted.
  - `srp_patches.log` gets a line at the start: kept or deleted, and the stamp.
- At the start, every whole DDS file in the folder goes back into the baker's list. A file cut short
  is deleted. So are the files past 3 GiB less 128 MiB (room for the game's own bakes before the
  trim lets any go). Until 2026-11-14 also those past 3584 records; until 2026-11-12: 512 files and 896 MB
  under the stock 1 GiB; until 2026-11-09 512 MB, which deleted half of a 20-player match's folder,
  0.9-1 GB in ~500 files, at every start: the next game baked ~400 textures again, fps-measure
  `r54-warm`, 398 bakes against the cold run's 831.
- **The folder's size: 3 GiB** (2026-11-12). Stock keeps 1 GiB, about one 20-player match's bakes, so
  a game with its folder kept still baked: the owner's game of 2026-11-12 (revision 56, 28 minutes,
  one lobby visit and three matches) baked 415 textures, loaded 300 from the folder and deleted 295
  files, some baked minutes before; players reported the microfreezes of those bakes. Now:
  - the baker's list has no limit of its own: a full list moves into pages of the patch's own twice
    its room (1024, 2048, 4096, ...), each record copied with its path's pointers into its new self;
    the storage it leaves is kept, so a record the game read before stays readable. Stock it is 1024
    records inside the baker and push_back's assertion past them stops the game: a long session
    reached them with 418 MB of files (the crash of 2026-11-14, revision 58: 1024 records of 11 KB to
    1.4 MB, 350 KB the middle one). 3 GiB of such files are some 9000 records, 2.6 MB of pages;
  - after each bake the oldest records with no load under way go, each with its file, while the
    list's files are over 3 GiB (a full list whose pages cannot be had lets its oldest go instead)
    (the game's remove_unwanted_files, whole in
    Rust: its own walk skipped every other record and, past half the list, read records no longer
    there). With less than 50 MB free on the folder's drive: down to 50 MB, the game's rule;
  - `srp_patches.log`, at most a line a second: "bake_cache: the oldest baked textures let go: N;
    the folder holds M MB in K files, at most 3072 MB".
  Disk space only: the start lists the files' names and sizes and reads each one's 128-byte header;
  the textures held in memory are as before (256, 256 MB).
- A kept file's record has CRC 0. Its first load is used and takes the CRC it read; after that, stock
  rules apply.
- While a texture's bake or load is under way, another query for the same texture (same file name)
  starts no bake and no load: it waits and gets the same texture when it is made. At most 16 queries
  wait on one; the 17th bakes as stock does.
- If the bake or load ends any other way (an error, a requery, the texture not where it was expected),
  the waiting queries are made again, as if they had just arrived.
- A bake or load still listed after 10 s (none is known that never ends) is taken over by the next query
  for its texture, along with its waiting queries.
- A texture loaded from the folder is held for the game: the next query for it (a respawn, a kit
  change, a rejoin) gets it at once, with no file read, no CRC and no new texture. The owner's log,
  15:40:43, 15:40:57 and 15:43:59: one player's armour was read from disk again at each respawn. At most
  256 textures and 256 MB of their files are held; the least recently used is let go first. A baked
  texture is held from its first load.
- The CRC-32 the game runs over every baked or loaded file (0x42050, a byte a step; also the texture
  streamer's check of an archive mip, texture_mip_cook::on_dds_body_ready 0x3DD4A0, when the mip's
  descriptor asks for it, +13Dh) is the same value computed faster. On the owner's game it was most
  of a bake burst's stall (16:37:47, 0.4 s), and still 20-35 ms of render-thread CPU at a time in the
  2026-11-09 profile with the sliced step. Where the processor has carry-less multiplies (PCLMULQDQ:
  Intel since 2010, AMD since 2011; CPUID asked once) 64 bytes a step are folded (Intel's 2009 method,
  the constants of crc32fast): 0.48 instructions a byte in Unicorn against 3.25 sliced and 11 stock;
  12.5 GB/s against 2.3 sliced and 0.5 stock on a Ryzen 5900X (i686 build). Without them, and below
  128 bytes, eight bytes a step through tables as before.
- Textures only: nothing a match computes changes. Games with and without the patch play together.

## Bakes off the GPU's clock (patch 121)

A player's report (2026-11-05): with `streamed_textures` emptied, every player joining a room or a
match makes a hitch while their items bake. A RAM disk does not help: the save was already
asynchronous, the cost is the GPU work the game waited for.

- **Stock, the game's thread waits for the GPU at every readback** (`client_patch.md` 3.57, "The
  bake's GPU round trips"). A texture goes GPU -> CPU -> GPU -> CPU -> GPU: the 2048x2048 target is
  read back (16 MB, blocking), uploaded again as the compressor's level 0, and each of its 10
  compressed levels is read back, blocking each time. Diffuse bake ~15 ms against ~3 ms for the normal
  and smoothness bakes of the same size, right after it: LIKELY the frames still queued, waited for.
- **The first version gave nothing** (measured 2026-11-08: 19 bots in recorded live players' gear and
  one headless game, live content, `streamed_textures` empty; ~800 bakes in the match load, 9-12 s).
  Frames over 100 ms: 7.7 s on main, 7.2 s with it; the longest ~1.3 s in both. It had 8 bakes on the
  GPU and 8 queued, and past them the stock bake: at least 474 of 768 bakes took the stock bake, which
  then waited behind the GPU work. It finished 2 done bakes a dispatch (~36 a second at 18 fps). The
  game also ran out of its 512 MB managed resources arena or its 8 MB resources helper arena now and
  then in that load ("not enough memory"), so what a burst holds matters.
- **The second version crashed in a burst** (the same load, 2026-11-09): it put off a bake with no place
  before its draw and made its query again once a place was free (finish_query's requery). Every
  requery made the query again (translate_query and its texture queries), and in the burst their
  allocations piled up: "a bake postponed: the GPU's places are taken; postponed now 1; 38 more
  postponed since the last line", and 62 bakes later "out of memory in arena 'resources helper
  allocator'" (8 MB, 93.5% used). Main got through the same load. That design is gone: nothing is put
  off, nothing is asked again.
- A bake is issued in the frame it is asked for, and nothing waits:
  - level 0 is a GPU copy of the target (the same R8G8B8A8_UNORM texels): no readback, no upload;
  - the levels are drawn, compressed and copied to stagings, the last copy flushed, none mapped;
  - process_compression ends with its query not finished; patch 70's waiting queries go on waiting;
  - no DDS memory is held while the GPU has the bake: the DDS is allocated (MT) when it is read back.
- At most 8 bakes are on the GPU (their stagings, up to 5.6 MB each). **With all 8 taken, the oldest is
  completed on the spot** when the next bake is issued: read back (waiting only if the GPU has not
  done it yet; it usually has, 8 bakes later) and its tail run, and the new bake takes its place. So a
  bake never waits for a place, never takes the stock bake for want of one, and is never asked for
  again; a burst is throttled by the oldest bakes completing. A line a second goes to `srp_patches.log`
  ("the GPU's 8 places taken: the oldest completed for a new bake (read back waiting / the GPU had done
  it, ms N)"), with the count of the others in between.
- The immediate context is one thread's: the places are the thread's that issued the first of them,
  until all are free. A bake of another thread meanwhile takes the stock bake (logged, a line a
  second), as main does; that thread's dispatches never touch the places' bakes.
- The resource system's "postponed" (result 2) is no "later" for this query: finish_query stores it
  and the query ends there, unanswered (0xF0F59, 0x109BD0, 0x103140); nothing asks again. Requery
  (4) asks again, from translate_query on, and its allocations are what ran out in a burst. An
  unfinished query held by the cook is what "postponed" means in the engine (0.10b: a cook that
  finishes later): that is what a bake on the GPU is.
- Each resources dispatch on the bakes' thread asks the oldest bake's last staging without waiting
  (map2D's no-wait byte, as the occlusion manager polls). Once the GPU has done it, the DDS is
  allocated, the levels are copied into it and the game's own tail completes the bake: the texture,
  the slot, patch 70's sharing, the save, the record, the query, the "camouflage/decal cook" line.
  The line's "bake" is [esp+40h] + argument 10 at 0x12F4E4 (ESP S-24h there): the ms process_
  compression ran until the bake was issued (resume writes it at +40h) and render_bake's. It holds no
  GPU wait: a bake 3 s on the GPU logs 3.5 ms in Unicorn (1 ms issue, 2.5 ms draw), as stock's sum.
  In the 2026-11-09 runs it read 0.3-1 s for fresh bakes and up to 65 s, so that time went by in the
  issue or in the draw; which one, and why, is not known. An issue (with its draw) of 250 ms or
  more is logged now, a line a second: "issued in N ms after a draw of M ms". Its "compress" is
  the ms of the readback.
- **A frame's budget, on the thread that ticks frames:** done bakes are completed while the frame's
  1.5 ms last (each makes its texture from its DDS, runs its CRC, saves it; a frame's first pass
  completes one). The time of a bake completed for its place counts in it too. The rest wait in their
  places for the next frames, oldest first; a done bake behind one the GPU has not done waits for it.
  A frame is engine_world::tick (once a frame, the main loop's); a dispatch with no tick for 100 ms
  (apc's wait loops) starts a new budget.
- **The bakes are not the frame thread's** (measured 2026-11-09, the third version: 19 bots, ~800
  bakes). No pass ever saw a bake for minutes: not one "the GPU had it 1 s" line, bakes completed
  only for a new bake's place or at the end of a burst's dispatch, and the last 8 of a burst stayed
  on the GPU until the next burst, up to ~65 s (gear without its camouflage meanwhile). The main
  thread dispatches three times a frame (engine_world::tick 0x13CE0, 0x13D0E, 0x13D1F through
  0xE5AB0) and the cooker thread at least every 300 ms (0x1BEA0, 0x103398), so the bakes' thread
  is neither: it dispatches only while its callbacks come. Which thread it is, is not read from the
  code yet (the baker's translate thread is the one its static constructor ran on, 0x12CD1B), and
  `srp_patches.log` now names it. So: a dispatch of a thread that does not tick frames (or any,
  before the first frame) completes all of its bakes before it ends, waiting for the GPU where it
  has not done them; that thread may not dispatch again for minutes. The pipelining within a burst
  stays (8 on the GPU, the oldest completed for a new one); only the last of a dispatch's bakes are
  waited for. Lines, one a second with the count between: "thread X ticks no frames (the frame
  thread Y): its N bakes completed at its dispatch's end, M read back waiting", and, on the frame
  thread, "the GPU's bakes are thread X's, not the frame thread Y's".
- A bake the GPU has had 1 s is read back waiting, and a line goes to `srp_patches.log`.
- The model instance a bake is for is held until the bake ends: a player who leaves meanwhile only
  delays its release. Patch 70's owner row of its path ends with it (at most 8 bakes later, or 1 s).
- The save takes the DDS the bake owns, MT memory, with no copy. The stock save copied the whole DDS
  into MT (a 5.6 MB copy ran MT out, 2026-10-28). The descriptor frees it when ~query_result destroys
  it (0xF1135 calls ~save_descriptor 0x10A050, which mt_frees its +0 when +8 is set), after the device
  manager wrote it; the device manager's queue is the load's reads'. With no MT memory for the DDS,
  the bake fails, as a bake that fails does (patch 70 makes its waiters again). With no memory for
  the descriptor, the texture is used and not saved (the stock save would write through 0).
- **The saves not written yet are bounded** (measured 2026-11-09, 712dc41e5 with -rh_allocator=32
  -render_allocator=320: 458 bakes in 11 s, 774 MB of DDS, then MT ("global multithreaded") at
  99.3%, an assertion and a crash; stock in the same load did 768 bakes, 1229 MB, and lived). A
  bake's per-save MT is the same as stock's, so the difference is how many saves wait at once. At most
  64 bakes' saves, 128 MB, are pending (`save.freed` 0x10A050 takes each off when its descriptor
  goes); past either, a bake's texture is made and used but not saved, its DDS freed at once, and a
  line goes out ("used, not saved: N saves not written yet hold M MB of MT").
- **A bake not saved is not listed** (2026-11-20). The tail lists every bake it completes
  (push_back 0x12F3F2), saved or not, and a listed texture is never baked: translate_query asks for
  its file (0x12D58B), and when the file cannot be read on_baked_texture_loaded fails the query and
  leaves the record (0x12DB66; only a file with another CRC is erased and baked again, 0x131C9C). So
  a bake that was used and not saved was asked for from the folder at every later query of its
  path, for the rest of the game: "cook of 'user_data/streamed_textures/<name>.dds' [class 5]
  failed", its type queries' "cook of '' [class 107] failed" and the model's "[class 108] failed",
  and the item drawn without that texture on every model made after the first (a respawn, a kit
  change, the dropped gun's copy). The owner's game of 2026-11-20 (revision 68, a late join into a
  16-player match: 115 bakes at once, "56 saves not written yet hold 127 MB"): 210 such misses of
  three textures in 13 minutes. Now the record of a bake with no save goes right after the tail
  lists it (`bake.free`), with its bytes; the next query of its path finds none and bakes it, and
  saves it if the saves have room by then. (Patch 121's `bake.free` did this until 2026-12-10;
  since then patch 70's `on_listed` does, for every tail: "A bake's texture streamed with no
  file behind it" below.)
- **A bake's texture streamed with no file behind it** (2026-12-10). The owner's logs since
  2026-10-20 hold 1105 lines "cook of 'user_data/streamed_textures/<name>.dds' [quid N][class 5]
  failed"; since 2026-12-04, 11 of the 13 games with such lines also logged "used, not saved".
  - **Who asks** (headless replays of the live match rec026g_20261208-195849, many decorated
    players, the revision 90 exe and content, no input; `~/.cache/skhid-bake-listed`, its run.sh). A
    diagnostic hook on query_resources (0xE5B60, not in the patch) named the readers of
    `user_data/streamed_textures/<name>.dds`: the texture streamer (scene::process_streaming
    0x154020, its query at 0x154875, called from renderer::render each frame; 2113 requests in
    one run) and the baker's own translate_query (0x12D58B; 446). A trace of patch 70 and 121
    (every look-up, tail and save's end, not in the patch) put each failed load against its
    path's last bake. With the owner's kept 3 GiB folder copied in: 337 failed loads (and 95, 105
    in two more runs: the runs differ in time), every one the streamer's, of a path whose last
    bake was used and not saved (68 to 198 such bakes a run), none near a baker look-up. With
    the folder emptied: 868 failed loads of 210 paths from 07:44:35 to 07:57:16, 864 of bakes
    not saved (390 of them in that run; one path failed for 760 s, to the run's end) and 4 of
    saved bakes 23 to 232 ms after their tail, before their save had ended (59 to 543 ms after
    it). The baker's list was right (patch 121 had not listed the bakes not saved); the texture
    was not. A first fix that only held a saved bake's texture for the baker's look-ups left
    95 and 105 failures: the losing reader is the streamer.
  - **Why the streamer reads it.** A baked texture is made by create_texture_from_memory
    (0x3BD030), which puts it on the texture streamer (+2Dh set from the streaming option,
    0x3BD0EB), with the path it was named after. gather_streamable_textures (0x154FA0) takes every
    texture of a drawn model with +2Dh set and 5 mips or more (0x155032, 0x15503C); the streamer
    drops its mips when it is far or the pools are full and loads them again from the file by its
    name when it is near (client_patch.md 3.99). A failed load is dropped (on_textures_loaded
    0x154C30 queues a ready entry with no data) and asked again only once the view asks another
    size (its dispatch marked it as had, 0x153DE0; client_patch.md 3.161).
  - **What a player sees** (from the code; not seen headless, the replay has no input): an item
    whose bake was used and not saved (patch 121's saves at their 128 MB bound: 52 to 93 saves not
    written yet in the owner's games, during a match's load) is drawn sharp at first; once the
    streamer has dropped its mips it cannot load them again, and the camouflage and decals stay
    blurred, near or far, until that item is baked again and saved (a new model of it: a respawn, a
    kit change, another player in the same item), or for the rest of the match. The owner's game of
    2026-12-09 20:49: `srpw1_e75a2595984c21d8` d, n and s failed 11 times from 20:53:08 to
    20:54:10.111, its bake was completed (and written) at 20:54:10.256; its f, baked with them at
    the match's load, had been written at 20:50:30. In the same game 4 armour parts failed for ten
    minutes (55 to 104 times each), to the match's end. Names the patch log gives ("used, not
    saved", the first a second) failed after it in 9 of 23 cases, e.g. `srpw1_fda4efc6f0d0a641n`
    (2026-12-07 12:15:12) and `srpw1_6443249c57795355n` (2026-12-08 19:25:19).
  - **Also** a saved bake is listed before its file is written (the tail's push_back, then the
    resources manager writes the file and mounts it, then the query ends and its save is
    destroyed): in the replay 1.9 s from the listing to the save's end (median of 223; 3 s p90,
    4 s at most). The streamer read 4 such files too early in the emptied run; a look-up of the
    path would load a file that is not there yet (none was seen failing).
  - **The fix** (patch 70's `on_listed` at `bake.free`, after patch 121's hook, and `on_written` at
    `save.freed`): a baked texture comes off the streamer (+2Dh 0) at its listing, so it keeps the
    mips it was made with. A saved bake is held (one reference) and given to every query of its
    path until its save is destroyed; then, on the list's thread (the save is destroyed on another,
    measured: the resources manager's), it goes back on the streamer as it was and the reference is
    let go. A bake with no save is not listed (as before) and its texture is never streamed: no
    file will be behind it. So the streamer reads only files that are there, and the list names
    only files written or bakes held.
  - **Memory.** Nothing more is kept in the address space: a held texture is one reference to a
    texture its model holds anyway, for its save's life (1.9 s median), at most 288 of them; the
    DDS bytes are the save's, as before (128 MB at most). The table is 288 entries of a path's
    64-bit hash, the texture, its flag and the save (the arena's data +4 KiB, 78 KB left of
    0x380000; the paths' text would have been 78 KB). A texture off the streamer keeps the mips it
    was made with: video memory a streamed one could have given back while far, 0.7 to 5.6 MB a
    texture (2048x2048: 2.7 MB BC1, 5.3 MB BC3), for a bake not saved the rest of its life, for a
    saved one about 2 s. Nothing waits: no stall on any thread. No bake or cache format change
    (the bytes a bake makes are the same; BAKE_CODE_HASH set again).
  - **After the fix** (the same replays, the fix on the revision 90 exe): with the owner's kept
    folder, 0 failed loads with 198 bakes not saved; with the folder emptied, 0 failed loads with
    286 bakes not saved (the code before the path hash); the final code, folder emptied: 0 failed
    loads with 348 bakes not saved (752 bakes, 13 minutes of the match).
  - **Not seen**: the picture. The replays have no input and no pictures were taken; that a
    dropped texture stays blurred is read from the code (0x154C30), and the owner's report ("as
    I walk, different things load") fits it. Not run on Windows. Two holes stay: the trim deletes
    the oldest file of a texture a model may still draw, and a texture the streamer dropped
    before its file was deleted would fail the same way (not seen in these runs); and the
    Unicorn check of patch 70 no longer starts on main since the arena's split (it stops at the
    game's start, before this change's cases, on main as well).
- The managed resources: a bake on the GPU holds its model instance and its levels' stagings (up to
  5.6 MB) until it completes; at most 8 bakes. Level 0 and the mips are let go at the issue, the bake
  targets by on_textures_loaded as stock, and the textures made are the game's. So the patch keeps no
  more than 8 bakes' stagings and models alive past stock (the 99.5% managed of 2026-11-09 is the
  load's; main ran out of it in the same load at 124-184 cooks without the raised arenas).
- A bake whose levels cannot be mapped (the device lost), whose level 0 finds no GPU memory, or whose
  compressor does not fit its DDS fails its query the same way, once (never tried again), and is
  logged.
- At game::exit (its start: every exit passes it) every bake on the GPU is completed, waiting; bakes
  after it are the stock ones.
- `srp_patches.log`: the game's threads all log; a line now goes out whole, one at a time, and is
  not cut before 512 bytes (in the 2026-11-08 run lines came out cut and mixed).
- Textures only: nothing a match computes changes. Games with and without the patch play together.

## Bakes started in turn (patch 121, 2026-12-17)

#3601: a player joining a match in uncached camouflaged gear makes every other game start 5 to 20 bakes
in one frame. Patch 121 budgets their completions (1.5 ms a frame), not their starts: the engine's draw
into the bake's targets (render_bake) and the issue (level 0's copy, the mips, the compress draws, about
30 resource creations and 22 Flushes for a 2048x2048 bake). A local draft of 2026-12-02 measured it
(a replay of the owner's match 605e0fba with an empty folder, Wine and DXVK): 8 starts in one frame took
10.4 ms (draws 0.19 ms each, issues 1.09 ms), 7 took 11.4 ms, one 0.8-0.9 ms; the owner's live log of
that morning had bursts of 29 to 49 bakes issuing 34 to 50 ms; one Flush a bake instead of 22 cut the
issue's time by 32 %.

- **The hold point** (PROVEN in the code; Unicorn): on_textures_loaded (0x12E510) is the layers'
  queries_result callback. Before its draw (0x12E909) every check has passed, its copy of the cook
  parameters holds a reference to each layer's texture, and the layers' buffer is freed. `bake.draw`
  moves the bake out there (vostok::bake_hold): the copy's 13 references, the values the draw reads, a
  reference to the surface's texture and to its model; the frame leaves past the copy's destructor. The
  query is not finished, as a bake on the GPU's is not: patch 70's waiters go on waiting. Nothing is
  asked again (the requery that ran the resources helper arena out, above, is not used): the start calls
  on_textures_loaded itself with a stand-in queries_result (the query, no results), and `bake.redraw`
  puts the copy and the values back after its prologue and goes on to the draw: from there the stock
  code and patch 121's issue. A held bake keeps alive its query, the asker's parameters (held anyway
  while any of a surface's four type queries is unfinished), its model, its surface's texture and its
  layers' textures (shared camouflage and decal textures): no target, staging or DDS. At most 64 are
  held (20 KB of the arena); past them a bake starts at once.
- **The rule** (bake_async::turn, one function): while a match is shown (the game world active,
  base_game_scene::on_activate's byte), on the thread that ticks frames, its frame begun by a tick 100 ms
  ago at most, a frame starts bakes while 2 ms of starts last, one at least. A bake whose textures load
  meanwhile is held when any is held (the oldest first) or the budget is spent; the held ones start at
  the frame thread's dispatches' ends, oldest first; one held 3 s starts whatever the budget. Anything
  else starts every bake at once, as before: the lobby, a match's load (the game world is not active
  behind the loading screen), a wait loop's dispatches, another thread, game::exit (which starts the
  held ones). When the match ends, the held ones start at the next dispatch.
- **Shown only with its bakes** (PROVEN in the code). A model instance with camouflage or decals is
  delivered only once its bakes ended: skeleton_model_instance_cook::on_all_subresources_ready
  (0x126AF0) calls bake_decals (0x1268C0), whose bake query (class 6Ch) has on_bake_finished (0x126830)
  as its callback, which alone finishes the model's query (0x12687A, success; without bakes it is called
  at once, 0x126C45); the combined skin's instance (class 11h) asks for its bake the same way (6Ch at
  0x129944, its callback 0x129AF0 -> 0x1297E0, which finishes it, 0x12981F). The player cook asks in one
  query for its combined skin (class 55h, whose instance that is) and its inventory (class 41h) and makes
  the player only when both are (player_cook::on_subresources_loaded 0x202DD0; `lobby-dress.md`). So a
  held bake holds back its player object:
  - **A late joiner, in the other games**: the late join cooks his three kits' players (`query_players`
    in `late_join_026g.asm`) and installs the place only in the cook's callback (`lj_complete`), then
    answers "installed"; the match server lets him enter only once every game has (`late_join.rs`). No
    game can have his place in its world while one of his bakes is held or on the GPU: the queue has
    nothing to drain at the install, it is the install that waits. What a hold adds to it is at most 3 s
    (then the rest start at once) and the frames the starts take, inside the server's 15 s
    (`INSTALL_GRACE`); his Prepare comes 4.2 s (median) before his entry.
  - **A respawn, in its own kit or another**: each place's three kits' players are made with the match's
    load or the place's install, their models with them (player::insert 0x1F2720 only adds them to the
    scene, add_models_to_scene 0x1F2300): a respawn starts no bake of its body. What it may bake is not
    the hit body (a dead body's model, a dropped gun).
  - **The lobby's character**: not paced (no match shown): as before.
  - **A match's load**: not paced: as before, its starts cheaper (below).
- **Flushes**: a start in the frame's budget makes none (on_textures_loaded's before render_bake,
  render_bake's after its draws, make_mips' one a mip, compress_mip's one a level, patch 121's after the
  last copy: 22 for a 2048x2048 bake); the dispatch it was started in makes one at its end for all such
  starts, before any later frame's poll. Every other start skips the per-level ones only (3 a bake, the
  draft's measured one). A Flush only submits the commands already recorded; a Map that waits submits
  them itself; no texel changes (no BAKE_FORMAT bump). A read-back that waits (a bake completed for its
  place, a drain, the exit, one 1 s on the GPU) meets work this leaves unsubmitted only inside the
  dispatch that started it, and only if that dispatch's paced starts filled all 16 places (16 starts in
  2 ms; measured 0.8-1.1 ms each); completions themselves are unchanged. The draft's completions of 20 to
  200 ms (seen once, with one Flush a bake) stay unexplained; the log below shows each frame's.
- **SKHID_BAKE_LOG** (a local diagnostic, off by default): `on`, a line in `srp_patches.log` for each
  frame with bake work: `bake frame: us <the frame>, starts <n> us <their draw and issue>, flushes <n>,
  completions <n> us <their time>, held <n>, waiting <n>`; `unpaced`, the same lines with every start at
  once and each of its Flushes, as before this change: one build for both runs.
- **Measured**: the rule and its queue by unit tests (a burst of 20 starts of 1 ms is 2 a frame in its
  order, each once; 64 of 1.5 ms 500 ms apart all started by 3 s; 30 with the match ending all started at
  its end; past 64, the rest at once), the sites in Unicorn (`check_bake_async_026g.py`). **Not measured
  in a game**: the join frame. The run: a local match with a second game joining late in uncached
  camouflaged gear (`streamed_textures` emptied in the first game), the first game with
  `SKHID_BAKE_LOG=unpaced`, then again with `SKHID_BAKE_LOG=on`; in each, the `bake frame:` lines around
  the join: the frame's `us` and its starts' `us` (one frame of 5-20 starts before; 2 ms of starts a
  frame after), `flushes`, and the completions' `us` (none long).

## Not done

- The held textures' cap (256 textures, 256 MB) is not lowered. In the bake-stress loads (20 players)
  a match loads 146-201 distinct textures from the folder, 290-410 MB: 256 MB already holds about 60 %
  of them, 64 MB 3-4 players' kits. A respawn not held reads its kit again (~40 ms for 12 textures on
  the owner's game, a third of it the CRC, now about a sixth of that). On native Windows a held D3D11
  texture is video memory, not the game's address space, so what a lower cap frees there is not
  known. To measure before changing it: the address space and the memory report (patch 126) after
  several matches at 256 and at 64 MB, and the respawn reloads ("new id" lines after the match's
  first minute) at each.

- A first load of a kept file is still on the main thread: a joiner's kit read from the folder took
  ~40 ms for 12 textures (15:11:27). Spreading them over frames, or moving them behind the loading
  screen, is a separate change.
- The stock bake (after game::exit, another thread's bake while the places are one thread's, or a bake
  whose frame patch 121 does not read) still waits for the GPU, and its save still copies the DDS.
- Patch 121 with the drain is not measured in a game: the owner compares the frame times (over 100
  ms, the longest), the "camouflage/decal cook" lines (none long after its burst) and the
  `bake_async` lines (which thread the bakes are, how many each dispatch waited for) with
  `streamed_textures` emptied, in the match load of 2026-11-08. The budget (1.5 ms, 6 until 2026-11-29) and the 16
  places (8 until then) are the knobs. If the bakes' thread turns out to have a regular point of its own, its pass can move
  there and wait less.
- Which thread bakes, and why it dispatches only while its callbacks come, is not read from the code.
- An issue's own cost is budgeted a frame since 2026-12-17 while a match is shown ("Bakes started in
  turn"), not in the lobby or a match's load; not measured in a game yet. START_BUDGET (2 ms), HELD (64)
  and WAIT_MAX (3 s) are the knobs.
- "camouflage_decal_texture_type_baker_cook: gbuffer_render_stage not found!" (15:41:05, ×28): a bake
  asked for a surface whose material has no gbuffer stage yet (translate_query 0x12D5C5..0x12D64F: the
  material's stage 1 through 0x12C6A0). It fails at once, which costs nothing, and the model's bakes come
  again when it is asked again. Here that was 0.6 s later: 53 bakes, 1.3 s back to back, then a FULL
  RESYNC 5 s after. A stall that long can lose the 250 ms relays the game must ack, and the match server
  takes an unacked relay as a game out of step (match-server game.rs, its header), so the resync is
  LIKELY the stall's.
- The replay viewer (a second game sharing the folder) no longer deletes the running game's folder at
  its start. Both games trim the folder past 3 GiB (each by its own list).

### Which thread calls the immediate context (#4342)

**Measured on 2026-12-20, 0.26g revision 111, Wine and DXVK, offline 6 vs 6
bot replay.** One Windows thread created the device and issued every call
observed on its immediate context. That includes the two bake flushes, the
map and copy helpers, texture uploads and the scene draws. There were no
overlapping calls from different threads and no lost call sites. In the
720p run `SKHID_BAKE_LOG=on` also counted all 18 starts (7, 5 and 6) and
18 completions in the frame log.

| Replay run | Thread ID | Context calls | Draws | Fresh bakes | Texture uploads |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1080p Ultra, empty bake cache | 220 | 14,622,241 | 2,928,661 | 36 | 18,892 |
| 720p Medium, empty bake cache | 224 | 20,443,083 | 4,112,865 | 18 | 18,037 |
| 1080p Ultra, warm cache | 220 | 19,721,036 | 3,947,744 | 0 | 17,830 |

**How to repeat the measurement.** Record the Windows thread ID at
`D3D11CreateDevice` (0x3BB289) and on entry to each method of the immediate
context it returns (device +180h). For this experiment a local test build
of the interface forwarded the 115 slots to the real context. It counted
calls by thread, vtable slot and return address, setting a per-thread bit
in an atomic mask immediately before the call and clearing it on return.
An entry with another bit set would record both threads and sites. The
device flags were 0, feature level 0xB000. The context exposed
`ID3D11Multithread` and reported multithread protection off. No context
`QueryInterface` call was observed from the game.

Cross-check `camouflage/decal cook` against `Flush` (+1BCh) returning
to 0x12E989 in `on_textures_loaded` and 0x131A18 in `render_bake`.
Each site had 36, 18 and 0 calls respectively. These are the starts at
load, where both flushes still run. The two calls at 0x12E96E and 0x13164D
go to 0x11B740, before the flushes. For transfers look at
`CopySubresourceRegion` returning to 0x3C0E58 and `Map` to 0x3D0FE1.
The upload column counts every `UpdateSubresource`, including those outside
the main image. The three returns inside `on_texture_loaded_res_impl`
were 0x3BD77B, 0x3BDAE3 and 0x3BDC6D. In all runs the first still ran
several seconds after the scene's `DrawIndexed` at return 0x1ACE34 started.
The upload and draw periods overlap on the clock, with the calls serialized
on that one thread.

The older 19-bot result above inferred ownership from when the last bakes
drained. This measures the calling thread directly for a smaller load on a
later build. Dispatching some resource callbacks on another thread does
not by itself show that thread drawing a bake. A live join, a large burst
of kit changes and the Windows runtime still need checking. The trace
covers calls through the returned context, not a second interface obtained
directly from the device. Leave scheduling and context protection alone
on this evidence.
