"""Builds the srp copy of the 0.26g client (build 2777) from the original
survarium.exe. The full patch includes the startup VRAM-check bypass.

USAGE (this script never touches the source exe):

    cd srp-026g/client-patches
    python patch_026g.py <game>/binaries/x86/survarium.exe <game>/binaries/x86/survarium_srp.exe
        full patch, upload code in a new PE section (the default)
    python patch_026g.py <survarium.exe> <survarium_srp.exe> --cave=hash-mismatch
        full patch, upload code over game_world_core::on_hash_mismatch
        (the fallback if a client with one more section misbehaves)
    python patch_026g.py <survarium.exe> <survarium_srp.exe> --cert-only
        only the certificate patch (what step 0 installed)
    python patch_026g.py <survarium.exe> <survarium_srp.exe> --no-late-join
        the full patch without the late join: patch revision 4, the exe of
        the players' download before revision 5
    python patch_026g.py <survarium.exe> <survarium_srp.exe> --server=<host>:<port>
        full patch with an embedded default login server; -server= at
        game launch still overrides it, and -replay keeps its original path
    python patch_026g.py <survarium.exe> <survarium_srp.exe> --revision=<n>
        the default build saying patch revision <n> instead of REVISION:
        a release's (release/build-zip passes it). Only the revision byte
        and the PE checksum differ; <n> is REVISION to 255. Not with
        --no-late-join, --cave=hash-mismatch or --cert-only
    python patch_026g.py <survarium.exe> <survarium_srp.exe> --required-patches=<n>,<n>,...
        the default build that stops at its start when one of these
        resources.db.patch_<n> is not there (patch 49): a release's, the
        patches of its offered-patch list (release/build-zip passes them).
        Only the bitmap at the end of the patches' mount and the PE
        checksum differ; each <n> is 1 to 255. Not with --no-late-join,
        --cave=hash-mismatch or --cert-only
    python patch_026g.py <survarium.exe> <survarium_srp.exe> --ragdoll-trace
        the default build with patch 76's diagnostics on: every living hit
        and every death's ragdoll start as a line of srp_ragdoll.csv in the
        user data folder. A local build for us (never a release's:
        release/build-zip does not pass it); only the Rust crate's
        SRP_DIAGNOSTICS and the PE checksum differ
    python patch_026g.py <survarium.exe> --check [--cave=...] [--cert-only]
        every check and patch in memory, nothing written
    python selftest_026g.py
        builds every variant, re-parses and disassembles it, writes the
        results to SRP_026G_SCRATCH (never the game folder)

    <survarium.exe> must be the ORIGINAL 0.26g exe (the sha256 is checked);
    the output must be another file. Close the game before replacing an exe
    that is in use. The upload code comes from snapshot_upload_026g.asm:
        nasm -f bin -DCAVE=0xA425000 snapshot_upload_026g.asm -o snapshot_upload_026g.section.bin
        nasm -f bin -DCAVE=0x325A60  snapshot_upload_026g.asm -o snapshot_upload_026g.hash-mismatch.bin
    (both .bin files are checked in; --bin=<file> names another one).
    The stale shell_32.dll check comes from stale_dll_026g.asm:
        nasm -f bin -DCAVE=0xA425E00 stale_dll_026g.asm -o stale_dll_026g.section.bin
    (checked in). The mount of resources.db's patches comes from
    mount_patches_026g.asm:
        nasm -f bin -DCAVE=0xA425400 -DSTATE=0xA428800 mount_patches_026g.asm -o mount_patches_026g.section.bin
    (checked in; STATE is 0x800 of the late join's state page, checked).
    The forward effect's UV scrolling comes from forward_scroll_026g.asm:
        nasm -f bin -DCAVE=0xA425B00 forward_scroll_026g.asm -o forward_scroll_026g.section.bin
    (checked in). One upgrade on several items comes from shared_upgrades_026g.asm:
        nasm -f bin -DCAVE=0xA425700 shared_upgrades_026g.asm -o shared_upgrades_026g.section.bin
    (checked in). A kit chosen before the start comes from kit_change_026g.asm:
        nasm -f bin -DCAVE=0xA425EC0 kit_change_026g.asm -o kit_change_026g.section.bin
    (checked in). The archive reads' order comes from read_order_026g.asm, which
    replaces hdd_manager_sorting_predicate's body in place:
        nasm -f bin read_order_026g.asm -o read_order_026g.bin
    (checked in). A weapon's upgrade window showing the weapon comes from
    weapon_preview_026g.asm:
        nasm -f bin -DCAVE=0xA427E50 -DSTATE=0xA428E00 -DFIND=0xA42C00F -DCAMERA=0xA42A6B0 weapon_preview_026g.asm -o weapon_preview_026g.section.bin
    (checked in; STATE is 0xE00 of the late join's state page, checked; FIND is
    upgrade_preview_026g.asm in `.srpw`, which shows an upgrade dropped on the
    window's weapon at once and calls weapon_stash_026g.asm's find first:
        nasm -f bin -DCAVE=0xA42C000 -DSTATE=0xA428D60 -DPREVIEW=0xA428E00 -DFIND=0xA42A36F upgrade_preview_026g.asm -o upgrade_preview_026g.section.bin
    checked in; its STATE is 0xD60 of the late join's state page, checked;
    weapon_stash_026g.asm also shows a weapon no kit holds and armour the
    chosen kit does not wear:
        nasm -f bin -DCAVE=0xA42A360 -DSTATE=0xA428E00 -DPREVIEW=0xA427E50 weapon_stash_026g.asm -o weapon_stash_026g.section.bin
    checked in; CAMERA is weapon_table_026g.asm in `.srpw`, which shows the
    weapon in the air above the lobby's workbench:
        nasm -f bin -DCAVE=0xA42A6B0 -DSTATE=0xA428F00 -DPREVIEW=0xA428E00 weapon_table_026g.asm -o weapon_table_026g.section.bin
    checked in; its STATE is 0xF00 of the late join's state page, checked), and its
    draw from weapon_draw_026g.asm:
        nasm -f bin -DCAVE=0xA425D20 -DSTATE=0xA428E00 weapon_draw_026g.asm -o weapon_draw_026g.section.bin
    (checked in). The warmup camera turned by a drag and moved by the wheel while
    the kits are shown before the start comes from warmup_look_026g.asm and
    warmup_limits_026g.asm:
        nasm -f bin -DCAVE=0xA425D40 -DSTATE=0xA428E20 -DLIMITS=0xA425A98 warmup_look_026g.asm -o warmup_look_026g.section.bin
        nasm -f bin -DCAVE=0xA425A98 warmup_limits_026g.asm -o warmup_limits_026g.section.bin
    (checked in; STATE is 0xE20 of the late join's state page, checked)
    (checked in). The commit_suicide key is the Rust patch suicide_key, in
    the arena's block patches.code (rust/patches, hooks_026g.py, link_026g.py;
    docs/notes/rust_patches.md). A spot's hit on a battery's body comes from
    spot_026g.asm:
        nasm -f bin -DCAVE=0xA4257C0 spot_026g.asm -o spot_026g.section.bin
    (checked in). The camera on the death screen comes from death_camera_026g.asm,
    the first page of the code section `.srpc`, on the page after the late
    join's state page:
        nasm -f bin -DCAVE=0xA429000 -DSTATE=0xA428E60 -DLOOK=0xA425D40 -DLOOK_STATE=0xA428E20 -DDRAG_END=0xA425A98 death_camera_026g.asm -o death_camera_026g.section.bin
    (checked in; STATE is 0xE60 of the late join's state page, LOOK_STATE warmup_look's, checked).
    A weapon's camouflage comes from weapon_camo_026g.asm, in `.srpw`, the
    three pages of `.srpc` after the death camera's (a section of its own
    until the arena's data took its entry of the section table), and what it
    paints (the camouflage, the decals) and the decal editor on a weapon from
    weapon_decals_026g.asm, at 0x1200 of `.srpw` (after patch 45's code):
        nasm -f bin -DCAVE=0xA42A000 -DDECALS=0xA42B200 weapon_camo_026g.asm -o weapon_camo_026g.section.bin
        nasm -f bin -DCAVE=0xA42B200 -DPREVIEW=0xA428E00 -DTABLE=0xA428F00 -DPRESS=0xA428FF4 weapon_decals_026g.asm -o weapon_decals_026g.section.bin
    (checked in; PREVIEW and TABLE are patch 32's and patch 45's states, PRESS
    its own, 0xFF4 of the late join's state page, checked).
    The arena, `.srpx` (its code, read and execute) and `.srpxd` (its data
    and state, read and write: no section is both), with Research, the
    artefacts' code, the engine-function library, the kit keys and the match
    chat option, the hide-the-interface key and the Rust patches, is linked
    from its C, NASM and Rust sources at every build (link_026g.py: gcc -m32,
    GNU ld and NASM 2.16 are needed), its generated sources written first
    (generate_sources).
    The late-join code is late_join_026g.section.bin, checked in too; it is
    made by `late_join_026g.py --write-bin`, which needs nasm, a C compiler
    for x86 and GNU ld (--late-join-bin=<file> names another one).

Port of ../srp-021d/client-patches/patch.py; the evidence for every address
is in docs/notes/client_patch.md.

Patches:
- the code-signing certificate check (0x12A10 -> `xor eax,eax; ret`). At
  start the client takes the survarium.com certificate from its own
  Authenticode signature, asks Windows whether its chain is valid now, and
  only then verifies the resources.db file table signature with its key.
  The certificate expired on 2015-06-06, so the chain is "not time valid"
  and every stock 0.26g client stops with "Resources archive is
  corrupted". The patch skips only the chain check; the file table
  signature is still verified (except in the default build since patch
  revision 12, below). verify_sign takes the certificate out of the
  signature blob before either check and fails without it, so the blob
  must stay readable in every build (see --cave=section below);
- the single-instance check (0x124F9 `jz fail` -> two nops), so several
  clients run on one PC;
- the minimum VRAM check (0x106411 `jae` -> `jmp`), skipping the fatal
  warning when detected video memory is below 320 MiB. The detected size
  and the original fallback for an unknown size are kept;
- optionally, a default login server (--server=host:port at patch time).
  The missing-server error at 0x1EB25B becomes a jump into a 51-byte stub
  appended to the upload code. It initializes the parsed server key and
  repeats the original option read and connection path. Explicit server/replay options
  take their original paths. The lobby address still comes from login;
- the default of -hash_check_interval_in_ms, 100 -> 50 (the imm32 of
  `mov dword [esp+18h],64h` at 0x27CC4F, one byte at 0x27CC53). A stock
  client reports its world hash (0xDF) for every second 50 ms tick, on a
  phase of its own; two clients on opposite phases never name the same
  tick, and the match server then cannot compare their worlds (match.md
  section 14). With 50 every client reports every tick. The key on the
  command line still overrides it;
- a world up to 0xF000 bytes is hashed (patch 98, client_patch.md section
  3.66): game_state_history_item::hash (0x325150) serializes it into a stack
  buffer of 0x8000 bytes with no allocator (0x325176, 0x32519D), and a
  10v10 match's world passed it; the 0xE8 handler's unpack buffer the same
  (0x27C059, 0x27C07C); and, with the late join, the history item's
  six world sections (inline 0x800 to 0x4000 bytes, the bullets' 0x2400) grow
  on the heap (world_sections_026g.asm, the block world_sections.code);
- the patch revision in the sign-in (sign_in_on_connected 0x3807D0). The
  first login message has a 12-byte version field: "0.26g0" and six zero
  bytes. `mov cl,[9DAE9Eh]` at 0x380862 (it reads the string's own zero,
  which 0x38087B writes into the field once more) becomes
  `mov byte [esp+27h],REVISION` / `nop`: byte 7 of the field says which
  of these patches the exe has. The text stays "0.26g0", so a server that
  does not read the byte is not affected, and an exe without this patch
  says 0. REVISION is the revision of the last release: a release builds
  with --revision=<the live exe's + 1> and then records that number here
  itself (release/publish); a change that makes a full build something
  else for the game never raises it. A server can only tell two clients
  apart by it, so a server rule for a game with such a change asks for the
  next release's revision, REVISION + 1;
- the battery rule of modes 2 and 3 (gather_victory_items_rule_core's
  container event handler 0x313A50): two instructions become nops. When a
  team's count reaches the number of batteries the handler stores the
  completion time (+0x15C) and clears the "containers can be used" byte
  (+0x160); from then on it counts no event (`jnz` at 0x313A62) and no
  container can be used (0x31CB16). Neither field is in the rule's
  serialize/deserialize, so a rollback takes the tenth battery out of the
  container again and leaves both as they were: the replay of the same
  tick cannot put it in, and nobody can use a container for the rest of
  the match (9 of 9 live matches in which a team had nine; match.md
  section 26). Without the two instructions every event is counted and
  the containers stay usable, so the replay ends as the first run did.
  The match's end is the server's (it reads the points);
- a start with a Documents folder the game may not write to (two sites,
  eight bytes, client_patch.md section 3.10). The user folder (Survarium
  in Documents; `user` in the game folder since patch 390) is mounted as
  `user_data`. When it does not exist
  and cannot be made, the mount fails and has no root; mounter::finish
  0x469F0 still called the "mounted" callback, resources_manager::on_mounted
  0xF9A80, with a null node (access violation at 0xF9A8F). `xor ecx,ecx` /
  `jmp short 46B12h` at 0x46B0B becomes `jmp short 46B36h` / two nops: a
  mount without a root is not announced. When the folder exists but a
  file cannot be made in it, the journal `Survarium_<user>.journal`, made
  at every start with create_always, stopped the game with a fatal
  assertion (0x40141). The default of -record_journal, the text "1" given
  to the option object 0xA9D628 by its initializer at 0x851CC7
  (`mov eax,9DB51Ch`), becomes the exe's own "0" at 0x9DBF0C: no journal
  is made unless -record_journal=1 asks for one. game_world::on_activate
  gave the hud its player's name only while the journal recorded: 0x1F9478
  `test eax,eax` becomes `jmp short 1F9487h` (patch 43, TAB_SELF), so the
  Tab list's own row is gold again;
- the lobby's `stage.focus` with a focused object whose ActionScript
  object is gone (patch 52, every full build): Scaleform's Stage.focus
  getter (0x771FA0) read that object's traits through a null pointer
  (access violation at 0x77200B, a key pressed in the lobby, 2026-10-22).
  The 46 bytes at 0x771FED test the pointer as FocusManager.getFocus does
  and read null instead (STAGE_FOCUS);
- a held weapon shown while its player aims (patch 91, every full build):
  weapon::on_show (0x243DD0) took its aimed branch and never added the
  weapon's body, which a red dot's release of the aim does not add back
  (after a resync: only the sight and the hands drawn). `jz near` at
  0x243E32 becomes `jmp`: the idle sight and the body always, the next
  draw aims (WEAPON_SHOW);
- the late join (patch revision 5; the default build only, not
  --cave=hash-mismatch): a player enters a match that is being played.
  The game keeps room for twenty players from the first connection (three
  bytes of input masks, twenty histories and statistics records), says so
  in its match connection (0xD8), and on the server's 0xE4 loads the
  newcomer's profile and kits while the match goes on. Seven sites of the
  game's code are rewritten and nine calls or jumps lead into new code on
  the second page of `.srp` (late_join_026g.asm and three C files, built
  into late_join_026g.section.bin); a writable page `.srpd` holds its
  state. Such a game computes a match unlike every game without it: the
  server never puts the two in one match (client_patch.md section 3.11);
- a game that goes on without the focus (patch revision 5, with the late
  join): engine_world::logic_tick 0x1A030 calls game::tick only while the
  window is the active one; otherwise it only sends what is queued, and
  the game stands still until the player comes back (alt-tab, a click on
  another window). Such a game answers nothing the match asks of it: the
  others see it frozen, and no player can be taken into the match while
  it is away, because every game in it has to prepare for the newcomer.
  The `jz` after the active check (0x1A0EE) becomes two nops: the window
  being active no longer matters to the simulation (client_patch.md
  section 3.12);
- three faults of a match that takes players in, found with the first
  late joins of real players (patch revision 6, client_patch.md section
  3.13). The hud's lists of players (the scoreboard, a second list, the
  enemies' markers) are made once, when the match is ready: the late join
  makes them again when a newcomer has its place (one more jump into the
  new code, at 0x23572B). loose_oct_tree::insert 0x39E30 takes a box with
  a number that is no number as a box at the origin (a jump at 0x39E52):
  with such a box the tree doubled its size without end, a node each
  time, until none was left, and read through a null one, which killed a
  game that was given a newcomer. And
  scene::remove_model 0x14FF60, which went on to take a model out of its
  list when the model was not in it (and wrote through what it found
  there), lets go of the model and returns when the model is not in the
  scene (a jump at 0x14FF9B to the function's end): that killed a game
  whose join the server gave up (seen on the test server);
- the weapons' random state at a spawn (patch revision 10, with the late
  join, client_patch.md section 3.18). A weapon's random state (its shots'
  spread) was 1 from its constructor and set by nothing but the load of a
  world, which holds the current kit's player alone: a game that loaded one
  during a match had the other kits' weapons at 1, the others had them
  drawn from, and a respawn into such a kit put it out of step. The
  respawn rule's spawn (0x316DA0) calls into the new code at 0x316EA0,
  after the new kit's player is initialised and before it is put into the
  world: each weapon of its inventory gets a state from its place, kit,
  slot and the spawn's time, the same in every game. And a game's first
  world of a match puts each place's input and kit choice into the place's
  lists in time order (calls at 0x2D1050 and 0x2D1055), the kit choice
  being the one the world made for the next spawn, not the kit in use;
- Team Deathmatch's rule counts a death after its own end (patch revision
  11, with the late join, client_patch.md section 3.21). tdm_rule_core's
  death handler 0x316090 returned at once when the rule's completion time
  (+0x12C) was set; the time is not serialized, so a rollback over the
  death that completed the rule left it set and the replay of that death
  was skipped: one dead player of the team that was out stayed in the alive
  mask, the server saw a player alive and the match ran to the time limit
  (match.md section 37). The `jnz` at 0x3160F1 becomes six nops, as the
  battery rule's does;
- the resources.db file table's signature is not checked (patch revision
  12, client_patch.md section 0.1): verify_sign's call of verify_sign_impl
  at 0x135D3 becomes `xor eax,eax` and three nops, verify_sign_impl's
  "good signature", so a game starts with an archive of new files. (A first
  writing of revision 12, never released, checked it with Skhid's key
  instead; the revision 12 that was built drops that code);
- the game mounts resources.db's patches (patch revision 12,
  client_patch.md section 0.2): query_db's call of query_mount_archive at
  0xE7E3E calls mount_patches_026g.asm at 0x400 of `.srp`, which mounts
  ../../resources.db as the game did and then every
  ../../resources.db.patch_<n> that is there, n from 1 to 255 in order (a
  patch is numbered by the patch revision that brought it; a missing number
  is skipped), at the same place, "resources": a later archive's file
  replaces an earlier one's, and its new files are added. on_mounted_resources 0x147E0 jumps there first:
  each start-up mount is held (a reference) and kept in `.srpd`; the last
  calls the game's code with resources.db's mount, then lets resources.db's
  reference go, so resources.db is held by engine_world alone, as in the
  retail game, and each patch by `.srpd` alone. A patch file that is there
  and cannot be opened (any CreateFileA error but file or path not found)
  stops the game ("Cannot open resources.db.patch_<n> (error <e>)"), and so
  does a patch that fails to mount ("Cannot mount resources.db.patch_<n>");
- the transparent effects scroll their textures as in 0.29 (patch revision
  13, client_patch.md section 3.26): effect_fstage_default_materials::
  compile reads a material's use_uv_scrolling into the shader
  configuration's CONFIG_USE_UV_SCROLLING bit (a jump at 0x1D90DC, unless
  use_sequence is on) and with it sends uv_scrolling_parameters0/1 from the
  four *_map_scroll_*_direction values (a jump at 0x1D94CB); the renderer
  binds scene_slomo, which 0.29's shaders multiply the time by, to a 1.0 (a
  jump at 0x14990F). The code is forward_scroll_026g.asm at 0xB00 of
  `.srp`. With the retail resources.db no shader the game loads changes
  (shaders/masks lists no such macro for forward_base);
- the sign-in reports a stale shell_32.dll in the temporary folder (patch
  revision 12, written as revision 13, client_patch.md section 3.25): sign_in_on_connected's
  `mov [edi+8],eax` / `mov [edi+0Ch],dl` at 0x380889 become a call of
  stale_dll_026g.asm at 0xE00 of `.srp`, which writes both, with byte 8 of
  the version field 80h, or 81h when %TEMP%\\shell_32.dll exists;
- "Watch replay" (patch revision 14, with the late join, client_patch.md
  section 3.27). The lobby's video_tutorial_link_clicked (0x28CDA0) opened
  whatever text the server's 9E put into the lobby client's link buffer with
  ShellExecuteA. A jump at 0x28CDB6 goes to replay_link
  (replay_link_026g.asm, in the arena): only `replay <8 hex> <32 hex> <64 hex>
  <1..10 digits>` or `range <32 hex>` starts updater_skhid.exe of this exe's
  folder with the command line `updater_skhid.exe <link>`; anything else does
  nothing;
- one upgrade (a camouflage, a decal) on several items at once (patch 30,
  with the late join, client_patch.md section 3.28). Taking an upgrade off
  named no item: the lobby's `46 02 <kit> <upgrade>` and the server's
  answer `83 46 02 <upgrade>`, which took it off the first item of the
  inventory holding it. Four calls or jumps into shared_upgrades_026g.asm
  (.srp+700h, after the patches' mount, before the pickup code): the
  upgrade window's drop (0x29AAD5) sends `46 02 <kit> <upgrade> <item>`, the
  item the window shows; `83 46 02 <upgrade> <item>` (0x275756) and
  `83 46 01`'s detach_first (0x275589, the item the answer puts it on)
  give process_detach_upgrade an item, which it looks up by its id
  (0x27534D) instead of the first that holds the upgrade;
- a kit chosen before the match starts is played at once (patch 31, with
  the late join, client_patch.md section 3.29): the respawn rule's tick
  (0x316820) first respawns, where it stands, a live player whose next kit
  is another while the match waits or counts down and who has no statistics
  yet; the view of that spawn keeps the warmup's camera and input until play
  begins (0x26794D); the hud shows the kits to a player who becomes alive
  then (0x23B7DA), keeps them and the cursor after a pick, also on the
  death screen (0x233F28), and hides them from a live one once play begins
  (0x23B7FC); while they are shown before play a drag (the left button,
  past a click's few moves, or the lobby's buttons) turns the warmup camera
  and the wheel moves it nearer or further, as the lobby's character view
  (0x25D0E0, the game world's input handler's mouse move), within the
  lobby's limits (0x24225E). The code is kit_change_026g.asm at 0xEC0 of
  `.srp`, warmup_look_026g.asm at 0xD40 and warmup_limits_026g.asm at
  0xA98;
- a weapon's upgrade window ("Optika", the scope slot) shows the weapon
  (patch 32, with the late join, client_patch.md section 3.30): the lobby's
  character shows the kit whose held weapon (slot 7, or 10 without a 7) is
  the window's item, also through every refresh while the window is open
  (setup_profile 0x284B10), and the lobby camera looks at the weapon from
  nearer (start_item_upgrade's camera call 0x265E73; the least distance at
  0x284081, 0x28428C and 0x284316 is the original's 1.5 again once the
  camera is back there); the window's close shows the kit chosen in the
  lobby again (0x265F44); while it shows the weapon, the player is drawn
  as in the lobby, not for the decal editor (0x284A33: no bind pose, the
  weapon in its hands). Any other window is the original's. The code is
  weapon_preview_026g.asm at 0x2E50 of `.srp`, after the late join, and
  weapon_draw_026g.asm at 0xD20;
- the order of the archive reads is a strict weak ordering (patch 33, with
  the late join, client_patch.md section 3.31): hdd_manager's sort of the
  pending reads (0x10BE80, std::sort with unguarded loops) used a predicate
  (0x10BCC0) that cycles when a batch reads from two archives (resources.db
  and a patch mounted over it), and the sort then read past its array: the
  lobby crash of round 4d. Its 0x1A0 bytes are read_order_026g.asm: a null
  iterator first, then the priority (+2B8h) descending, archive reads before
  others, then the archive's path and the file offset (others: the parent
  +158h or the query);
- the commit_suicide key (K) kills one's own player (patch 34, with the late
  join, client_patch.md section 3.32): the input builder (0x241250) never
  asked for action 1Fh, so the action mask never had bit 24, which the match
  simulation still reads as a hit on one's own head (0x2D8BC1). Its last
  action call (0x242196) calls the Rust patch suicide_key (the block
  patches.code) first, which sets bit 24 on the key going down;
- a killed player falls as a ragdoll (patch 76, with the late join;
  docs/notes/ragdoll.md): the Rust patch ragdoll (the blocks patches.code
  and .data, over the solver crate srp-026g/crates/ragdoll), six lohooks
  (ragdoll.toml, sites_026g.tsv): game_world::tick after the simulation's
  move (0x1F7C3C) steps every place's corpse (alive, or dead with its
  life's spawn time +328h as the death's key: a rollback that undoes the
  death drops the ragdoll, the same death simulated again keeps it) and
  the ragdolls (eleven capsules, XPBD, the level read by ray_test);
  mt_draw's cull (0x24757C) draws a corpse of ours; mt_draw after the bones
  (0x247716) captures the death clip and writes the ragdoll's bones over
  its stack array; mt_draw's read of the held item (0x24754F) poses a
  corpse holding nothing (a battery carrier's once the battery drops,
  when mt_draw updates no bone) from its ragdoll through update_skeleton;
  update_camera (0x1F3643) gives the local player's view its ragdoll's
  eye; bullet::check_collision after its ray (0x32D627) tests the bullet's
  segment against the ragdolls: the part hit is pushed (once a bullet a
  victim: the bullet's shooter and id and the corpse's death, so neither
  a re-simulated tick nor the bullet's next segment pushes again), a
  settled body wakes, and the game's body-hit particle and sound play
  there; a bullet in a living player's hit model is kept (once a bullet)
  and its death starts with its push (the round's momentum: the ammo's
  mass, at most 0.04 kg, times the bullet's speed; a battery drops no gun),
  the body a powered ragdoll (muscles that weaken from the death, the
  kit's weight from the inventory on its parts). Drawn only: nothing a
  match computes, keeps or hashes changes, the bullet goes on as before;
- Blackout, a battery match with no interface (patch 65, a prototype, with
  the late join; docs/notes/blackout.md; client_patch.md section 3.58): the
  Rust patch blackout (rust/patches/src/blackout.rs, blackout.toml), five
  lohooks at sites of its own (sites_026g.tsv): srp's block's tag 2 read
  after each match_options::deserialize (0x27B92D, 0x1F0971); each frame's
  update_player_icons (0x23AA10) tells the hud and the player icons the
  forced interface and Tab; on_keyboard_action after its Tab test (0x25CD2C)
  lets a key go on while Tab is held; the input builder's end (0x2421B0)
  takes the moves and acts out of the mask while Tab is held;
- a spot has no cooldown, and a hit on a battery's body spots it (patch 38,
  with the late join, client_patch.md section 3.35, docs/notes/spotting.md):
  base_player::apply_new_input (0x2D86E0) set the spotter's
  m_time_left_to_try_spot_in_ms (+34Ch) to 3000 at every spot, hit or miss
  (0x2D87C1); it is set to 0, so the next press spots again. A ray hit on a
  battery's rigid body (group 0A18h) found neither a player nor a geometry
  through its owner (victory_item_core+58h, vtable 0xA13EEC) and spotted
  nothing; 0x2D8A0F jumps to spot_026g.asm at 0x7C0 of `.srp`, which spots
  the battery through its spottable interface (+54h), as its use box does;
- a baked camouflage/decal texture that is no longer in the baker's list
  is baked again instead of stopping the game (patch 35, with the late
  join, client_patch.md section 3.33). The baker keeps a list of the
  textures it saved to user_data/streamed_textures (name, CRC of the bytes,
  size, age, "a load is under way"); a translate query finds the name there
  and loads the file, check_loaded_baked_texture (0x131B40) compares the
  loaded bytes' CRC with the list's: equal, the file is used; different,
  the entry is erased and the query asks to be made again (result_requery:
  "Texture %s is corrupted!"), which bakes it anew. A second load of that
  name under way finds no entry and stopped the game with the fatal
  "Saved baked texture %s not found" (seen live 2026-10-17, Rudnya). The
  `jnz` at 0x131C1E after the assertion's "ignore" flag test becomes a
  `jmp`: the function's own path for that flag, `return false`, so that
  load is made again as the first was;
- the memory arena "ai" is 4 MiB instead of 256 KiB (patch 36, with the
  late join, client_patch.md section 3.34). A static initializer registers
  the arena with its size as an immediate (`mov dword [esp+18h],40000h` at
  0x1E8CCB, the name "ai" at 0x9FA4E0, then 0xE21C0); no option is read
  there. Only ai::fsm allocates from it (fsm::append_transition 0x38C970,
  0x28 bytes a transition), and every weapon's state machine is made in
  it: a 20-player match with three kits each (one player object per kit)
  ran out of it and stopped the game with "not enough memory for arena
  [ai]" (seen live 2026-10-17). The immediate becomes 400000h;
- the default multithreaded arena and resource-memory floor are both 768
  MiB, matching the launcher (patch 37, with the late join). Only the two
  default-only immediates change; explicit numeric options keep their native
  branches. See README section 37 for the crash evidence and its limits;
- the scoreboard (Tab) shows a row for the places in the match and none for
  a place whose player left (patch 39, with the late join, client_patch.md
  section 3.36; the rules: docs/notes/tab-list-left-places.md): its rows
  are put in by place in the hud's initialize_match (0x234880) and were
  never taken out, so a player who left kept a grey row, and one who came
  back had a second. The row goes in only for a place whose kd_stats
  `online` is set (tab_row, late_join_026g.asm), the shown list is made
  again when those places change (tab_shown, at 0x23B421), and the
  refresh leaves the other places alone (0x23B447..0x23B476 in place);
- a model is measured as the original's 65 degrees would see it at a wider
  field of view (patch 40, with the late join, client_patch.md section
  3.37, docs/notes/fov_lod.md). select_lod (0x16EEC0) hides a static model
  of screen-size LOD below a share of the screen, and the screen factor
  (0x158D80) drops small shadow casters: both through the projection, so
  at uro_fov 100 models went out at about half the distance.
  fov_projection keeps k = max(1, tan(A/2) / tan(65 z/2)) in the state
  page; select_lod's x0.5 (0x16F2A4) and the factor's x100 (0x1590AF)
  call fov_lod_scale and fov_screen_scale, which multiply by k after the
  original's constant (k is 1 at 65 and less, and through a scope);
- on the death screen a drag turns the camera; the wheel does nothing
  (patch 46, with the late join, client_patch.md section 3.43, docs/notes/
  death-camera.md). A death leaves the player's input handler in the first
  person mode: the camera is the corpse's eyes (player+44Ch), and with the
  kits shown the cursor takes every move. The game world's on_mouse_move
  (0x25D0E0, WARMUP_LOOK_HOOK) jumps to death_look first: while the kits
  are shown, the handler is in the first person mode and the local player
  is dead, a drag as patch 31's (the lobby's buttons at once, the left one
  past a click) turns a yaw and a pitch of its own (within 70 degrees
  either side, 60 up, 40 down) and takes the move, and the wheel stays the
  cursor's; any other move goes on to warmup_look. update_camera's call of
  the view's update (0x1F364B) calls death_view, which turns the eyes' view
  by them relative to the head's pose (the update's own third-person step
  on the identity, times the eyes' transform) while that player is dead; a
  live one clears them. The code
  is death_camera_026g.asm, the section `.srpc`; a dead player sends no
  input (0x1F7883), so nothing a match computes changes;
- the artefacts as the owner set them (patch 54, with the late join,
  client_patch.md section 3.51, docs/notes/artefacts.md; their numbers in
  the configs, release/content.tsv artefacts.tsv). A Spring's loader
  (0x33ACF0) reads a fixed set of keys into its character modifier nodes,
  none of them the aim time; artefacts_026g.asm (the arena's block artefacts.code) makes its
  passive's unused max_carried_weight node aim_time with
  `passive/aim_time_mod` and adds two active nodes, aim_time with
  `active/aim_time_mod` at +3B8h and list 42 with
  `active/stopping_power_mod` at +3C8h (a Spring is 3F8h bytes with Spring II's two reload nodes, 0x25E7A8,
  0x2EEA74), linked and unlinked with the active's (0x311BC0, 0x311DA0);
  the player's stagger (0x2DBCD0, at 0x2DBD89) is times max(0, 1 + list
  42), so bullets do not slow an active Spring's holder. A
  Lifebone's active (0x312250) removed injuries only; after them it fills
  every body part's pool (pain, body, head, both hands and both legs; 0x3122AA,
  increase_health as a medkit). An artefact's
  press (artefact_base::action 0x313300, at its entry) activates every
  ready artefact of the pressed one's class in the artefact slots, so one
  key fires all of a kind that are ready, even when the pressed one is not;
  a press that fires one starts the cooldown of the kind's cooling ones again.
  Onyx: n fired together are each active 1 s longer per other one (3 s + (n
  - 1) s), and only the first active Onyx of the slots reduces a hit (its
  hit callback 0x312BF0, at 0x312C03), so n active Onyx reduce it once; its
  activation hint (0x25F9DD) shows once a press, for the active's time;
- the keys 1, 2 and 3 pick kit 1, 2 and 3 while the kits are shown, and an
  option hides the other players' chat lines in a match (patch 58, with the
  late join; docs/notes/match-hud-options.md). match_keys_026g.asm (the
  arena's blocks match_keys.code and .state): the game world's
  on_keyboard_action (0x25CD00, at its kind's test 0x25CD41) invokes the hud
  movie's root.select_kit_key for a key 1 to 3 going down while the hud
  shows the cursor and has shown it for 300 ms (its handler's slot +14h,
  0x9FC59C, after each poll, GetTickCount: a key pressed before then, or in
  the frame the kits came, picks nothing), and goes on as before; the hud's constructor call (0x1F6845)
  registers a cc_bool named as the gameplay options' dead option 4
  (g_private_messages_in_game), which makes that option live and saved in
  user.cfg; add_message's call for a received line (0x26B916) drops a
  player's line in a match while it is on (channels 3 and 5 to 10, 10 the room's last lines);
- one key hides the whole interface and shows it again, in a match and in
  the lobby (patch 62, with the late join; docs/notes/hide-ui-key.md): the
  game's action toggle_replay_ui (19h), which only worked in a replay; F11
  until patch 152, which names it hide_interface and gives it F9.
  hide_ui_026g.asm (the arena's blocks hide_ui.code and .data): the game
  world's on_keyboard_action case 19h (0x25CED1) without the replay's movie
  asks the hud movie root.interface_hidden and gives it and the player icons'
  movie root.hide_interface(not that), the kits before the start too (the
  movies go on running: what happens while hidden plays out unseen; a death
  keeps the state; initialize_match's root.reset (0x234AE8) shows both
  again: a new match starts shown); lobby_menu::on_keyboard_action's binder call
  (0x26CCD2) asks again for kind 1 when the key has no lobby action, and on
  toggle_replay_ui invokes the lobby movie's root.toggle_interface and takes
  the key (back at 0x26CCAE, al 1); while the movie says its interface is
  hidden (root.interface_hidden) any other key goes straight to the movie
  (back at 0x26CDD2), no window key or F6's Play acting;
- voice chat in a match (patch 66, with the late join; docs/notes/voice-chat.md):
  Rust patches::voice (the arena's shared patches blocks) with
  skhid_voice.dll beside the exe: the sound tab's voice options, "Disable
  voice chat" (the dead g_hide_spam) and the mutes registered before
  user.cfg (configs.start); the DLL started at match_client::connect
  (0x27A1B0) on the match port + 1 and stopped at on_finish_match (0x1F96F0)
  and on_deactivate (0x1F9520); every frame (game_world.after_move) the
  options, mutes, how each player is heard and the hud's list of who talks;
  three push-to-talk keys from the game world's keys (tab_cursor.key): the
  radio's (ptt, 47h, P: the team's, in a free-for-all everyone's), the
  10 m voice's (ptt_nearby, O: the action table's entry 37h renamed, kind
  8; everyone near hears it) and the radio to all's (ptt_all, I: a row of
  the moved action table, 5Bh, kind 8; both teams hear it);
  "Mute voice" in the Tab list's player menu (hud.callback, after patch
  86's); the options' "Test microphone" (the DLL records 10 s and plays
  them back, in a match or not): the Settings' srp_mic_test
  (options.callback), its button told the test's state at a frame
  (game.tick), the test stopped as the main menu closes
  (options.deactivate); the options' Microphone list (srp_microphone,
  options.callback: the DLL's capture devices, a pick used at once by
  srp_microphone_use, Apply's in user.cfg);
- the kill feed shows a kill through a wall, by a ricochet and by pain (patch 67,
  with the late join; docs/notes/kill-feed-icons.md). kill_feed_026g.asm
  (the arena's block kill_feed.code): generate_killed_event (0x2DA170, at
  0x2DA3D1) writes after the event's cause icon a byte of flags, for a
  bullet and someone else the killer (the cause icon not 3), 0.69d0's
  penetration_icon and ricochet_icon rules: 4 when it ricocheted (its
  reflections +88h not 0), else 1 when it went through something first
  (its segments +84h not 0); and 2 when the victim's pain pool is empty
  and its body and head pools are not. The hud's event handler (0x23B6F0)
  passes the word, so on_player_killed's fifth argument carries them in
  its second byte, and at 0x23814F the description gets penetration_icon,
  ricochet_icon and pain_icon (0 or 1) for the hud movie's row. The
  simulation's own state, read alike in every game; nothing a match
  computes changes;
- a fall's speed counts the time it fell (patch 72, with the late join;
  docs/notes/fall_damage.md "Split ticks"): step_down's free fall
  (0x7E6E6..0x7E75C, rewritten in place, FALL_GRAVITY) takes gravity x
  min(player_step's dt, 0.05), not x 0.05 at every step, so a tick the
  world steps in parts (each precise input) adds one tick of speed in all;
  whole ticks bit for bit as before. A simulation change;
- a part of a tick moves a body as a whole tick does (patch 166, with the
  late join; docs/notes/fall_damage.md "A part of a tick moves a body at
  rest"): bullet_character_controller::updateAction (0x7B730) ran
  player_step for a step shorter than a tick only when the body had moved
  in its step before, so a body at rest took no walk, strafe, jump or
  crouch of its player in a tick the world steps in parts; STEP_PARTS
  (0x7B76B, one branch) runs player_step for every step, and its own test
  (can_skeep_player_step 0x7C7E0) leaves a body with nothing to do where it
  is. A simulation change;
- a part of a tick walks, and says a player's speed, as a whole tick does
  (patch 168, the Rust patch tick_parts; docs/notes/fall_damage.md "A part
  of a tick: its least walk and the speed read from it"): the least walk's
  test asks a part what its tick would be asked at its pace (0x7C823), so no
  part of a walking body is skipped, and only the step that ends a tick
  writes m_linear_horizontal_speed (0x2D9541), which a jump reads as it
  begins. A simulation change;
- a bullet's armour penetration does not fall with distance (patch 173,
  docs/notes/client_patch.md section 3.94): update_bullet_position's
  falloff by speed (0x32EE90) no longer writes the bullet's piercing
  (PIERCE_DISTANCE, 0x32F174); its damage falls as before. Walls and
  ricochets lower it as before. A simulation change;
- every wall costs a bullet something (patch 175, docs/notes/client_patch.md
  section 3.96): try_pierce's k is 1 - q^3 (2 - q), q = A / P (PIERCE_WALLS, 0x32D99E),
  not 1 - (1 - clamp((P - A) / A, 0, 1))^2, which was 1 from P = 2A on.
  A = 0 still lets a bullet through whole, P <= A still stops it. A
  simulation change;
- a thrown grenade stays above the ground (patch 105, with the late join;
  docs/notes/grenade_ccd.md): grenade_core::load's continuous collision
  sweeps a sphere of 0.04 m (GRENADE_CCD, 0x303A13), not 0.01 m, inside the
  grenade's 0.05 m capsule, so the capsule stops at the surface it hits
  instead of 4 cm into it. A simulation change;
- the mouse look's pitch is 16:9's at every window, and with "Lock vertical
  sensitivity" unticked the vertical slider's at 1:1 (patch 112, the Rust
  patch mouse_pitch; docs/notes/mouse-pitch.md): on_mouse_move's height over
  width (0x2402E9) is 0.5625 while locked, and unlocked the factor that
  makes a count's pitch radians the yaw's, up and down; the death camera's
  (patch 46) too. The input carries the turn: nothing a match computes;
- the hud's kits and cursor start over at each match, and the main menu
  covers the hud's cursor (patch 113, the Rust patch hud_cursor; README "The
  hud's kits and cursor"): initialize_match's start (0x234880) hides the
  cursor and clears the kits' state the last match left, so the first
  showing tells the movie the match's kit; while game_options is shown the
  hud's cursor movie is off the screen (0x200F50, 0x23A992, 0x23A9B0, 0x201040);
  the menu closing while its key settings await a key gives the key up first
  (finish_binding 0x2015A0), so its own cursor movie is not taken off twice.
  Nothing a match computes;
- a banned account's sign-in shows srp's reason, when its ban ends and how
  long it has left (patch 116, the Rust patch ban_time; README "A ban's
  reason and end on the sign-in screen"): the sign-in answer (0x37FB66)
  keeps what srp's login server sends after a ban's code
  (crates/ban-reason), and set_status (0x21F217) writes the ban's text anew
  from it. Nothing a match computes;
- the sign-in's password goes through srp's own cipher where the game's
  protocol had TLS (patch 139, the Rust patch sign_in_cipher;
  docs/notes/sign-in-cipher.md): OpenSSL's SSL_connect (0x4D4C63), SSL_read
  (0x4D4CA3), SSL_write (0x4D4D73) and SSL_get_error (0x4D6E33), which only
  the login client's stream calls, are answered by crates/sign-in-cipher
  over the SSL's BIOs, a sign-in's cipher beginning at the user name's
  answer (0x380504). Nothing a match computes;
- a character controller's step never leaves its position non-finite
  (patch 118, the Rust patch controller_position; docs/notes/client_patch.md
  section 3.71): at player_step's epilogue (0x7C7D7) a position (+0B0h) with
  an infinity or a NaN goes back to m_last_pos (+50h), where the step began;
  every other step bit for bit as before. A simulation change;
- a game the match server kicks (0xFD) goes back to the lobby as one whose
  link was lost does (patch 119, KICK_TO_LOBBY; docs/notes/client_patch.md
  section 3.72): close_current_match's jump table (0x27A958) sends reason 4
  to reason 1's lobby message and world end (0x27A930), not to the
  function's return. Nothing a match computes;
- a match its game never played closes too (patch 120, unplayed_match;
  docs/notes/client_patch.md section 3.74): close_current_match's guard
  (0x27A7A4) lets an open match through when its level is loaded, tells the
  lobby 31 in the handshake, and while the level loads waits for
  on_match_ready's end (0x27AEBF) to close it; on_project_loaded's abort
  (0x1F8AF3) lets an open match's load go on. Nothing a match computes;
- the game tells the match server what runs inside it besides
  Windows' own (patch 125, module_report; README "The game tells what
  is inside it", docs/notes/module-report.md): with a match connection's
  first world and at its close, each module's file name, folder kind, link
  time, image size and checksum (kernel32's Toolhelp walk), each executable
  allocation that is no listed module (VirtualQuery), the DLLs loaded
  since the process's start (a watch from the exe's TLS callback,
  module_watch_026g.asm) and the other processes' always-on-top windows
  over the game's, on patch 126's report channel (srp_validate::modules);
  the server only logs them. Nothing a match computes;
- a replay's keys (patch 140, replay_keys; docs/notes/replay-keys.md): a key
  that goes down in a replay at on_keyboard_action's start (0x25CD00) is
  told to the replay player movie at the frame's end (game_world::tick after
  the move, 0x1F7C3C; root.srp_key), with the places in the match when they
  changed (root.srp_places). Nothing a match computes;
- a replay shows every enemy, spotted or not (patch 135, replay_map;
  docs/notes/replay-map.md): at update_minimap_players' spotted test
  (0x239505) a replay lists its dot (0x23951B); at render_name's (0x1F2B50)
  its marker goes on (0x1F2B5D), its name red with Alt; before
  initialize_match sends the icons movie its enemy list (0x235709) the movie
  is told root.srp_show_enemies. A replay is the game's network client
  being a replay_network_client (its vtable 0x9FF344), asked at each hook:
  no state of the patch's, a live match never takes it. Nothing a match
  computes;
- the game tells the match server how much memory it has left (patch 126,
  memory_report; docs/notes/memory-report.md, client_patch.md section
  3.76): when a match connection's first world is in (world_load.loaded)
  and when the match closes on it (close_current_match's entry), the free
  address space and its largest region, the video budget, and each
  registered arena's size, use and largest free block, read by its own
  walk (no engine call), to srp_patches.log and in 0xE0 carriers
  (srp_validate::report); the server only logs them. Nothing a match
  computes;
- a key per item type uses it (patch 149, item_hotkeys; docs/notes/item-hotkeys.md):
  sixteen actions (use_onyx .. use_oxygen_tank: the artefacts, medicines,
  grenades, the trap, the oxygen tank; use_next_artefact and use_next_medkit:
  a group's first ready item), unbound, one row each in the options'
  controls, ids 4Ah..59h; the game's action table moved into the
  arena (item_hotkeys_026g.asm, ITEM_HOTKEYS_TABLE_REFS) with them appended,
  and the key binder's bindings 66h instead of 48h (ITEM_HOTKEYS_BINDER); at
  the input builder's end (0x2421B0) a key of them that is present sets the
  quick-use bit of the first quick slot holding its item, as that slot's
  key does, before patch 78's chord. Only the input a key makes;
- the ported 0.21 maps render the 0.21 way (patch 130, the Rust patch
  v021d_render; docs/notes/client_patch.md section 3.82): effect_wet_surface
  and effect_rain compile 0.21 twins of their techniques after their own
  (0x1CE5BE, 0x1D3E30: the wet pass with wet_surface_v021d.ps, the drops
  with ported/v021d/engine/rain_drop); on the scene of a project whose
  config says srp_renderer_v021d, stage_pre_rain's wet pass runs at any
  shading quality (0x17CB1B) with technique 3 (0x17CB90), stage_rain's drops
  with technique 2 (0x1ADFA4) and 0.21d's half-float
  rain_drops_parameters1.zw (0x1ADF7D); compile_begin gives a grassmesh pass
  of a material with srp_grass_v021d its 0.21 vertex shader family
  (0x1CD1B6), the forward water of one with srp_water_v021d 0.21's wave
  normals (0x1E603C). Nothing a match computes;
- a material draws with the shaders, textures and constants its own config
  names (patch 221, the Rust patch material_shaders; docs/notes/client_patch.md
  section 3.116): compile_begin's begin_pass takes the family a material's
  srp_pixel_shader gives for the pass's own (0x1CD1B6), its end sends the
  material's srp_constants (0x1CD361), and the forward water binds the
  material's srp_textures t_normal_map (0x1E603C). Nothing a match computes;
- the ported Londons' deferred composition is 0.44a5's (patch 178, the
  Rust patch composition_v044a; docs/notes/client_patch.md section 3.98):
  the eight effect_composition compiles compile a twin of their technique
  after their own (0x1A95C8 and the same offset in each: 0.44a5's
  composition_v044a.ps, its sun shadow as t_sun_shadow); on the scene of a
  project whose config has srp_composition_v044a, stage_composition's
  execute applies the twin (0x1A85B4) and sets its four constants from that
  table (0x1A85D6). Nothing a match computes;
- every player drawn with srp's face of the account (patch 123, faces;
  docs/notes/client_patch.md section 3.87): the faces srp gives, the
  account's and its squad's by name (0x87's and 0x88's byte), a match's or
  replay's by place (the options' entry 5) until its scene is left
  (0x1F9520); profile_skin_visual_cook's
  head (0x205662) made from body_parts.heads[face], its mask or helmet
  variant by the kit's models, its hair, `f<face>_` in the skin's name;
  a worn helmet's or mask's entry its config's data_head_<face> when it
  has one (0x204B36). Nothing a match computes;
- the baked camouflage and decal textures are kept from game to game, and
  a texture asked for again while its bake or load is under way is made
  once (patch 70, with the late join; docs/notes/baked-textures.md). The
  Rust patch bake_cache (the arena's blocks patches.code, .data and
  .state; eight lohooks): game::game deletes user_data/streamed_textures
  only when its stamp file names another bake format or other game data
  (a fingerprint of the patches' files a bake reads) (0x1E944E), and puts its
  whole DDS files back into the baker's list (CRC 0, the first load's taken
  at 0x131C90); game::exit's delete is gone (0x1EC832); translate_query's
  look-up (0x12D4C5) lets a query whose path is under way wait, and the
  texture made (0x12F194 a bake, 0x12DDB9 a load) is given to it; an owner
  that ends otherwise has its waiting queries made again (finish_query,
  0xF0D00); the folder holds 3 GiB, the list as many records as it needs, the oldest let
  go first (remove_unwanted_files whole, 0x131F90); the CRC-32 step
  (0x42050) goes 64 bytes a step (PCLMULQDQ) or eight bytes a step. Textures
  only;
- a weapon's upgrades in at most three upgrade records, the weapon kit
  (patch 68, with the late join; docs/notes/weapon-kit.md): the Rust patch
  weapon_kit over the crate srp-026g/crates/weapon-kit (weapon_kit.toml).
  translate_query's call of 0x2F2060 (0x2F1771) goes to the code hook
  weapon_kit_026g.asm, which makes it and takes room below the cook's frame;
  at 0x2F1776 a weapon whose records hold a kit is cooked from the records
  and one for each dict id the kit names, in that room; the lobby's upgrades
  to Flash (0x2882E3) give a kit's object kit_own, kit_camo, kit_muzzle and
  kit_grip; setup_inventory_data (0x2885CE) marks the items a kit names as
  attached; patch 48's apply calls weapon_kit_preview_apply through its
  dword +23h, which the build writes. Nothing a match computes changes;
- the option B snapshot upload: two 5-byte jumps (0x27AEA1 in
  on_match_ready, 0x27A505 in the 0xF6 case of on_match_packet_received)
  into the upload code, and the upload code itself:
  --cave=section (default): a new section `.srp` (RVA 0xA415000, VA
    0xA425000, 0x200 bytes of file) after .reloc. The section table gets an
    8th entry (40 of the 216 free header bytes), SizeOfImage grows by one
    page, and the Authenticode blob moves 0x200 bytes towards the end of
    the file, where the security data directory finds it again. Nothing of
    the original code is lost: -debug_hash_mismatch keeps its function
    (but the 0xF6 branch that called it now uploads instead);
  --cave=hash-mismatch: the code overwrites game_world_core::on_hash_mismatch
    (0x325A60, 0x47B bytes, reachable only through the branch the request
    hook replaces); the rest of it becomes int3. No header changes;
- base relocations that overlap rewritten bytes become no-op (type 0)
  entries, so a rebase could not corrupt the new code;
- DllCharacteristics gets NX_COMPAT (0x0100, DEP opted in; full patch
  only): without it Wine on macOS maps the process's memory executable and
  Metal crawls on it (DXMT issue #161);
- the PE checksum is recomputed (full patch only; --cert-only keeps the
  file byte-identical to the copy installed in step 0).
The 0.21d mode 3 battery patch is NOT ported: 0.26g serializes the
next-battery time (match_time_vi_spawn_rule_core +0x16C), the 0.21d bug.

Each site is checked against the original bytes first, so a different build
or an already patched file is refused rather than patched twice.
"""

import array
import bisect
import collections
import hashlib
import os
import re
import struct
import sys

import hooks_026g
import link_026g as linker

IMAGE_BASE = 0x10000
TEXT_VA, TEXT_FILE = 0x11000, 0x400          # same in 0.26g as in 0.21d
TEXT_VSIZE = 0x85E5A3
EXE_SHA256 = "ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153"

# vostok::crypt chain check of the signing certificate: sub esp,2Ch -> xor eax,eax; ret
CERT = (0x12A10, bytes.fromhex("83ec2c"), bytes.fromhex("31c0c3"))

# survarium_or_its_installer_is_already_running: cmp eax,0B7h / jz fail
MUTEX = (0x124F9, bytes.fromhex("7409"), bytes.fromhex("9090"))

# Skip the fatal low-VRAM warning after cmp ebx,14000000h (320 MiB).
# File offset 0xF5811, 73 -> EB.
# The branch still targets 0x106422, which returns the detected size.
MEMORY_CHECK = (0x106411, bytes.fromhex("730f"), bytes.fromhex("eb0f"))

# Missing-server fatal error, reached only after both server and replay
# options were absent. Replace the push+call with jmp + nops when embedding.
DEFAULT_SERVER_HOOK = (0x1EB25B, bytes.fromhex("6890a99f00e81b83f2ff"))
DEFAULT_SERVER_OFFSET = 420  # immediately after the snapshot upload code
DEFAULT_SERVER_RETURN = 0x1EAE2D
DEFAULT_SERVER_OPTION = 0xA9C550


# network_client::try_send_all, the one-time read of the option object
# 0xAA19F8 (-hash_check_interval_in_ms) into the static 0xA2B393C:
# mov dword [esp+18h],64h (the default, kept when the key is absent) -> 32h.
# The whole instruction is checked; only the imm32's low byte changes.
HASH_INTERVAL_VA = 0x27CC4F
HASH_INTERVAL = (HASH_INTERVAL_VA, bytes.fromhex("c744241864000000"), bytes.fromhex("c744241832000000"))
HASH_INTERVAL_BYTE_VA = HASH_INTERVAL_VA + 4  # the one byte that differs
HASH_INTERVAL_MS = 50                         # = one tick

# game_state_history_item::hash (0x325150) serializes the world into a stack
# buffer with no allocator: `mov eax,8000h` / call _alloca_probe_16 at
# 0x325176, the mutable_buffer {0, esp, capacity, 0} with `mov [ebp-0Ch],
# 8000h` at 0x32519D. A world past it asserts in mutable_buffer::reallocate
# (0x7AB70, "mutable buffer overflow"): a 10v10 match's world reached 33.3 KB
# (rev47's dump). Both 0xF000 (patch 98, client_patch.md section 3.66): what the
# upload's u16 total holds, 128 chunks of 480 (under the packet pool's guard);
# on_hash_mismatch takes 0x10000 bytes of the same thread's stack (0x325DE5).
# Numbers, no relocation under them.
WORLD_BUFFER_SIZE = 0xF000
WORLD_BUFFER = (
    (0x325176, bytes.fromhex("b800800000"), b"\xb8" + struct.pack("<I", WORLD_BUFFER_SIZE)),
    (0x32519D, bytes.fromhex("c745f400800000"), bytes.fromhex("c745f4") + struct.pack("<I", WORLD_BUFFER_SIZE)),
)
# The 0xE8 handler (process_dynamic_match_info 0x27BFF0) unpacks a packed
# world into a stack buffer of the same kind: `mov eax,8000h` / call
# _alloca_probe_16 at 0x27C059, and `mov eax,8000h` at 0x27C07C, the
# capacity it gives the codec's decompress ([ebp-0Ch]) and the
# mutable_buffer ([ebp-1Ch]). Both 0xF000 too, so the server keeps every
# world packed (COMPRESSED_SNAPSHOT_BUFFER): a raw world of 0x8000 bytes or
# more is 66 to 123 parts, each holding a pool packet until it completes.
WORLD_UNPACK = (
    (0x27C059, bytes.fromhex("b800800000"), b"\xb8" + struct.pack("<I", WORLD_BUFFER_SIZE)),
    (0x27C07C, bytes.fromhex("b800800000"), b"\xb8" + struct.pack("<I", WORLD_BUFFER_SIZE)),
)

# sign_in_on_connected 0x3807D0 builds the 12-byte version field of the first
# login message on the stack at [esp+20h]: eight zero bytes, "0.26" at +0,
# "g0" at +4, the string's own zero at +6 (through cl, read here) and a zero
# at +6 again (`mov [esp+26h],al`, 0x38087B); four more zero bytes follow in
# the message. mov cl,[9DAE9Eh] -> mov byte [esp+27h],REVISION / nop.
# The base relocation of the address (0x380864) is disabled with the rest.
# 0: an exe without this patch (the download of 2026-10-12). 1: the patches
# above and the revision field. 2: adds the optional embedded-server patch.
# 3: adds the battery rule patch below, the first that changes what a match
# computes: a game of revision 3 and an older one part at a team's last
# battery (match.md section 26). 4: adds the two start-up patches below
# (a Documents folder the game may not write to); a match is not affected.
# 5: adds the late join below. A game with it and one without never play
# together: the world they keep and the packets they send differ. With it
# goes the game that goes on without the focus (RUN_UNFOCUSED).
# 6: adds the three faults of a match that takes players in (the hud's
# lists made again, BOX below, REMOVE_MODEL below). A game of 5 in a match
# can still be killed by a newcomer, so a server that takes players into
# matches asks for 6. 5 and 6 compute a match alike and play together.
# 7: a slot's grenades and traps go in front of the list the world is saved
# by, whenever the slot is bound (late_join_026g.asm, bind_slot_reserved),
# and into the states a game rolls back to (late_join_install_026g.c). In 5
# and 6 a player with a grenade or a trap in a kit who was taken into a
# match being played was never let in. The order of the world's game
# objects is another one than 5 and 6 keep: a game of 7 and an older one
# part as soon as two players' grenades are not as they began, so a server
# asks for 7.
# 8: the game's clock is brought to the match clock at 30 % instead of 5 %
# (CLOCK_FACTOR below). Nothing a match computes: 7 and 8 play together,
# and the match server times its corrections by the revision a game says.
# 9: the statistics handler keeps the scoreboard's score of all twenty
# places (LATE_JOIN_PATCHES, start_match). In 5 to 8 a newcomer's score was
# added again at every rollback over its events, and its row showed a
# score of an earlier match until its first. And the hud draws the team
# points while a match counts down (PREGAME_PROGRESS); the original kept
# the last match's until play began. Neither is saved in the world or
# hashed: 7, 8 and 9 play together.
# 10: every spawn gives each weapon of the new kit a random state every game
# works out alike (WEAPON_RANDOM below). In 9 and before a game that loaded
# a world during a match kept the other kits' weapons at the constructor's
# 1, and a respawn into such a kit put it out of step at once. What a match
# computes changes from a match's first spawn: a game of 10 and an older one
# part there, so a server asks for 10. With it, a game's first world of a
# match puts each place's input and kit choice where their time puts them in
# the place's lists, the kit choice being the one the world has made for the
# next spawn (FIRST_LOAD below): in 9 and before a newcomer could respawn a
# player in another kit than the other games did.
# 11: Team Deathmatch's rule counts a death after its own end (TDM_DEATHS
# below). In 10 and before a rollback over the deciding death left the
# rule's completion time set, the replay skipped the death, and one dead
# player of the team that was out stayed in the alive mask: the match the
# server reads never ended before the time limit. What a match computes
# changes at the first death after a team is out: a game of 11 and an
# older one part there, so a server asks for 11. With it, a field-of-view
# setting (FOV_PATCHES and FOV_PROJECTION_HOOK below): uro_fov, from 50 to
# 100 (the Settings' Gameplay slider, patch 83), which the camera's angle
# follows unaimed; through a scope the angle is the original's. A camera is
# not in what a match computes. And a battery under the floor one stands
# on can be picked up (patch 23, now the Rust use_scan): a use is in what a match computes,
# so this too parts a game of 11 from an older one.
# Also in 11, for the replay viewer (docs/notes/replay_sur.md): a replay's
# camera follows the player it is on into another kit (REPLAY_REATTACH
# below; a replay watched in first or third person died at that player's
# first respawn into another kit), a weapon's full sound queue drops the new
# sound (SOUND_QUEUE below; a replay died about 50 s after a seek), and a
# replay's seek empties the weapons' sound queues (SEEK_CLEAR below; sounds
# played late after a seek). Nothing a match computes: no revision of their
# own (owner, 2026-10-15).
# 12: the resources.db signature is not checked at all (DB_SIGNATURE below):
# a retail archive and one with new files both start the game; the game
# mounts resources.db.patch_<n> over resources.db (MOUNT_PATCHES below); and
# the sign-in reports whether %TEMP%\shell_32.dll exists (STALE_DLL below),
# in byte 8 of the version field. Nothing a match computes: 11 and 12 play
# together. (Owner, 2026-10-16: this build is revision 12. The numbers 12
# to 14 were used while it was written, never released: a 12 that started
# only with a resources.db Skhid's key signed, a 13 that added the
# shell_32.dll report to it, a 14 with the signature skip and the patches.)
# 13: the transparent effects (forward_default) scroll their textures as in
# 0.29 when a material asks for it (FORWARD_SCROLL_HOOKS below). Rendering
# only, nothing a match computes: 12 and 13 play together.
# 14: "Watch replay" from the lobby's History (REPLAY_LINK below): the lobby's
# link callback starts updater_skhid.exe with a link of the one form
# `replay <id> <token> <sha256> <size>` and opens nothing else, where the
# original opened any text the server sent with ShellExecute. Nothing a match
# computes: 11 to 14 play together. A server sends a replay link only to a
# game that says 14 or more (an older one would open the text as a file).
# 15 and 16: 14 with the revision byte alone changed (releases that needed a
# number above the live one). After 16 each release has the live exe's + 1,
# and README.md's revision table has its row, which the release writes.
#
# The revision of the last release. The release sets it (release/publish,
# its "Release revision <n>" commit), never a feature change: a release
# builds with --revision=<n>, the live exe's + 1, which changes the revision
# byte alone, and records <n> here once it went out.
REVISION = 116
# The first revision whose default build takes the lobby's replay link
# (REPLAY_LINK): the server's replay rule asks for it
# (session::v026g::replays::MIN_REVISION).
REPLAY_LINK_REVISION = 14
# What a full build without the late join says (--no-late-join, and every
# --cave=hash-mismatch build): the players' download before revision 5.
REVISION_WITHOUT_LATE_JOIN = 4
REVISION_VA, REVISION_ORIGINAL = 0x380862, bytes.fromhex("8a0d9eae9d00")


def revision_site(revision):
    """(address, the original's bytes, `mov byte [esp+27h],revision` / `nop`)"""
    return REVISION_VA, REVISION_ORIGINAL, bytes([0xC6, 0x44, 0x24, 0x27, revision, 0x90])


REVISION_SITE = revision_site(REVISION)

# gather_victory_items_rule_core's container event handler 0x313A50:
# `cmp dword [ecx+15Ch],-1` / `jnz 313B3Bh` (an event after the completion
# is not counted) -> the jnz becomes nops;
GATHER_EVENTS = (0x313A62, bytes.fromhex("0f85d3000000"), b"\x90" * 6)
# `mov [ecx+15Ch],edx` / `mov byte [ecx+160h],0` / `ret 0Ch` (at the
# completion no container can be used any more) -> the mov byte becomes nops.
GATHER_LOCK = (0x313B34, bytes.fromhex("c6816001000000"), b"\x90" * 7)
GATHER = (GATHER_EVENTS, GATHER_LOCK)

# tdm_rule_core's death handler 0x316090 (event 1): `cmp dword
# [esi+12Ch],-1` / `jnz 3161DDh` (once the rule has set its completion time,
# +12Ch, no death is counted: not the ticket, not the player's leaving the
# alive mask) -> the jnz becomes nops, as for the battery rule above. The
# completion time is not serialized (the constructor's 0x31601D is the only
# write of -1), so a rollback over the death that completed the rule keeps
# it, and the replay of that death is skipped (match.md section 37).
TDM_DEATHS = (0x3160F1, bytes.fromhex("0f85e6000000"), b"\x90" * 6)

# camouflage_decal_texture_type_baker_cook::check_loaded_baked_texture
# 0x131B40 (`ret 0Ch`: the baker, the loaded resource, the path) looks the
# path up in the baker's list (baker+230h begin, +234h end; 124h a record:
# the path's buffer_string, +114h CRC, +118h size, +11Ch age, +120h "a load
# is under way"). Not found: `cmp byte [226091Dh],0` (the assertion's
# "ignore" flag) / `jnz 131C73h`, else the fatal assertion "Saved baked
# texture %s not found" at 0x131C58 and `int3` at 0x131C72. 0x131C73 lets
# the resource go and returns false, which on_baked_texture_loaded
# (0x12DB40) answers with "Texture %s is corrupted!" and result_requery,
# as for a CRC that differs. jnz -> jmp: the flag test is kept, unused.
BAKED_TEXTURE_MISSING = (0x131C1E, bytes.fromhex("7553"), bytes.fromhex("eb53"))

# The memory arena "ai": a static initializer (0x1E8B50) makes the doug_lea
# arena 0xA967D8 (vtable 0x9E68DC at 0x1E8C60) and registers it in the
# arenas' list at [0xA808FC] with 0xE21C0: {allocator, ?, size (u64),
# base, name} on its stack, the size `mov dword [esp+18h],40000h` at
# 0x1E8CCB (256 KiB), the name "ai" (0x9FA4E0) at 0x1E8CDB. Its one user
# is ai::fsm (append_transition 0x38C970: 0x28 bytes a transition,
# pop_state, generalized_action): the weapons' state machines of every
# player object. Full: memory_doug_lea_allocator.cpp:53 "not enough memory
# for arena [ai]" (out_of_memory_with_crash 0xE4D70). 4 MiB; a number,
# no relocation under it.
AI_ARENA_VA = 0x1E8CCB
AI_ARENA_SIZE = 0x400000
AI_ARENA = (AI_ARENA_VA, bytes.fromhex("c744241800000400"), bytes.fromhex("c744241800004000"))

# Patch 260: the "engine" arena is 512 KiB, not 64. engine_world's constructor
# (0x13660) registers it right before "render": the allocator 0xA7B688, its
# size `mov dword [esp+0D8h],10000h` at 0x13A58, its name 0x9DB588 "engine"
# (0x13A71), register_allocator at 0x13A7C. vostok::resources::
# query_mount_archive (0xE7EF0) takes 3E0h bytes from it for every archive
# mounted (0xE7F11..0xE7F18, kept for the run), so resources.db and 63
# patches fill the 64 KiB and the next mount ends the game at its start (`not
# enough memory for arena [engine]`, out_of_memory_with_crash; met 2026-11-29
# on a local setup with 63 patch files, 64 344 bytes used). 512 KiB holds the
# 255 patches patch 27 mounts at most (256 x 3E8h bytes with the allocator's
# header, 250 KiB) twice over. A number, no relocation under it.
ENGINE_ARENA_SIZE = 0x80000
ENGINE_ARENA = (0x13A58, bytes.fromhex("c78424d800000000000100"),
                bytes.fromhex("c78424d8000000") + struct.pack("<I", ENGINE_ARENA_SIZE))

# Patch 161: the arena an upgraded item's config is rebuilt in.
# configs::create_binary_config_buffer (0x358AA0; its one caller the item
# config cook, 0x2F1E1B) builds the config's items, with the upgrades'
# modifications applied, in a stack arena "create_binary_config_buffer:
# items": `mov eax,4000h` / `call _alloca_probe` at 0x358AA8, then
# base_allocator::initialize (0xE53B0) with `push 4000h` at 0x358ABC. The
# allocator (vtable 0x9E7E54) is a bump of its pointer and nothing else
# (0xEFC80: no bound, no header; its free 0x2DED60 returns), so past 16 KiB
# the items run over the function's own frame (the 587-entry KS-23M with a
# camouflage and decals, 2026-11-01). An item is 24 bytes, a table or list
# 12 more (construct 0x3584E0: 0x35873B, 0x358772), and an added value (a
# type 3 modification) one item more in its table (0x358713): each fitted
# module adds one, and six guns' configs are within 5 entries of what 16 KiB
# holds with a camouflage and decals. 64 KiB: the function takes 0x50000 of
# stack after it anyway (0x358B1B, 0x358B25) and an engine thread's stack is
# THREAD_STACK_MIB. Numbers, no relocation under them.
ITEM_CONFIG_ARENA = 0x10000
ITEM_CONFIG_ARENAS = (
    (0x358AA8, bytes.fromhex("b800400000"), b"\xb8" + struct.pack("<I", ITEM_CONFIG_ARENA)),
    (0x358ABC, bytes.fromhex("6800400000"), b"\x68" + struct.pack("<I", ITEM_CONFIG_ARENA)),
)

# The game world's sound scene (game_world::load 0x1F8CA0, its
# sound_scene_creation_params on the stack: proxies [ebp-10h], propagators
# [ebp-0Ch]) has 512 sound instances and 196 propagators (one a layer of a
# playing composite: a shot is 2 to 13). A propagator lives its layer's
# start delay plus its length; the ported guns' shot layers include
# 9.2 to 9.9 s tails, so automatic fire takes all 196 in seconds, and every
# new sound gets none (create_sound_propagator 0x5D2A0 returns 0, the sound
# is never heard). 1024 of each: 0x400 x (90h + 50h) bytes from the
# scene's unmanaged allocation, 224 KiB in all. Numbers, no relocation.
# Patch 96 (docs/notes/sound_voices.md); it also hands voices on
# (sound_voices.rs).
SOUND_INSTANCES = 0x400
SOUND_POOLS = (
    (0x1F8DB6, bytes.fromhex("c745f000020000"), bytes.fromhex("c745f0") + struct.pack("<I", SOUND_INSTANCES)),
    (0x1F8DBD, bytes.fromhex("c745f4c4000000"), bytes.fromhex("c745f4") + struct.pack("<I", SOUND_INSTANCES)),
)

# Patch 491: the render's vertex pool, 28 chunks of 4 MiB where the game has
# 22 (resource_pools::allocate_geometry_pool 0x11AA10: `push 0` / `push
# 400000h` / `push 16h`, hw_buffer_pool's is_index, chunk bytes and count;
# client_patch.md section 3.88). London (v0.42) with a lobby scene kept
# loaded and ten players' skins asks for 1 to 8 MiB more than 88: each
# buffer the full pool refused was "No enough memory in vertices pool", an
# error, and a D3D11 buffer of its own (597 lines in three of the owner's
# 100 live games of 2026-12-12..22). resource_pools::initialize (0x11A250)
# takes the pools' bytes, which allocate_geometry_pool sums from the chunks
# it made, out of the streamed textures' budget: 24 MiB less of it, the
# video memory in all the same. A number, no relocation. The index pool
# (20 chunks of 1 MiB, 18.3 MiB at the most seen) is as it was.
VERTEX_POOL_CHUNKS = 28
VERTEX_POOL = (
    (0x11AA74, bytes.fromhex("6a16"), bytes([0x6A, VERTEX_POOL_CHUNKS])),
)

# Patch 492: torrent_client::change_upload_speed_limit_impl (0x374050) sends
# the seeding pipe its message 1Eh and tests pipe::send's error code the
# wrong way round (`cmp esi,ebp` / `jnz` past the log at 0x37411F, EBP 0): it
# wrote "Can't change upload speed limit to value %d. Error code: [%d]", an
# error, when the send succeeded (code 0) and nothing when it failed. `jz`:
# the line for a failed send, with its code. A relative jump, no relocation.
UPLOAD_LIMIT_LOG = (
    (0x37411F, bytes.fromhex("0f85b5000000"), bytes.fromhex("0f84b5000000")),
)

# Patch 498: three warnings of the game's log whose cause is a constant in the
# code (docs/notes/log-errors.md). No relocation in any.
# - game_world::set_game_project (0x1F83D0) asks for the map's portal system
#   (class 74h) saying it may not fail; the cook (0x1390C0) fails it for a map
#   whose project has no `portal_system`, 282 of the 292 live ones, and
#   on_portal_system_loaded (0x1F91D0) then does nothing. Its `push 1` is
#   query_resources' assert_on_fail, 0 where the engine asks for what may not
#   be there (0x3DFF8C, 0x3E0BB1, 0x3BE51D): "cook of 'unused string' failed"
#   at every start of a match.
# - the key handlers of the player (0x23FE00) and of the free camera (0x2494D0)
#   run the console commands serialize_player_state and
#   deserialize_player_state for actions 37h and 38h; the second's default key
#   is P, the voice key. This build has neither ("unknown command"). The two
#   jumps go past both: the actions are nobody's, as every other one here.
# - eight lines of the login and lobby links end "%s\r\n" though the log ends
#   its lines itself: an empty line of the same colour after each. The two
#   bytes are 0.
LOG_CAUSES = (
    (0x1F85BC, bytes.fromhex("6a01"), bytes.fromhex("6a00")),
    (0x23FE52, bytes.fromhex("7416"), bytes.fromhex("7435")),
    (0x23FE56, bytes.fromhex("7531"), bytes.fromhex("eb31")),
    (0x249512, bytes.fromhex("7416"), bytes.fromhex("7431")),
    (0x249516, bytes.fromhex("752d"), bytes.fromhex("eb2d")),
)
LOG_LINE_ENDS = tuple((va, b"\r\n\0", bytes(3)) for va in (
    0xA22113, 0xA222E1, 0xA22477, 0xA22883, 0xA22C96, 0xA22DF4,
    0xA2ACE2, 0xA2CA22,
))

# Patch 494 (rust/patches/src/stale_sounds.rs): sound_instance_proxy_internal::
# tick (0x5B470) makes a new propagator (state 3) propagate (0), adds it no
# time and writes its elapsed 0 again (`mov [edi+24h],edx`, 0x5B521), which
# its constructor wrote (0x5CB22) and nothing else sets before. A nop: the
# elapsed a sound played late starts with stays, whatever the sound thread's
# first tick measures. No relocation.
NEW_PROPAGATOR_ELAPSED = (
    (0x5B521, bytes.fromhex("895724"), bytes.fromhex("0f1f00")),
)

# Patch 37: the resource arenas' floor when the command line has none.
# minimum_resources_memory_size defaults to 336 MiB before the native u64
# multiplication by MiB; its explicit numeric path jumps over this
# immediate. 768 MiB, what the launcher and the scripts pass. A number, no
# base relocation. (Patch 37 also made the multithreaded arena's default 768
# MiB, at 0xE100F; patch 129 below replaced that.)
MEMORY_DEFAULT_MIB = 768
MEMORY_DEFAULTS = (
    (0xE9985, bytes.fromhex("b850010000"),
     b"\xb8" + struct.pack("<I", MEMORY_DEFAULT_MIB)),
)

# Patch 124: two fixed arenas' defaults, for a match load of many baked
# camouflages and decals (rev54 test, 19 decorated bots: 0 of 4 loads got
# through the stock sizes, 3 of 3 with these as options). The full arena
# still ends the game in out_of_memory_with_crash.
# - "resources helper allocator": memory::preinitialize (0xE0F20) stores the
#   default in bytes, 8 MiB, as the output of
#   command_line::key::is_set_as_number<u32> (0x141B0) for the key
#   rh_allocator (0xA80380); a value given is MiB, `shl eax,14h`. 32 MiB.
# - "render": engine_world's constructor (0x13660) has the default in MiB,
#   224, in EDI before is_set_as_number<u32> for render_allocator
#   (0xA7C088); a value given is raised to at least 224 (the cmp at
#   0x13AA7, kept), then times 1 MiB. 320 MiB.
# Numbers, no relocation under either. The engine takes the fixed arenas'
# total out of the address space before it sizes the rest (the resource
# arenas keep their 768 MiB floor, patch 37).
ARENA_HELPER_MIB, ARENA_RENDER_MIB = 32, 320
ARENA_DEFAULTS = (
    (0xE1099, bytes.fromhex("c744241000008000"),
     bytes.fromhex("c7442410") + struct.pack("<I", ARENA_HELPER_MIB << 20)),
    (0x13A95, bytes.fromhex("bfe0000000"),
     b"\xbf" + struct.pack("<I", ARENA_RENDER_MIB)),
)

# Patch 128: every engine thread's stack is 2 MiB, not 8. threading::spawn
# (0xE3770) gives spawn_internal (0xE0930) one fixed size, `mov edx,800000h`
# at 0xE37BA, for every thread it starts: splash, sound, network, logic,
# hdd, dvd, res_man, res_cook, process termination (the editor's and the
# test watcher's were not started in the game measured) and the task pool's
# 2 x min(32, cores) "task #n" (thread_pool::initialize 0xFC350, its spawn
# at 0xFC4F1). spawn_internal passes it to CreateThread with flags 0: on
# Windows the size is committed, and as it is above the exe's 1 MiB reserve
# it is the reserve too. Measured 2026-11-09 under Wine (19 bots, 777
# bakes): the deepest of the 57 stacks touched 536 KiB, 51 of 56 stayed
# under 64 KiB. The one frame above 2 MiB a players' game can reach is
# network_client::draw_match_stats (0x27F780, 5.8 MiB, the logic thread),
# drawn only with -net_stats on the command line, which nothing passes.
# platform::allocate_arenas' stack term (0xE98C6) is patch 129's.
# Since #3617 the size is a call (thread_stacks_026g.asm, thread_stack_size):
# the task pool's threads, spawn called from 0xFC4F1, get TASK_STACK_MIB; the
# named threads keep THREAD_STACK_MIB (the grass cook takes 16 bytes of stack
# a grass instance on a resource thread: 1.9 MiB at 120,000). The budget's
# term stays THREAD_STACK_MIB a thread, so the freed space stays free.
THREAD_STACK_MIB = 2
TASK_STACK_MIB = 1
THREAD_STACK_HOOKS = (
    (0xE37BA, bytes.fromhex("ba00008000"), "thread_stack_size", 0xE8),
)

# Patch 129: the global multithreaded arena (the allocator 0xA8001C,
# "global multithreaded") is at least 1024 MiB, whatever the command line
# says. memory::preinitialize (0xE0F20) presets the u32 that
# is_set_as_number<u32> (0x141B0) writes the key mt_allocator (0xA80150,
# "set maximum memory for global mt allocator, Mb") to, `mov dword
# [esp+10h],1000000h` at 0xE0FFA; absent (or not a number) the code then
# adds 360 MiB to that (376 MiB; patch 37 made it 768), given it is MiB,
# `shl esi,14h`. The preset becomes MT_ARENA_MIB and the two branches
# (0xE100B..0xE1019) one floor, `mov eax,400h` / `cmp esi,eax` / `cmovb
# esi,eax` / `shl esi,14h`: no key gives 1024 MiB, a value under 1024 (the
# -mt_allocator=768 of the launchers and scripts made before this patch)
# 1024, a larger one itself. EAX is free there: 0xE6690, called next, loads its
# own. The exe is the one owner of the number; no launch line names it.
# The arena is full at 795-800 of 805 MB in 2 of 6 bake-stress loads (19
# bots in live gear, 777 bakes, 2026-11-09).
# The arena is one of allocate_arenas' "engine(fixed)" sum (0xE98A0), with
# (threads x 2 + 8) x 8 MiB counted for the engine threads' stacks
# (0xE98C2..0xE98CB, `mov ecx,800000h` at 0xE98C6), before it sizes the
# resource arenas (their 768 MiB floor) and the video budget from the
# address space left. The term becomes THREAD_STACK_MIB, the size patch 128
# gives the stacks, so the budget counts the stacks there are:
# "engine(fixed)" changes by 256 - 6 x (2 x threads + 8) MiB (+160 on 4
# threads, -80 on 24). Limited by the address space, the budget moves by the
# opposite and stays above 1 GiB; limited by RAM (0xE8DC0: physical - kernel
# - fixed - 768 MiB), it drops by that on fewer than 18 threads, and the
# start's RAM check moves up by as much (README patch 129). The render reads
# the budget (device+1B0h) as thresholds (640 MiB, 1 GiB) for its automatic
# sizes. Numbers, no relocation under any.
MT_ARENA_MIB = 1024
MT_ARENA = (
    (0xE0FFA, bytes.fromhex("c744241000000001"),
     bytes.fromhex("c7442410") + struct.pack("<I", MT_ARENA_MIB)),
    (0xE100B, bytes.fromhex("84c0750881c600008016eb03c1e614"),
     b"\xb8" + struct.pack("<I", MT_ARENA_MIB) + bytes.fromhex("3bf00f42f0c1e6149090")),
    (0xE98C6, bytes.fromhex("b900008000"), b"\xb9" + struct.pack("<I", THREAD_STACK_MIB << 20)),
)

# replay_network_client's "is this place mine" (vtable 0x9FF344, slot +0x54
# at 0x9FF398) is 0x54E10, `xor al,al` / `ret 4`. The client respawn rule's
# kit change (0x2678E0) asks it and re-attaches the camera to the place's
# new kit object when it says yes, as the live client's 0x27B550 does for
# its own place; the replay never did, kept drawing the old kit's object as
# the one watched and gave the new one's weapon a HUD of 0 + 0x2E4
# (weapon::draw 0x24502B). The slot gets a thunk in the int3 padding after
# is_player_current 0x242A40 (the client in eax, the place on the stack,
# `ret 4`): `mov eax,ecx` / `jmp 242A40h`, so "mine" is "the place the
# camera is on". The slot keeps its base relocation.
REPLAY_REATTACH_THUNK = (0x242A69, bytes.fromhex("cc") * 7, bytes.fromhex("8bc1e9d0ffffff"))
REPLAY_REATTACH_SLOT = (0x9FF398, struct.pack("<I", 0x54E10), struct.pack("<I", 0x242A69))

# A weapon's delayed sounds (delayed_callbacks_queue<64>, weapon+9FCh:
# begin, end, capacity end; 0x38 bytes an item) are emptied by nothing but
# the weapon's destructor. Each id keeps one item for good and a chain of up
# to 2 or 4 waiting ones; a seek moves the game clock and leaves the queue
# as it was. Its add (0x2454A0: drain, then look for the id's chain) pushes
# without looking, and push_back (0x245AD0) asserts at 64 (0x245B32: seen
# in a replay, about 50 s after a seek). After the drain, at 0x2454C1, `mov
# eax,[esi]` / `mov ecx,[esi+4]` (esi = the queue) becomes a jump to the
# cave in int3 padding after a function that ends at 0x835A15: with the
# queue full it goes to 0x24569A, the game's own exit for a sound past its
# chain's cap (the same frame: it calls the functor with flag 0, which the
# sound player 0x297E20 takes as "do not play", and returns `ret 18h`; the
# queue is not touched); otherwise it does the two instructions and goes
# back to 0x2454C6. A weapon with a full queue drops its new sounds until it
# drains, where the game died. Sounds only: nothing a match computes.
SOUND_QUEUE_HOOK_VA, SOUND_QUEUE_RETURN, SOUND_QUEUE_DROP = 0x2454C1, 0x2454C6, 0x24569A
SOUND_QUEUE_CAVE_VA = 0x835A20
SOUND_QUEUE_PADDING = (0x835A16, 42)          # the int3 run the cave is in
SOUND_QUEUE_CAVE = (bytes.fromhex("8b4e04" "3b4e08" "7307" "8b06")
                    + bytes([0xE9]) + struct.pack("<i", SOUND_QUEUE_RETURN - (SOUND_QUEUE_CAVE_VA + 15))
                    + bytes([0xE9]) + struct.pack("<i", SOUND_QUEUE_DROP - (SOUND_QUEUE_CAVE_VA + 20)))
SOUND_QUEUE_CAVE_SITE = (SOUND_QUEUE_CAVE_VA, bytes.fromhex("cc") * len(SOUND_QUEUE_CAVE), SOUND_QUEUE_CAVE)
SOUND_QUEUE_HOOK = (SOUND_QUEUE_HOOK_VA, bytes.fromhex("8b068b4e04"),
                    bytes([0xE9]) + struct.pack("<i", SOUND_QUEUE_CAVE_VA - (SOUND_QUEUE_HOOK_VA + 5)))

# vfs::mounter::finish 0x469F0, the last step of every mount: `mov
# eax,[eax+34h]` (the mount's root) / `test eax,eax` / `jnz 46B0Fh`, then
# for a mount without a root `xor ecx,ecx` / `jmp short 46B12h`, which goes
# on to call file_system.on_mounted(NULL) -> `jmp short 46B36h` (the
# function's end) / two nops. A mount has no root when it failed, as the
# user folder's does when it is not there and cannot be made;
# resources_manager::on_mounted 0xF9A80 reads the node's flags at
# +30h without looking (client_patch.md section 3.10).
MOUNT_NO_ROOT = (0x46B0B, bytes.fromhex("33c9eb03"), bytes.fromhex("eb299090"))
MOUNT_NO_ROOT_END = 0x46B36

# The initializer of the option object -record_journal (0xA9D628):
# `push 0A9D628h` / `mov eax,9DB51Ch` ("1") / `call 0DDFF0h`. The imm32
# becomes the address of the exe's own "0" literal, the one the initializers
# of other options give in the same three instructions (0x84CF92, 0x84E4F2,
# 0x853B02). The journal is made by journaling 0xEB310 when
# the option reads as set (game start, 0x1F69B2); with "0" it does not, and
# -record_journal=1 still makes one. Only the imm32 is checked and
# changed, and its base relocation stays as it is: the new value is an
# address of the image too.
JOURNAL_DEFAULT_VA = 0x851CC7                 # the `mov eax,imm32`
JOURNAL_DEFAULT_ON, JOURNAL_DEFAULT_OFF = 0x9DB51C, 0x9DBF0C
JOURNAL_DEFAULT = (JOURNAL_DEFAULT_VA, b"\xB8" + struct.pack("<I", JOURNAL_DEFAULT_ON),
                   b"\xB8" + struct.pack("<I", JOURNAL_DEFAULT_OFF))
JOURNAL_OPTION = 0xA9D628

# game_world_core::on_hash_mismatch, 0x47B bytes of code + 5 int3 of padding
HASH_MISMATCH_VA, HASH_MISMATCH_SIZE, HASH_MISMATCH_REGION = 0x325A60, 0x47B, 0x480
HASH_MISMATCH_SHA256 = "f757a41458ada034433e7476bb47447a433c7c0a33f5b403cd4168e0688a040c"

# The new section of --cave=section, right after .reloc.
SECTION_NAME = b".srp\0\0\0\0"
SECTION_RVA = 0xA415000                       # = the original SizeOfImage
SECTION_VA = IMAGE_BASE + SECTION_RVA         # 0xA425000, the CAVE of the .section.bin
SECTION_CHARACTERISTICS = 0x60000020          # code, execute, read (as .text)

CAVES = {"section": SECTION_VA, "hash-mismatch": HASH_MISMATCH_VA}

# vostok::crypt::verify_sign 0x13310, after the survarium.com certificate
# was found and its chain check (CERT, 0x12A10) passed: `mov eax,esi` /
# `call 12CB0h` (verify_sign_impl: eax = the certificate's context, four
# cdecl arguments: the file table, its size, the signature, its size; 0 for
# a good signature) / `add esp,10h` / ... / `mov ebx,eax`, verify_sign's
# result, which the mounter tests (0x432DD: 0 mounts, any other value is
# "Resources archive is corrupted"). The call becomes `xor eax,eax` and
# three nops: no signature is checked; the `add esp,10h` after it still
# takes the four arguments off. The call's rel32 holds no address: no base
# relocation is under it.
DB_SIGNATURE_VA, DB_SIGNATURE_IMPL = 0x135D3, 0x12CB0
DB_SIGNATURE = (DB_SIGNATURE_VA, bytes.fromhex("e8d8f6ffff"), bytes.fromhex("31c0909090"))

# resources.db's patches (patch 27, client_patch.md section 0.2). The game
# mounts one archive at start: the start-up (0x14E8A) makes a
# mount_by_config_helper (0xE7D20) for "resources", whose query_db (0xE7D90)
# formats "../../%s.db" and calls query_mount_archive (0xE7EF0: esi = the
# allocator; the virtual path, the file table's path, the archive's path,
# the descriptor, the callback, cdecl) once, at 0xE7E3E. Its callback,
# on_mounted_resources (0x147E0, the only one: its one reference is the
# bind at 0x14E34), keeps the mount in engine_world+2D4h (m_resources_mount;
# +2C0h is the shaders' masks) and goes on with the start-up. The call at 0xE7E3E calls mount_all of mount_patches_026g.asm
# (MOUNT_PATCHES_OFFSET of `.srp`, after the upload code and the default
# server's stub and name, before the pickup code) instead; the first six bytes of 0x147E0 (`push ebp` / `mov ebp,esp` /
# `and esp,-8`) jump to its on_mounted and a nop. What the code does: the
# .asm's head. Neither site holds an address: no base relocation is under
# them. The code keeps its state at MOUNT_STATE_OFFSET of the late join's
# state page (the late join's own state is its first 60 bytes); the .bin
# ends with the address it was assembled for, which build() checks. A patch
# is numbered by the patch revision that brought it, a byte: n = 1..255,
# each that is there, in order.
MOUNT_PATCHES_OFFSET = 0x400
MOUNT_PATCHES_VA = SECTION_VA + MOUNT_PATCHES_OFFSET
MOUNTED_OFFSET, MOUNT_ALL_OFFSET = 0, 0x88      # the .asm's two entries
MOUNT_STATE_OFFSET = 0x800
MOUNT_MAX_PATCHES = 255
MOUNT_STATE_SIZE = 8 + 4 * (1 + MOUNT_MAX_PATCHES) + MOUNT_MAX_PATCHES
# The patches an exe requires (patch 49, README; client_patch.md section 3.46):
# a missing resources.db.patch_<n> whose bit is set stops the game at its
# start with the "Cannot open resources.db.patch_<n> (error 2)" fatal, as
# one that cannot be opened. The bitmap (bit n of byte n/8) is the .asm's
# `needed`, the MOUNT_REQUIRED_SIZE bytes before the state's address at the
# .bin's end, right after the "Cannot open" text (release/lib.sh's
# exe_required_patches finds it so). build() writes it; the checked-in .bin
# holds zeros, and a build without required_patches requires none. A
# release passes its offered-patch list's numbers (release/build-zip), so
# its exe never runs on older content than its server offers.
MOUNT_REQUIRED_SIZE = (MOUNT_MAX_PATCHES + 1) // 8
MOUNT_UNREADABLE = b"Cannot open resources.db.patch_%u (error %u). Please run the Skhid launcher again.\0"
MOUNT_QUERY_VA, MOUNTED_VA = 0xE7E3E, 0x147E0
MOUNT_QUERY_MOUNT_ARCHIVE = 0xE7EF0
MOUNT_QUERY = (MOUNT_QUERY_VA, b"\xE8" + struct.pack("<i", MOUNT_QUERY_MOUNT_ARCHIVE - MOUNT_QUERY_VA - 5),
               b"\xE8" + struct.pack("<i", MOUNT_PATCHES_VA + MOUNT_ALL_OFFSET - MOUNT_QUERY_VA - 5))
MOUNTED = (MOUNTED_VA, bytes.fromhex("55" "8bec" "83e4f8"),
           b"\xE9" + struct.pack("<i", MOUNT_PATCHES_VA + MOUNTED_OFFSET - MOUNTED_VA - 5) + b"\x90")

# UV scrolling for the transparent effects (patch 28, README; client_patch.md
# section 3.26): forward_scroll_026g.asm at FORWARD_SCROLL_OFFSET of `.srp`,
# after the replay's seek code and before the shell_32.dll check, three
# entries the three jumps below go to. effect_fstage_default_materials::
# compile (0x1D8F40): at 0x1D90DC (`mov dl,[esp+56h]` / `mov esi,[ebp+10h]`,
# after use_angle_depended_attenuation is read, before compile_begin at
# 0x1D9126) the switch use_uv_scrolling sets bit 6 of the shader
# configuration's byte 0Ch, unless use_sequence is on; at 0x1D94CB (`mov
# cl,[esp+57h]` / `and cl,3`, where both ends of the uv distortion's block
# meet) that bit sends uv_scrolling_parameters0/1 with set_constant<float4>
# (0x1A8900), as 0.29's compile does and as 0.26g's g_stage does (0x1E0815).
# renderer_context's constructor (0x148570): at 0x14990F (`mov
# [esp+2Ch],edi` / `lea esi,[ebx+123Ch]`, after its last
# register_constant_binding, scene_time's) the constant scene_slomo is bound
# to a 1.0 in the code. No site holds an address: no base relocation is
# under them. The .bin ends with the address it was assembled for, which
# build() checks. Rendering only: nothing a match computes reads any of it.
FORWARD_SCROLL_OFFSET = 0xB00
FORWARD_SCROLL_VA = SECTION_VA + FORWARD_SCROLL_OFFSET
FORWARD_SWITCH_OFFSET, FORWARD_CONSTANTS_OFFSET, SCENE_SLOMO_OFFSET = 0, 0x40, 0x100   # the .asm's entries
FORWARD_COMPILE_VA = 0x1D8F40
RENDERER_CONTEXT_VA = 0x148570
FORWARD_SWITCH_HOOK = (0x1D90DC, bytes.fromhex("8a542456" "8b7510"), FORWARD_SWITCH_OFFSET, 0xE9)
FORWARD_CONSTANTS_HOOK = (0x1D94CB, bytes.fromhex("8a4c2457" "80e103"), FORWARD_CONSTANTS_OFFSET, 0xE9)
SCENE_SLOMO_HOOK = (0x14990F, bytes.fromhex("897c242c" "8db33c120000"), SCENE_SLOMO_OFFSET, 0xE9)
FORWARD_SCROLL_HOOKS = (FORWARD_SWITCH_HOOK, FORWARD_CONSTANTS_HOOK, SCENE_SLOMO_HOOK)

# sign_in_on_connected 0x380800, where it finishes the 12-byte version field
# (section 6 of client_patch.md): `mov [edi+8],eax` (bytes 8..11, eax 0) /
# `mov [edi+0Ch],dl` (the EULA byte). Both become a call of
# stale_dll_026g.asm and a nop; the code there does both after its check,
# with the result in byte 8. It sits at STALE_DLL_OFFSET in the first page
# of `.srp`, after the replay's seek code (SEEK_CLEAR_OFFSET; 0xC00 to
# 0xE00 held the never-released first revision 12's signature code); build() checks that they do not
# overlap. The two instructions hold no address: no base relocation is
# under them.
STALE_DLL_VA = 0x380889
STALE_DLL_OFFSET = 0xE00
STALE_DLL_ENTRY = SECTION_VA + STALE_DLL_OFFSET
STALE_DLL = (STALE_DLL_VA, bytes.fromhex("894708" "88570c"),
             b"\xE8" + struct.pack("<i", STALE_DLL_ENTRY - STALE_DLL_VA - 5) + b"\x90")

# A kit chosen before the match starts is played at once (patch 31, README;
# client_patch.md section 3.29; the rules: docs/notes/kit-change-before-start.md):
# kit_change_026g.asm at KIT_CHANGE_OFFSET of `.srp`, after the shell_32.dll
# check and before the late join, four entries, and nops at one site.
# - The respawn rule's tick (0x316820, slot +50h of every respawn rule's
#   vtable; `push ebp` / `mov ebp,esp` / `sub esp,34h`) jumps first to
#   kit_change: while the time rule's state (core+18FE4h) is 1 or 2, a place
#   whose next kit (place+0Dh, the relayed kit choice as the place's tick
#   0x321790 took it) is another than the kit in use (place+0Ch), whose
#   player is alive and in the world, and whose statistics record is all
#   zero (no event of any kind, no damage taken from a player), is taken out
#   of the world (vtable+24h, 1) and spawned (rule vtable+5Ch) with a respawn
#   point of its feet (player+43Ch), its yaw (+490h) and what is left of its
#   invulnerability (damage model+32Ch), as the tick does for a place it
#   respawns. No death and no respawn time. In the builds with the late
#   join it ticks before the places (tick list 0 by key: the late join's
#   binds key the places (place+1) << 16, the rules have the core's counter
#   from 0) and the time rule after both (list 1, 0x2D1E3F): a choice for a
#   tick is played at the next one, a switch is of a tick before play or of
#   the tick whose time rule begins play, before that rule's change, and a
#   choice for the tick a dead player respawns in is its next life's. Every
#   input it reads is in the world, so every game and
#   every replay of a tick does the same; what a match computes changes from
#   the first such kit choice, so a release with it asks for its revision.
# - The client's view of a spawn into another kit (0x2678E0) sets the
#   player camera (`push 1` / `call 0x1F8200` at 0x26794D); it calls kit_view
#   instead, which sets the warmup's camera and input (0x1F8190) unless the
#   state the network client set the camera for (+1F1C60h, which the time
#   rule's tick changes, 0x267AA0 -> 0x27B1A0, for a tick first played) is 3,
#   as that change itself does.
# - game_world_ui (0x23B740, the local player's state): when the local
#   player becomes alive, `call 0x23A1A0` / `push 0` at 0x23B7DA (then
#   0x2383B0, which shows or hides the kits) jumps to ui_alive, which has
#   them shown while that state is not 3 and hidden when it is; at every
#   update `lea eax,[ebp+0D0h]` at 0x23B7FC calls ui_start, which does the
#   same for a live player.
# - the profile_changed callback hid the kits after a pick (`push 0` /
#   `mov eax,ebx` / `call 0x2383B0` at 0x233F28), and with them the hud's
#   cursor (0x23A930), which showing them again put back at the centre: the
#   nine bytes are nops (KIT_PICK). The kits stay shown, the cursor where it
#   is, for another pick, before the start and on the death screen; they
#   are hidden when the player becomes alive in play, as before.
# No site holds an address: no base relocation under them.
KIT_CHANGE_OFFSET = 0xEC0
KIT_CHANGE_VA = SECTION_VA + KIT_CHANGE_OFFSET
KIT_CHANGE_TICK_VA = 0x316820                 # player_respawn_rule's tick
KIT_CHANGE_SHOWN_STATE = 0x1F1C60             # network client: the state the camera is set for
KIT_CHANGE_HOOKS = (
    (KIT_CHANGE_TICK_VA, bytes.fromhex("558bec83ec34"), 0, 0xE9),   # the respawn rule's tick: kit_change
    (0x26794D, bytes.fromhex("6a01e8ac08f9ff"), 0xE1, 0xE8),        # the view of a kit change: kit_view
    (0x23B7DA, bytes.fromhex("e8c1e9ffff6a00"), 0xF9, 0xE9),        # the local player alive: ui_alive
    (0x23B7FC, bytes.fromhex("8d85d0000000"), 0x108, 0xE8),         # every update: ui_start
)
KIT_PICK = (0x233F28, bytes.fromhex("6a008bc3e87f440000"), b"\x90" * 9)   # a pick: the kits stay
# The same patch's camera before the start: warmup_look_026g.asm at
# WARMUP_LOOK_OFFSET of `.srp` (after the weapon preview's draw, before the
# shell_32.dll check) and warmup_limits_026g.asm at WARMUP_LIMITS_OFFSET
# (after the seek code, before the forward effect's scrolling); a state of
# 12 bytes at WARMUP_LOOK_STATE_OFFSET of the late join's state page (after
# the weapon preview's). The input world gives a mouse move to its handlers
# in their priority's order until one answers 1 (0x3B9F10): the game world's
# (game world+1F8h, priority 7) before the player's input handler (game
# world+4D58h, priority 10), whose warmup mode turns the warmup camera and
# moves it by the wheel (0x240200, 0x242200). The game world's
# on_mouse_move (0x25D0E0) moves the hud's cursor and answers whether the
# cursor is shown; the kits show it (0x2383B0 -> 0x23A930), so with them
# shown before the start the cursor took every move and the camera stood
# still. Its first four instructions (ten bytes) are a jump to warmup_look
# and five nops: while the kits are shown and the player's handler is in the
# warmup mode (+358h = 3, set by the warmup camera 0x1F8190 alone: before
# play), a move with a button held is a drag as the lobby camera's
# (0x283D30: its buttons 2, 5 and 7 at once; the left one past CLICK of
# moves, a click before), which goes on to the player's handler with the
# hud's pointer kept off the screen, put back at the drag's end; a move of
# the wheel goes on to it alone; any other move is the cursor's. process_
# warmup_mode's store of the pitch (`movss [esi+350h],xmm0` at 0x24225E,
# eight bytes) is a call of warmup_limits and three nops: the pitch within
# the lobby camera's +-60 degrees, the distance within its 1.5 and 4.6
# (0x283EF0). No base relocation under either site.
WARMUP_LOOK_OFFSET = 0xD40
WARMUP_LOOK_VA = SECTION_VA + WARMUP_LOOK_OFFSET
WARMUP_LOOK_HOOK = (0x25D0E0, bytes.fromhex("5356" "8bf1" "8b8e704b0000"), 0, 0xE9)   # on_mouse_move: warmup_look
WARMUP_LOOK_STATE_OFFSET = 0xE20
WARMUP_LOOK_STATE_SIZE = 12
WARMUP_LIMITS_OFFSET = 0xA98
WARMUP_LIMITS_VA = SECTION_VA + WARMUP_LIMITS_OFFSET
WARMUP_DRAG_END_OFFSET, WARMUP_LIMITS_ENTRY_OFFSET = 0, 0x20       # the .asm's two entries
WARMUP_LIMITS_HOOK = (0x24225E, bytes.fromhex("f30f118650030000"), WARMUP_LIMITS_ENTRY_OFFSET, 0xE8)   # the pitch's store
# And a mouse button held from before the start is not the player's until it
# is let go: warmup_keys_026g.asm at WARMUP_KEYS_OFFSET of `.srp` (after the
# suicide key, before the seek code), the buttons marked in a dword at
# WARMUP_KEYS_STATE_OFFSET of the late join's state page (after the warmup
# look's). The input world tells its handlers of each button each frame
# until one answers 1 (0x3B9D90): kind 0 and 2 when it goes down, 1 when it
# is let go, 2 at every frame it stays held; the game world's
# on_mouse_key_action (0x25CF60) takes them while the cursor is shown, the
# player's input handler queues each kind with the action (0x23FF50) and its
# play step takes the weapon's action at any kind (0x242460): a drag of the
# warmup camera still held at the start fired the weapon at the next frame
# and again at its release. Its first five instructions (ten bytes) are a
# jump to warmup_keys and five nops: a button pressed while the cursor is
# shown is marked, and while the cursor is not shown a marked button's kind
# 2 and its release are taken there, the release unmarking it. No base
# relocation under the site.
WARMUP_KEYS_OFFSET = 0x9A8
WARMUP_KEYS_VA = SECTION_VA + WARMUP_KEYS_OFFSET
WARMUP_KEYS_HOOK = (0x25CF60, bytes.fromhex("5556" "8bf1" "8b4c240c" "8b01"), 0, 0xE9)   # on_mouse_key_action: warmup_keys
WARMUP_KEYS_STATE_OFFSET = 0xE30
WARMUP_KEYS_STATE_SIZE = 4

# The camera on the death screen (patch 46, README; client_patch.md section
# 3.43; the rules: docs/notes/death-camera.md). A death leaves the player's
# input handler in the first person mode (on_player_death 0x1F28E0 sets no
# mode): update_camera (0x1F3480) gives the view's update (0x2422B0) the
# eyes' transform (player+44Ch), which it copies (modes 0 and 4); the kits
# and the cursor are shown, so the game world's handler takes every move and
# the wheel. death_camera_026g.asm, the first page of the code section `.srpc`
# (the page after the late join's state page, death_camera_va), has two
# entries: death_look (DEATH_LOOK_OFFSET), where WARMUP_LOOK_HOOK's jump goes
# instead of warmup_look, which it goes on to for every move but a dead local
# player's with the kits shown in the first person mode: a drag as patch 31's
# (its state, its drag_end) turns a yaw and a pitch of its own (8 bytes at
# DEATH_CAMERA_STATE_OFFSET of the late join's state page) and is taken (1),
# a move without a button the cursor's; and death_view (DEATH_VIEW_OFFSET),
# which update_camera's `call 0x2422B0` (0x1F364B) calls: while that player
# is dead, in the first person mode, the kits shown and a turn kept, the
# update's own third-person step (0x2422DE) on the identity with that yaw
# and pitch and the distance 0 (the handler's warmup fields borrowed and put
# back), the turn times the eyes' (the head's) transform; a live
# player clears the turn. No base relocation under the site; a dead local
# player sends no input (game_world::tick 0x1F7883).
DEATH_CAMERA_NAME = b".srpc\0\0\0"
DEATH_CAMERA_CHARACTERISTICS = 0x60000020     # code, execute, read (as .srp)
DEATH_CAMERA_SIZE = 0x1000                     # .srpc's first page: `.srpw`'s three follow it
DEATH_LOOK_OFFSET, DEATH_VIEW_OFFSET = 0, 0x200   # the .asm's two entries
DEATH_VIEW_HOOK = (0x1F364B, bytes.fromhex("e860ec0400"), DEATH_VIEW_OFFSET, 0xE8)   # update_camera: death_view
DEATH_CAMERA_STATE_OFFSET = 0xE60             # after the FOV LOD scale's (FOV_LOD_STATE_OFFSET)
DEATH_CAMERA_STATE_SIZE = 8
DEATH_UPDATE_VA, DEATH_THIRD_VA = 0x2422B0, 0x2422DE   # the view's update and its third-person step
# What the code leaves to: warmup_look (twice: not a death screen's move, a
# move that is the cursor's), drag_end, the view's update and its step.
DEATH_CAMERA_EXITS = (WARMUP_LOOK_VA, WARMUP_LIMITS_VA + WARMUP_DRAG_END_OFFSET, DEATH_UPDATE_VA, DEATH_THIRD_VA)
DEATH_CAMERA_EXITS_EXPECTED = sorted([(0xE9, WARMUP_LOOK_VA), (0xE9, WARMUP_LOOK_VA),
                                      (0xE8, WARMUP_LIMITS_VA + WARMUP_DRAG_END_OFFSET),
                                      (0xE9, DEATH_UPDATE_VA), (0xE9, DEATH_THIRD_VA)])
# The drag's pitch (patch 112): a dword of the code (zeros in the file) the
# build writes with patch 112's entry mouse.death_pitch, which `.turn` calls:
# EAX 0 with "Lock vertical sensitivity" ticked (the stock step, h / w 16:9's
# 0.5625, 0xA2D79C), EAX 1 and XMM1 the vertical sensitivity unticked (its
# radians a count the yaw's); without the arena the call is skipped, locked.
DEATH_CAMERA_PITCH = 0x19C
# death_look's way to the original while the main menu is shown: warmup_look's
# .original, the original's first four instructions (WARMUP_LOOK_HOOK's ten
# bytes' instructions) and the jump back past them.
WARMUP_LOOK_ORIGINAL = 0x1C
DEATH_PITCH_ENTRY = "mouse_pitch_on_death_pitch"   # the generated entry of mouse.death_pitch

# The order of the archive reads (patch 33, README; client_patch.md section
# 3.31). vostok::resources::hdd_manager_sorting_predicate::operator()
# (0x10BCC0, eax = one query_result, [esp+4] the other, `ret 4`, al = less;
# the name is 0.21d's, 0xCD023, the same code) is called by the std::sort of
# hdd_manager::grab_sorted_queries (0x10BE80) alone: its fifteen calls are in
# the sort's helpers 0x10BF70..0x10C3ED. Its body, 0x1A0 bytes to the next
# function (code to 0x10BE58, int3 after), holds no address (no base
# relocation) and nothing aims inside it; read_order_026g.asm replaces it in
# place, the same entry and convention.
READ_ORDER_VA, READ_ORDER_SIZE = 0x10BCC0, 0x1A0
READ_ORDER_SHA256 = "3c49ddd03438f137bbf3ec844d41ed3c4247d6d815595f1d494a515e112d0aa8"
# A weapon's upgrade window shows the weapon (patch 32, README; client_patch.md
# section 3.30): weapon_preview_026g.asm at WEAPON_PREVIEW_OFFSET of `.srp`,
# after the late join's code (which must end before it) and before `.srpd`;
# its state (three dwords) at WEAPON_PREVIEW_STATE_OFFSET of `.srpd`, after
# the patches' mount's. Five entries, six sites:
# - start_item_upgrade's handler (0x29A870, the delegate {lobby ui, 0x29A870}
#   at 0x281843) calls 0x265DE0 with esi = the lobby's character (lobby
#   ui+694h, survarium::lobby_character, ctor 0x284730) and edi = the item;
#   its `call 0x2845C0` (the lobby camera's setter: xmm0 the look-at height,
#   xmm1 the distance, [esp+4] the side angle, `ret 4`) at 0x265E73 calls
#   start_cam: when a kit of the account's profile (lobby ui+6A0h) holds the
#   item as its weapon 1 (kit slot 7) or, without one, its weapon 2 (slot
#   10), the character shows that kit and the camera gets WEAPON_HEIGHT and
#   WEAPON_DISTANCE; else the original's values;
# - exit_item_upgrade's 0x265F10, `call 0x2845C0` at 0x265F44: exit_cam
#   shows the kit chosen in the lobby (profile+4632h) again after a weapon;
# - setup_profile 0x284B10 (eax = a profile, the character and the kit on
#   the stack, `ret 8`; called by the lobby's refresh 0x222A42, the squad
#   panels' 0x223029 and its own re-call 0x2850C5): its first six bytes
#   (`push ebp` / `mov ebp,esp` / `and esp,-8`) jump to setup_hook, which,
#   while a weapon is shown and the character has an upgrade window open
#   (+D515h, which only the lobby's own character ever has), gives it the
#   weapon's kit;
# - the camera tick's least distance (0x283EF0, the float 1.5 at 0xA7AFA4,
#   `movss xmmN,[0xA7AFA4]` at three sites: the wheel, the step and the last
#   clamp) is a call of min_step or min_final and three nops: 1.5, or
#   NEAR_MIN from a weapon's window until the camera is back at 1.5. The
#   address's three base relocations are disabled;
# - the lobby character's update (0x2849F0) gives its player the window's
#   mode at every frame (`mov [ecx+0F49Ch],al` at 0x284A33; the player's
#   ctor clears it at 0x1F1BFB, nothing else writes it): set, the player is
#   drawn for the decal editor, its skeleton in the bind pose (mt_draw
#   0x2474A0 at 0x2476F8: the T-pose) and its held item 10 m under it
#   (0x24778F), with another transform (render_model 0x1F3070, at
#   0x1F30E2). The six bytes are
#   a call of weapon_draw_026g.asm's player_mode (WEAPON_DRAW_OFFSET of
#   `.srp`, in the first page after the forward effect's scrolling) and a
#   nop: 0 while a weapon is shown (the state's mode), the window's mode
#   otherwise.
# The code finds its own address (call/pop), so a rebase changes nothing.
WEAPON_PREVIEW_OFFSET = 0x2E50
WEAPON_PREVIEW_VA = SECTION_VA + WEAPON_PREVIEW_OFFSET
WEAPON_PREVIEW_STATE_OFFSET = 0xE00
WEAPON_PREVIEW_STATE_SIZE = 24                 # its three dwords, then weapon_stash_026g.asm's three
WEAPON_PREVIEW_LEAST = 0xA7AFA4
WEAPON_PREVIEW_HOOKS = (
    (0x265E73, bytes.fromhex("e848e70100"), 0x00, 0xE8),            # start_item_upgrade's camera: start_cam
    (0x265F44, bytes.fromhex("e877e60100"), 0x6D, 0xE8),            # exit_item_upgrade's camera: exit_cam
    (0x284B10, bytes.fromhex("558bec83e4f8"), 0xAD, 0xE9),          # setup_profile: setup_hook
    (0x284081, bytes.fromhex("f30f100da4afa700"), 0xE6, 0xE8),      # the wheel's least: min_step
    (0x28428C, bytes.fromhex("f30f100da4afa700"), 0xE6, 0xE8),      # the step's least: min_step
    (0x284316, bytes.fromhex("f30f1005a4afa700"), 0xFC, 0xE8),      # the last clamp's least: min_final
)
WEAPON_PREVIEW_RELOCS = [0x284085, 0x284290, 0x28431A]
WEAPON_DRAW_OFFSET = 0xD20
WEAPON_DRAW_VA = SECTION_VA + WEAPON_DRAW_OFFSET
WEAPON_DRAW_HOOK = (0x284A33, bytes.fromhex("88819cf40000"), 0, 0xE8)   # the player's decal pose: player_mode
# The commit_suicide key kills one's own player (patch 34, README;
# client_patch.md section 3.32). commit_suicide is game action 1Fh (action
# table 0xA74AF0, entry 0xA74D20, default key kK); a key bound to it reaches
# the player input handler's event buffer (+98h) like any other (0x23FEAC),
# but the input builder (player_input_handler::process_first_person_mode,
# 0x241250) asks action_present 0x242460(handler, action, &state) for 35
# actions and 1Fh is not one of them: bit 24 of the action mask
# (handler+33Ch) is never set. The match simulation reads it in
# base_player::process_quick_slots (0x2D8BC1, called by the input apply
# 0x2D86E0 for every player's input): a hit on the player's own head bone
# "brain" (vtable+20h = 0x2D9AE0 -> hit_impl 0x2D9B90), the attacker the
# player; on_player_killed (0x2F4F38) counts a death and a suicide for it,
# no kill. The builder's last call (spot, 0x242196, ebx = the handler) is a
# Rust `call` hook, suicide_key::on_spot (the arena's block patches.code,
# rust/patches, the framework's example patch, docs/notes/rust_patches.md):
# before the spot query it asks action_present (0x242460) for 1Fh and sets
# bit 24 when the key went down (state 0, as spot does), then does the spot
# query the site wanted and returns its answer. No base relocation under the
# site. (Until the Rust framework it was NASM at 0x980 of `.srp`; the port
# before it, a Rust crate per patch with a tail jump.)
ACTION_STATE_VA = 0x242460                    # player_input_handler: the state of a buffered action

# The Rust exe patches (docs/notes/rust_patches.md): the module names, one
# per TOML (for link_026g.py --sizes), and the hooks the patches declare in
# it, applied like the other arena hooks (site VA, the bytes replaced, the
# arena symbol of the generated entry, the opcode).
RUST_PATCHES = tuple(toml["name"] for toml in hooks_026g.read_tomls())


# Replay reader: both open outcomes reach the Rust result hook.
REPLAY_OPEN_RESULT = (0x1F0254, b"\x75\x4D", b"\xEB\x4D")

def rust_hooks(original):
    """The Rust hooks' installs (site VA, the bytes replaced, the entry's
    arena symbol, the opcode): a span hook's bytes read from `original`, the
    exe being built from."""
    read = hooks_026g.original_reader(original)
    return tuple((va, old, symbol, opcode) for va, old, symbol, opcode, _owner in hooks_026g.installs(exe=read))


def __getattr__(name):
    """RUST_HOOKS, for the checks: rust_hooks() of the exe SRP_026G_EXE names."""
    if name == "RUST_HOOKS":
        path = os.environ.get("SRP_026G_EXE")
        if not path:
            raise AttributeError("RUST_HOOKS needs the original exe: SRP_026G_EXE")
        return rust_hooks(open(path, "rb").read())
    raise AttributeError(name)

# The scoreboard (Tab) shows the places in the match and no place whose
# player left (patch 39, README; client_patch.md section 3.36; the rules:
# docs/notes/tab-list-left-places.md). A place is in the match from the
# server's 0xE9 for it to its 0xEA (a leave by the player's own word, 0xE0,
# or a link the server gave up on): kd_stats_rule's `online` (+114h + 8 x
# place; set by on_player_entered_match 0x3239F0, cleared by
# on_player_left_match 0x323A00, which game_world_core's 0x2D2040 calls for
# every rule; in every game at the same tick, and in the worlds), copied
# into the hud's state (hud+0C0h + 8 x place) every tick by
# fill_match_hud_state 0x323980. The game made the scoreboard's rows once,
# in the hud's initialize_match (0x234880, again after a late join's
# install: rebuild_lists), for every place below the count, and greyed a
# row whose place was not in (set_online_player); none was ever taken out,
# so a player who left kept a grey row and one who came back as a new
# place had two. The code is the late join's (late_join_026g.asm), its one
# dword at TAB_LIST_STATE_OFFSET of the late join's state page:
# - 0x23537A in 0x234880's first loop, where a row goes into the
#   scoreboard's array by SetElement(data, place, row) (`lea eax,[esp+58h]`
#   / `push eax` / `mov eax,[esp+138h]` / `push ebx` / `push eax` / `call
#   edx`), calls tab_row: the row goes in at the array's end (PushBack, the
#   interface's vtable+3Ch) when the place is in the match, and the dword
#   becomes -1 (a list made);
# - 0x23B421 in update_ui (0x23B200), `cmp byte [edi+0BAh],0` before the
#   rows are refreshed, calls tab_shown: while the list is shown, when the
#   places in the match are not the mask the dword holds, the three lists
#   are made again (rebuild_lists; lists_hook ends that run as it ends the
#   install's) and the dword is that mask; it sets the flags as the `cmp`;
# - the refresh's loop body (0x23B447..0x23B476: set_online_player and
#   list_update_player for every place below the count) is rewritten in
#   place: a place not in the match is left alone. Same calls, same
#   arguments otherwise (list_update_player's place from ebx's low byte,
#   which it reads alone, instead of the byte stored at [esp+14h]).
# No site holds an address: no base relocation under them. Nothing a match
# computes: the hud's lists only.
TAB_LIST_STATE_OFFSET = 0xE40
TAB_LIST_STATE_SIZE = 4
TAB_ROW_OFFSET, TAB_SHOWN_OFFSET = 2480, 3600
TAB_LIST_HOOKS = (
    (0x23537A, bytes.fromhex("8d442458" "50" "8b842438010000" "53" "50" "ffd2"), TAB_ROW_OFFSET, 0xE8),
    (0x23B421, bytes.fromhex("80bfba00000000"), TAB_SHOWN_OFFSET, 0xE8),
)
# The first bytes of the two entries: `call get_state` (to 2304) and `or
# dword [eax+TAB_LIST_STATE_OFFSET],-1`; `cmp byte [edi+0BAh],0`.
TAB_ROW_START = b"\xE8" + struct.pack("<i", 2304 - TAB_ROW_OFFSET - 5) + b"\x83\x88" + \
    struct.pack("<I", TAB_LIST_STATE_OFFSET) + b"\xFF"
TAB_SHOWN_START = bytes.fromhex("80bfba00000000")
TAB_LIST_LOOP_VA = 0x23B447
TAB_LIST_LOOP = (TAB_LIST_LOOP_VA,
                 bytes.fromhex("0fb6c3" "8bd0" "0fb684c7c0000000" "69d2fc450000" "03ca" "50" "8d4148" "83c108"
                               "57" "e887f3ffff" "8b4c2414" "51" "e8bdb8ffff" "fec3" "ebb5"),
                 # movzx eax,bl / imul edx,eax,45FCh / movzx eax,byte [edi+eax*8+0C0h] / test al,al /
                 # jz .next / add ecx,edx / push eax / lea eax,[ecx+48h] / add ecx,8 / push edi /
                 # call 0x23A7F0 / push ebx / call 0x236D30 / .next: inc bl / jmp short 0x23B42C / nop / nop
                 bytes.fromhex("0fb6c3" "69d0fc450000" "0fb684c7c0000000" "84c0" "7415" "01d1" "50" "8d4148"
                               "83c108" "57" "e885f3ffff" "53" "e8bfb8ffff" "fec3" "ebb7" "9090"))

# The player's own row in the Tab list is gold (patch 43, README;
# client_patch.md section 3.40; the rule: ../docs/notes/tab-list-left-places.md).
# hud.swf's PlayerListRenderer gives the row whose `isLocal` is set the name
# colour Colors.PLAYER (0xF1E545), the one CombatLogItem gives the kill
# list's own name (who_team / victim_team 2); PlayerList sets `isLocal` on
# the row of the name `root.set_local_player` gave. In a match only
# game_world::on_activate (0x1F9340) gives it: after chat_handler::set_mode
# it makes the name as the rows have it ("[clan] name", or the name) and
# calls chat_handler::set_local_player_name (0x209AC0) on the hud, but only
# while the journal records: `mov eax,[0A8394Ch]` / `test eax,eax` / `jz` /
# `mov ecx,[0A83948h]` / `cmp dword [ecx],1` / `jnz`, the journal's flag
# and its use (1 record). Patch 14 (revision 4) turned the journal off by
# default, so no hud has had its player's name since. TAB_SELF makes
# `test eax,eax` / `jz` a `jmp short 1F9487h` past the two tests: the name
# is given whatever the journal does. The two addresses (and their base
# relocations) are not under the two bytes. Every full build, as JOURNAL_DEFAULT.
# The hud's lists and chat only.
TAB_SELF = (0x1F9478, bytes.fromhex("85c0"), bytes.fromhex("eb0d"))

# A held weapon shown while its player aims keeps its body (patch 91,
# README; client_patch.md section 3.60; the rules: ../docs/notes/weapon-show.md).
# weapon::on_show (0x243DD0) took the aimed branch when the weapon's "aim"
# byte (+181Eh, the world's: weapon::deserialize 0x244A40 sets it from a
# snapshot) was set and the weapon is the local player's in first person
# (0x243940): it added the optic's aimed model, set +181Dh (the aimed model
# is in the scene) and so skipped the body's add (0x243EFD), whatever the
# optic's hide_weapon_on_aim (+11Ch). With an optic that shows the gun when
# aimed (+11Ch 0) nothing added the body back: releasing the aim
# (weapon::draw 0x244FAD -> remove_aimed_rifle_scope_from_scene 0x244C50)
# restores the body only for +11Ch 1. A world load (a resync, a late join)
# shows the weapon while +181Eh is set: only the sight and the hands were
# drawn. `je 0x243EC7` at 0x243E32 becomes `jmp 0x243EC7` / nop: on_show
# always adds the idle sight and the body, as 0.10b's on_show did, and the
# next weapon::draw (0x244F80) aims through add_aimed_rifle_scope_to_scene
# (0x244B60), which takes the body out for +11Ch 1 alone. Only the
# scene's models and +181Dh change (+181Eh is never written); no base
# relocation is under the six bytes and nothing aims inside them. Every
# full build, as TAB_SELF. What is drawn only.
WEAPON_SHOW = (0x243E32, bytes.fromhex("0f848f000000"), bytes.fromhex("e99000000090"))

# The lobby's `stage.focus` reads null for a focused object whose
# ActionScript object is gone (patch 52, README; client_patch.md section
# 3.49). Scaleform's flash.display.Stage focus getter (0x771FA0, called by
# the thunk 0x7750F0 of the ThunkInfo "focus" at 0x8F1E40) takes MovieImpl's
# focused InteractiveObject (the weak pointer of
# FocusGroups[FocusGroupIndexes[0]], +3B64h + 40h x byte [+3F54h], locked
# by 0x514370), its AvmInteractiveObj (vtable +4 of the interface at byte
# [obj+41h], minus 1Ch) and that one's ActionScript object (the raw pointer
# +8, else the collectible one +4, bit 0 cleared), and reads its traits'
# type ([as3+14h], +3Ch) for an InteractiveObject (12h, or 17h and up)
# with no test of either: Scaleform's Stage::focusGet tests only the
# focused object (its FocusManager.getFocus tests the ActionScript object
# too). That object is gone when the collector freed it while the display
# object lived on (~DisplayObject calls AvmDisplayObj::ReleaseAS3Obj), and
# AS3's removeChild leaves the focus where it is (only an unload resets it,
# MovieImpl::ResetFocusForChar). The lobby then died at 0x77200B on a key:
# lobby_menu's key handler (0x26CB80) invokes root.has_active_window, which
# reads `stage.focus is DropdownMenu` (2026-10-22 04:44, a second after an
# upgrade). The 46 bytes from 0x771FED (`test eax,eax` after the
# interface call) to 0x77201B (the result's assignment) become the same
# reads with both tests: no AvmInteractiveObj or no ActionScript object
# goes to 0x772031, the null result, as a focused object of another type
# did. ecx only, as before; eax at 0x77201B the object, as before. Every
# jump of the old bytes stayed inside them; nothing else aims inside, and
# no base relocation is under them. Every full build. The lobby and the
# hud only.
STAGE_FOCUS = (0x771FED,
               bytes.fromhex("85c0" "7405" "83c0e4" "eb02" "33c0" "8b4808" "85c9" "7404" "8bc1" "eb03" "8b4004"
                             "a801" "7401" "48" "8b4814" "8b493c" "83f912" "7405" "83f917" "7c16"),
               # test eax,eax / jz null / mov ecx,[eax-14h] / test ecx,ecx / jnz +3 / mov ecx,[eax-18h] /
               # and ecx,-2 / jz null / mov eax,ecx / mov ecx,[eax+14h] / mov ecx,[ecx+3Ch] / cmp ecx,12h /
               # jz 0x77201B / cmp ecx,17h / jge 0x77201B / null: jmp short 0x772031 / 7 nop
               bytes.fromhex("85c0" "7421" "8b48ec" "85c9" "7503" "8b48e8" "83e1fe" "7412" "89c8" "8b4814" "8b493c"
                             "83f912" "740e" "83f917" "7d09" "eb1d") + b"\x90" * 7)

# Spotting (patch 38, README; client_patch.md section 3.35; the rules:
# ../docs/notes/spotting.md). base_player::apply_new_input (0x2D86E0): an
# input with bit 28 (the spot key going down, 0x2421A6) and the spotter's
# m_time_left_to_try_spot_in_ms (+34Ch) at 0 casts a 100 m ray (0xA710D0)
# from the eye and spots the first spottable hit before a walkable and
# hittable stop. The field became 3000 at every attempt, hit or miss
# (0x2D87C1), and the player's tick counts it down (0x2DAB44, to 0 at the
# least); a spawn sets it to 0 (0x2DAE6B) and the snapshot keeps it
# (base_player::serialize 0x2DB34D, read back at 0x2DB95C). SPOT_COOLDOWN
# puts 0 there: the field is 0 at every tick, in every game, and in every
# snapshot. A number, not an address: no base relocation under it.
# The walk asks a spottable hit's owner (+0Ch of the hit object) for a
# player (slot 2) and then for a geometry (slot 1, at 0x2D8A0F). A
# battery's rigid body (group 0A18h, 0x301CF5) has the owner
# victory_item_core+58h, vtable 0xA13EEC (written by the two constructors
# alone, 0x30011D and 0x3004EA), whose slots 1 and 2 return 0; its use box
# answers through slot 1. SPOT_HOOK jumps to spot_026g.asm at SPOT_OFFSET
# of `.srp` (after the shared upgrades' code, before the pickup code): for
# that owner it spots the battery through its spottable interface at +54h
# (vtable 0xA13EE0: set_spotted 0x301C40, can_be_spotted_by 0x301CA0) and
# ends the walk as a spotted target does (0x2D888F); any other owner goes
# on to 0x2D8A14 as before. No base relocation under the site.
SPOT_COOLDOWN = (0x2D87C1, bytes.fromhex("c7874c030000b80b0000"), bytes.fromhex("c7874c03000000000000"))
SPOT_OFFSET = 0x7C0
SPOT_VA = SECTION_VA + SPOT_OFFSET
SPOT_HOOK = (0x2D8A0F, bytes.fromhex("8b0e8b490c"), 0, 0xE9)
SPOT_OWNER_VTABLE = 0xA13EEC                  # victory_item_core at +58h: its rigid body's owner
SPOT_EXITS = (0x2D888F, 0x2D8A8F, 0x2D8A14)   # spotted; not spotted, the next hit; the original

# Fall speed (patch 72, ../docs/notes/fall_damage.md "Split ticks"). The
# world steps to each precise input (a change of the fire bit, 0xDD) inside
# a tick (tick_events 0x2D21E0), and every step ticks the physics
# (0x2D1D00 -> bullet_physics_world::tick 0x75550 -> updateActions 0x9B810,
# dt = the step's ms / 1000). bullet_character_controller::updateAction
# 0x7B730 runs player_step 0x7BDA0 for a step shorter than 0.05 s when the
# body moved, as a falling one has; player_step moves it dt / 0.05 of a tick
# (0x7C734), but step_down's free fall (0x7E6E6..0x7E75C) took a whole tick
# of gravity, g x 0.05 (+2C708h x +2C704h, the constant): a tick cut in k
# parts gave k ticks of speed, and the landing (0x2D8220) took that speed.
# FALL_GRAVITY rewrites that free fall in place: g x min(dt, 0.05), dt read
# from player_step's frame (step_down's ebp -> player_step's ebp, +8; step_down
# has that one caller, 0x7C4F6, and both have `push ebp / mov ebp,esp`). A
# whole tick's dt is 0.05 (the float updateAction compares with +2C704h) and
# minss gives the constant back: unsplit ticks are bit-identical. The three
# products by xmm3 between the two sites (0x7E6F6..0x7E720, which hold the
# three relocated addresses of the up axis) are the original's; the first
# site jumps to the dt load in the second and back. eax and ecx are free
# there (written at 0x7E762 and 0x7E75C before any read). No base relocation
# under either site; no branch lands inside them.
FALL_GRAVITY = (
    (0x7E6E6, bytes.fromhex("f30f108308c70200" "f30f109b04c70200"),
     bytes.fromhex("8d8304c70200" "f30f104004" "eb59" "cccccc")),
    (0x7E720, bytes.fromhex("f30f109b70c70200" "f30f5cd9" "f30f108b74c70200" "f30f5cca" "f30f118b74c70200"
                            "f30f108b78c70200" "f30f5cc8" "f30f119b70c70200" "f30f118b78c70200"),
     bytes.fromhex("f30f10586c" "f30f5cd9" "f30f104870" "f30f5cca" "f30f114870" "f30f104874" "f30f5cc8"
                   "f30f11586c" "f30f114874" "eb10" "8b4d00" "f30f105908" "f30f5d18" "eb9c" "cccc")),
)

# A part of a tick moves a body at rest (patch 166, ../docs/notes/fall_damage.md
# "A part of a tick moves a body at rest"). updateAction 0x7B730 calls
# player_step 0x7BDA0 when the step's dt is the tick (+2C704h, 0x7B760:
# `jnp 0x7B7A9`), and for any other dt only when the body's position (+0B0h)
# is not m_last_pos (+50h, which player_step sets to the position at its
# start, 0x7BE7C: the body moved in its step before); else it goes to
# 0x7B7BA, which zeroes the movement asked for this step (+20h..+3Ch, the
# desired walk and air control vectors) as after every step. So in a tick the
# world steps in parts (each precise input, tick_events 0x2D21E0) a body at
# rest was not stepped at all: its player's keys did nothing until a tick
# that was whole. player_step itself moves a body by dt / 0.05 of the tick's
# step (0x7C13B, 0x7C603, 0x7C734) and returns at once for one with nothing
# to do (can_skeep_player_step 0x7C7E0 at 0x7C1AE: no walk vector, no
# velocity, no slide, not jumping, no push). STEP_PARTS makes the branch a
# `jmp`: every step runs player_step. The compare of the position against
# m_last_pos (0x7B76D..0x7B7A7) is no longer reached. No base relocation
# under the site; the branch's target is the original's.
STEP_PARTS = (0x7B76B, bytes.fromhex("7b3c"), bytes.fromhex("eb3c"))

# A bullet's armour penetration does not fall with distance (patch 173,
# ../docs/notes/client_patch.md section 3.94). update_bullet_position 0x32EE90
# ends every move with the falloff by speed: u = clamp((speed - +7Ch) /
# (+78h - +7Ch), 0, 1), damage +70h = min(+70h, Dmin + (Dmax - Dmin) u)
# (0x32F0E0) and piercing +74h likewise from weapon +520h x ammo +24h and
# their minimum x weapon +534h x ammo +20h (0x32F174). The bullet's +74h is
# written only there, by the constructor (0x32BB7B), a record's load
# (0x32BCDE), try_pierce (0x32DAA1, a wall's or a body's k) and try_reflect
# (0x32E3C6, a ricochet's minimum). PIERCE_DISTANCE makes the last store of
# update_bullet_position a five-byte nop: damage falls as before, piercing
# keeps what the muzzle, walls and ricochets left it. Nothing branches into
# the site; no base relocation under it.
PIERCE_DISTANCE = (0x32F174, bytes.fromhex("f30f114f74"), bytes.fromhex("0f1f440000"))

# Every wall costs a bullet something (patch 175, ../docs/notes/client_patch.md
# section 3.96). try_pierce 0x32D960 gives a wall's k = 1 - (1 - t)^2, t =
# clamp((P - A) / A, 0, 1): 1 once P >= 2A, so with patch 173 a strong round
# went through brick and concrete for nothing at any range. PIERCE_WALLS makes
# it k = 1 - q^3 (2 - q), q = A / P, in place (0x32D99E..0x32D9CE; 1 - q^2 until
# the owner, 2026-12-02, found walls too punishing: above the square, never above
# the original): xmm0 is 1.0, xmm1 P,
# xmm2 A, xmm3 0 and AH the flags of A against 0. A = 0 still jumps to the
# store with k = 1 (also for P = 0, which would be 0 / 0); P <= A (q >= 1, P = 0's
# q infinite too) gives k = 1 - q <= 0 and the bullet stops as before: the
# formula would let q >= 2 through. Only the site's own branches land in it; no
# base relocation under it; xmm1 and xmm2 are dead after it.
PIERCE_WALLS = (0x32D99E,
                bytes.fromhex("f6c4447b17f30f5ccaf30f5eca0f2fd972050f28cbeb080f2fc173030f28c8"
                              "0f28d0f30f5cd10f28caf30f59caf30f5cc1"),
                bytes.fromhex(("f6c4447b2c"             # test ah,44h / jnp 0x32D9CF (A = 0: k = 1)
                               "f30f5ed1"               # divss xmm2,xmm1: q = A / P
                               "0f2fd0"                 # comiss xmm2,xmm0
                               "731d"                   # jae stop (q >= 1)
                               "0f28c8"                 # movaps xmm1,xmm0
                               "f30f5cca"               # subss xmm1,xmm2: 1 - q
                               "f30f58c8")              # addss xmm1,xmm0: 2 - q
                              + "f30f59ca" * 3          # mulss xmm1,xmm2, three times: q^3 (2 - q)
                              + ("f30f5cc1"             # subss xmm0,xmm1: k = 1 - q^3 (2 - q)
                                 "eb06"                 # jmp 0x32D9CF
                                 "f30f5cc2"             # stop: subss xmm0,xmm2: k = 1 - q <= 0
                                 "6690")))              # nop; 0x32D9CF: the store

# A thrown grenade stays above the ground (patch 105, ../docs/notes/grenade_ccd.md).
# grenade_core::load 0x303890 gives the grenade (RGD-5 and RDG-M) a capsule of
# radius 0.05 m (0x3038DB) and continuous collision: motion threshold 0.03 m
# (0x303A0B) and a swept sphere of 0.01 m (0x303A1C, the 0.01 of 0xA2D774).
# vostok's integrateTransforms moves a body whose sweep hits to the sphere's
# time of impact, so the capsule sat 4 cm into the level's collision there and
# its contact often pushed it out the other side. GRENADE_CCD loads the 0.04
# of 0xA2D7DC instead (.rdata, the same `movss xmm0,[abs]`): the sphere stays
# inside the capsule with a centimetre to spare. Its base relocation (0x303A17)
# stays. A simulation change.
GRENADE_CCD = (0x303A13, bytes.fromhex("f30f100574d7a200"), bytes.fromhex("f30f1005dcd7a200"))

# The menus' mouse buttons (patch 102, client_patch.md section 3.63). The
# mouse gives a key 151h + its button (0..7, platform mouse 0x3B9981) to every
# listener. The five that hand a button to their movie (0x2AF610, `ret 0Ch`):
# swf_input_translator::process_mouse_btn 0x1FDD30, game_options 0x201754,
# game_world 0x25D08C, lobby_menu 0x26D044 and login_menu 0x28DCDA, each map
# 151h/152h/153h to the movie's 0/1/2 and leave any other key at 0: the side
# buttons (mouse4..mouse8) were left clicks in the menus (0.60's "pressing
# additional mouse buttons in the lobby counted as pressing LMB"). Each `jne`
# past 153h now goes to the handler's own `mov al,1` after the movie's call:
# the key is taken, the movie gets nothing. The callee pops its three
# arguments, so the stack there is the jne's. No relocation, no branch into
# the two bytes.
MOUSE_BUTTONS = (
    (0x1FDD41, bytes.fromhex("750e"), bytes.fromhex("7525")),   # -> 0x1FDD68 mov al,1 / ret 0Ch
    (0x201769, bytes.fromhex("750e"), bytes.fromhex("751d")),   # -> 0x201788 pop edi / mov al,1
    (0x25D0A1, bytes.fromhex("750e"), bytes.fromhex("7521")),   # -> 0x25D0C4 pop edi / pop esi / mov al,1
    (0x26D059, bytes.fromhex("750e"), bytes.fromhex("7521")),   # -> 0x26D07C mov al,1 / pop esi
    (0x28DCEE, bytes.fromhex("750e"), bytes.fromhex("7520")),   # -> 0x28DD10 mov al,1 / pop ecx
)

# A kicked game goes back to the lobby (patch 119, client_patch.md section
# 3.72). The match server's 0xFD is instant_disconnect(4) (0x3FDF0A), whose
# callback on_match_disconnected (0x21BE50) calls close_current_match(4)
# (0x27A790, vtable 0x9FFB14 +58h). Past its guard (the time rule's state the
# network client keeps, +1F1C60h, not 0) the jump table 0x27A958 had for 4 the
# function's return (0x27A94C): the link was closed, the world never ended,
# and the game stayed where it was. Reason 1 ("connection lost") goes to
# 0x27A867: a log line naming the reason (1, 5, else
# "disconnected_by_initiator"), then 0x27A930: `31 <order> FF` to the lobby
# (discard_playing_order 0x2717E0) and the world ended (on_finish_match
# 0x1F96F0: game_world::unload, game::switch_to_lobby). Entry 4 now names
# 0x27A930: what reason 1 does, without a log line that would call a kick the
# player's own leave. The stack and the registers there are the case's (the
# log block is balanced; [esp+0Ch], its buffer's flag, is only read before
# 0x27A930). An address: its relocation stays.
KICK_TO_LOBBY = (0x27A968, struct.pack("<I", 0x27A94C), struct.pack("<I", 0x27A930))

# The mouse look's pitch (patch 112, client_patch.md section 3.70,
# ../docs/notes/mouse-pitch.md): the Rust patch mouse_pitch
# (rust/patches/src/mouse_pitch.rs), a lohook at on_mouse_move's pitch step
# (mouse.pitch_step, 0x2402E9): with "Lock vertical sensitivity" ticked (the
# default) the stock step with h / w fixed at 16:9's 0.5625, bit for bit the
# game at a 16:9 window; unticked, the factor making a count's pitch radians
# the yaw's at the vertical sensitivity (1 looking up, 60/67.5 looking down,
# pi/3 in the warmup's orbit); and an entry patch 46's drag calls through
# its DEATH_CAMERA_PITCH dword.

# "Watch replay" (patch revision 14, client_patch.md section 3.27). The
# lobby movie's ExternalInterface call video_tutorial_link_clicked is the
# delegate {lobby ui, 0x28CDA0} (registered at 0x283053; the name is entry
# 106 of the callback names at 0x9C56C8): thiscall, one argument, `ret 4`,
# al = 1. It takes the lobby client from its owner (vtable+3Ch, in eax at
# 0x28CDB6) and called ShellExecuteA(NULL, "open", client+1E6144h, NULL,
# NULL, SW_SHOWNORMAL) (the delay-loaded import at 0xAEFE74), then
# enable_element("root.statusPanel.videoTutorial", 1) (0x22A660). The buffer
# is what the server's 9E sent, UTF-8 with its zero (0x271426..0x271444):
# any text the server sent was opened as a file, a program or a URL. `push 1`
# / `push 0` / `push 0` at 0x28CDB6 becomes a jump to replay_link
# (replay_link_026g.asm, the arena's block replay_link.code; until the
# shooting range's link it was at `.srp`+220h, whose first page had no room
# for the second shape): only a link `replay <8 hex> <32 hex> <64 hex>
# <1..10 digits>` or `range <32 hex>` (lower-case hex) starts <this exe's
# folder>\updater_skhid.exe with the command line `updater_skhid.exe <link>`
# (CreateProcessW); anything else does nothing, and the element is not
# enabled. The rest of the original's body stays, never reached. No base
# relocation is under the hook.
REPLAY_LINK_HANDLER = 0x28CDA0
REPLAY_LINK_HOOKS = (
    (0x28CDB6, bytes.fromhex("6a016a006a00"), "replay_link", 0xE9),
)
REPLAY_LINK_BUFFER = 0x1E6144                 # in the lobby client

# The Knowledge database callback (0x28CAB0) copies this fixed prefix to
# its stack, appends ru/en and /Knowledgebase/List, then ShellExecuteA's it.
# Keep the native browser call and stack cleanup, but skip both appends:
# the wiki chooses its language from the browser and its own language switch.
KNOWLEDGE_BASE_URL = b"https://026g.skhid.link/wiki"
KNOWLEDGE_BASE_ORIGINAL = b"https://support.survarium.com/index.php?/\0"
KNOWLEDGE_BASE = (
    (0xA0A7A8, KNOWLEDGE_BASE_ORIGINAL,
     (KNOWLEDGE_BASE_URL + b"\0").ljust(len(KNOWLEDGE_BASE_ORIGINAL), b"\0")),
    (0x28CBA3, bytes.fromhex("e8d3a31900"), b"\x90" * 5),
    (0x28CBB7, bytes.fromhex("e8bfa31900"), b"\x90" * 5),
)

# One upgrade on several items (patch 30, client_patch.md section 3.28):
# shared_upgrades_026g.asm at SHARED_UPGRADES_OFFSET of `.srp`, after the
# patches' mount (which ends at +6C3h) and before the pickup code; its four
# entries at fixed offsets, one for each site:
# - drop_upgrade_item's handler 0x29A9D0 (the delegate {lobby ui, 0x29A9D0},
#   `mov eax,0x29a9d0` at 0x2818FA; Flash drop_upgrade_item(<item>,
#   <upgrade>): the upgrade window's drop and cancel, and on_item_sold) at
#   0x29AAD5: `push edi` / `push ecx` / `call 0x2708C0` (the only call of
#   0x2708C0, which writes `46 02 <kit> <upgrade>`) -> a call of
#   drop_upgrade, which writes `46 02 <kit> <upgrade> <item>`, and two nops;
# - process_succeeded_inventory_action 0x275520, case 2 (`83 46 02`) at
#   0x275756: `mov ecx,[eax]` / `push ecx` / `add eax,4` / `push ebp` /
#   `mov [esi+4],eax` / `call 0x275220` -> a jump to detach_answer, which
#   reads `<upgrade> <item>`, and ten nops;
# - case 1 (`83 46 01`), detach_first, at 0x275589: `push edi` / `push
#   ebp` / `call 0x275220` -> a call of detach_first (the item the answer
#   puts the upgrade on, in ebx) and two nops;
# - process_detach_upgrade 0x275220 (called from those two sites alone), at
#   0x27534D: `call 0x277CF0` (find_if: the first item of the inventory
#   holding the upgrade, the only call of it) -> a call of find_host, the
#   item of the id its callers now give it as a third argument.
# No site holds an address: no base relocation is under them.
SHARED_UPGRADES_OFFSET = 0x700
SHARED_UPGRADES_VA = SECTION_VA + SHARED_UPGRADES_OFFSET
SHARED_UPGRADES_HOOKS = (
    (0x29AAD5, bytes.fromhex("5751" "e8e45dfdff"), 0x00, 0xE8),                          # drop_upgrade
    (0x275756, bytes.fromhex("8b08" "51" "83c004" "55" "894604" "e8bbfaffff"), 0x60, 0xE9),  # detach_answer
    (0x275589, bytes.fromhex("5755" "e890fcffff"), 0x80, 0xE8),                          # detach_first
    (0x27534D, bytes.fromhex("e89e290000"), 0x90, 0xE8),                                 # find_host
)
# The first bytes of each entry, as the .bin must have them.
SHARED_UPGRADES_ENTRIES = {0x00: bytes.fromhex("8b5508"), 0x60: bytes.fromhex("8b08"),
                           0x80: bytes.fromhex("535755"), 0x90: bytes.fromhex("8b542458")}
DROP_UPGRADE_HANDLER = 0x29A9D0
PROCESS_DETACH_UPGRADE = 0x275220
INVENTORY_ACTION = 0x275520

# The late join (client_patch.md section 3.11). Its code is the second page
# of `.srp` and what follows it: 4096 bytes of late_join_026g.asm, whose
# entries are at fixed offsets, then the C code. The first page stays what
# it is without the late join (the upload code, the default-server stub and
# the address), so no address in the code depends on the server given at
# patch time. Its state is one zeroed, writable page of its own, `.srpd`,
# on the page after the code.
LATE_JOIN_OFFSET = 0x1000
LATE_JOIN_VA = SECTION_VA + LATE_JOIN_OFFSET
LATE_JOIN_ASM_SIZE = 0x1000
LATE_JOIN_STATE_NAME = b".srpd\0\0\0"
LATE_JOIN_STATE_SIZE = 0x1000
LATE_JOIN_STATE_CHARACTERISTICS = 0xC0000080   # uninitialized data, read, write

# base_game_statistics_handler (the network client's, +1EE8D8h; vtable
# 0xA0755C) keeps the scoreboard's score of each place, `m_scores[20]` at
# +31F0h, which the world does not save. on_event (0x26DB80, slot +44h, on
# every statistics event) adds the event's points to any place's score;
# recalculate_scores (0x26DC30), which deserialize (0x26DB60, slot +34h)
# runs after every state a game loads, works them out again from the
# statistics, and start_match (0x26D8D0, slot +3Ch) tells the hud all of
# them, both for as many places as the handler's count, +3240h. start_match
# copies that count from the roster of the start (options+577B5h); the late
# join raises the roster and the shared statistics' live count (+31E8h) but
# not this one. So a newcomer's score was never worked out again: every
# rollback over its events added them once more (2.7 to 4 times its score
# in a match of ten, seen live), and its hud cell kept the score a player
# of an earlier match had had in that place until its first. With twenty, every
# place is worked out again at every state loaded, and start_match tells
# the hud a 0 for every place at a match's start. Places with no player
# have zero statistics: a score of 0, told once. The live count beside it
# stays the roster's. `mov al,[edx+577B5h]` -> `mov al,14h`.
STATISTICS_START_MATCH_VA = 0x26D8D0
STATISTICS_COUNT = (0x26D8F3, bytes.fromhex("8a82b5770500"), b"\xb0\x14" + b"\x90" * 4)

# A weapon's random state (weapon_core+5BCh: boost's minstd_rand, x * 48271
# mod 2^31-1, drawn from by its shots' spread alone, 0x2E1D50 and 0x2E2120)
# is 1 from the constructor (0x2DF429), comes out of a world in deserialize
# (0x2E34C1), and is set by nothing else: not at a respawn, which keeps the
# kit's weapon objects. A place has a player object for each of its three
# kits, and a world holds only the current one's (0x3218E0). So a game that
# loaded a world during a match (a newcomer, a resynced game) had every other
# kit's weapons at 1 where the games that played them had drawn from them,
# and a respawn into such a kit put that game out of step at once (seen live:
# match 0x1ce45cbe, six desyncs of its newcomers on the kit timeline); so
# did a rollback over a respawn into another kit, which loads the current
# kit's player alone. The respawn rule's spawn (0x316DA0, slot +5Ch of every
# respawn rule; its tick 0x316820 spawns every player, a match's first spawn
# too, in every game and in every replay of a tick) makes the new kit
# current (0x316DE3), initialises its player (vtable+1Ch: the inventory from
# the profile, a weapon in hand) and puts it into the world (vtable+20h).
# Between the two, at 0x316EA0 (`mov edx,[esi]` / `mov eax,[edx+20h]`, the
# load of that call; esi = the player, ebp = the spawn's time), a call into
# weapon_random_hook (late_join_026g.asm) gives each weapon of the player's
# inventory a state from its place, kit, slot and the spawn's time, in
# 1..2^31-2, then does the two instructions. A weapon is an item whose
# vtable+70h is weapon_core's bind 0x2E30F0, which only the vtables of
# weapon_core and the client's weapon hold.
WEAPON_RANDOM_VA, WEAPON_RANDOM_OFFSET = 0x316EA0, 3712
WEAPON_RANDOM_HOOK = (WEAPON_RANDOM_VA, bytes.fromhex("8b168b4220"), WEAPON_RANDOM_OFFSET, 0xE8)
WEAPON_SPAWN_VA = 0x316DA0                    # the respawn rule's spawn
WEAPON_BIND_VA = 0x2E30F0                     # weapon_core's bind, vtable+70h of its item
WEAPON_RANDOM_FIELD = 0x5BC                   # weapon_core's random state
WEAPON_RANDOM_MODULUS = 0x7FFFFFFF


def weapon_random_state(place, kit, slot, time):
    """The state weapon_random_hook gives a weapon at a spawn."""
    h = ((((place & 0xFF) << 16 | (kit & 0xFF) << 8 | slot) * 0x85EBCA6B)
         ^ (time * 0x9E3779B1)) & 0xFFFFFFFF
    return (h ^ h >> 15) % (WEAPON_RANDOM_MODULUS - 1) + 1


# The same spawn, before the initialize: at 0x316E57 (`mov edx,[esi]` /
# `mov edx,[edx+1Ch]`, the load of the initialize's call; esi = the new
# kit's player, [esp+10h] the kit before, [esp+18h] the new kit, as
# 0x316E02/0x316E06 put them) a call into kit_state_hook
# (late_join_026g.asm). Each weapon of the inventory gets -1 (the
# constructor's) as m_last_tick_time_in_ms (+5A4h): only the weapon in hand
# is ticked, and the activation (0x2E2A30) the initialize runs for the
# weapon it puts in hand sets the field to the spawn's time before any tick.
# At a spawn into another kit than the one before, the fields a weapon keeps
# through deaths and that the initialize and the activation do not set
# again, or set only for the weapon in hand, get the constructor's values
# (0x2DF0D0): KIT_STATE_FIELDS. A respawn into the same kit keeps them: that
# kit's player is in every world.
KIT_STATE_VA, KIT_STATE_OFFSET = 0x316E57, 3168
KIT_STATE_HOOK = (KIT_STATE_VA, bytes.fromhex("8b168b521c"), KIT_STATE_OFFSET, 0xE8)
KIT_STATE_TICK_FIELD = 0x5A4                  # m_last_tick_time_in_ms, -1 at every spawn
# (weapon offset, size, the constructor's value) set at a spawn into another kit
KIT_STATE_FIELDS = (
    (0x5A8, 4, 0xFFFFFFFF),                   # m_ammo_switch_time_in_ms
    (0x5B1, 1, 0), (0x5B2, 1, 0),             # m_current_ammo_id, m_next_ammo_id
    (0x5E5, 1, 0), (0x5E6, 1, 0),             # m_ammo_in_magazine, m_fire_queue_type
    (0x5E8, 1, 0),                            # m_aimed
    (0x5EC, 4, 6),
    (0x5F1, 1, 0),                            # m_is_round_chambered
    (0x5F5, 1, 0),                            # m_need_to_auto_reload
    (0x5FC, 4, 0), (0x600, 4, 0), (0x604, 4, 0), (0x608, 4, 0),   # 0.0
    (0x60C, 4, 0xFFFFFFFF),
)


# A game's first world of a match (game_world_core::deserialize 0x2D0B70,
# the block 0x2D0FE3..0x2D105C while the world is still frozen: every game's
# at a match's start, a newcomer's, a game's that comes back) gives each
# place of the world an input and a kit choice at the world's time: `call
# 0x2d4ab0` at 0x2D1050 (the current player's input, +32Ch/+330h, into the
# place's input list, core+2FCCh) and `call 0x2d4b50` at 0x2D1055 (a kit
# choice into core+89D8h), edi -> {core, the world's time, place}. Both put
# their entry at the newest end of the list when it has none of that time,
# even after newer entries (inputs and kit choices relayed between the
# server's 0xE5 and the world), where every other writer keeps the lists in
# time order (the network's 0x1FB42A and 0x1FBF00 insert through 0x2D4850).
# And the kit choice was the kit in use (player+115h), not the one the world
# has chosen for the next spawn (place+0Dh, read from the world at 0x2D2A37).
# Each tick 0x321790 sets the place's next kit from the newest entry at or
# before the tick, looked for from the newest end: the world's choice, or a
# choice relayed for later, was replaced by the kit in use, and the newcomer
# respawned that player in another kit than the other games (reported by
# the analysis of the matches after 0x1ce45cbe for joins that were never let
# in). The two calls go to first_load_input and first_load_kit
# (late_join_026g.asm): the same entries, the kit choice being place+0Dh,
# put before the oldest newer entry (0x2D4850), an entry of that time given
# the value as before. With no newer entry the lists end as the game's own
# left them, but for the kit choice's value.
FIRST_LOAD_INPUT_HOOK = (0x2D1050, bytes.fromhex("e85b3a0000"), 3840, 0xE8)
FIRST_LOAD_KIT_HOOK = (0x2D1055, bytes.fromhex("e8f63a0000"), 3920, 0xE8)
FIRST_LOAD_DESERIALIZE_VA = 0x2D0B70

# The replay's seek (game 0x1EE2E0: esi = game, edi = the target; it starts
# from the replay reader [game+53C8h], which only -match_replay sets, and its
# callers are the replay movie's slider and the replay's queued seeks) sets
# the clock to a key frame, re-simulates to the target and sets the clock to
# the target; a weapon's delayed sounds (weapon+9FCh, SOUND_QUEUE) keep the
# times of the old timeline, and the re-simulated ones all come due at once:
# sounds late by the seek's distance, a burst, a queue that fills. For a
# user seek only (`test bl,bl` / `jnz 1EE3B5h`, a key frame in play takes the
# jnz), `lea eax,[edi-3E8h]` at 0x1EE3A3 becomes a jump to seek_clear
# (replay_seek_026g.asm at SEEK_CLEAR_VA, after the pickup code): every
# client weapon (item vtable 0xA0422C) in the 23
# inventory slots of each place's three kits has its queue's functors
# destroyed (0x245C50, which plays nothing), the queue emptied, and its fx
# history (weapon+828h, the duplicate check) emptied, as ~weapon 0x243790
# does; then the lea, and back. A live game never runs the seek.
SEEK_CLEAR_OFFSET = 0xA00
SEEK_CLEAR_VA = SECTION_VA + SEEK_CLEAR_OFFSET
SEEK_CLEAR_HOOK = (0x1EE3A3, bytes.fromhex("8d8718fcffff"), 0, 0xE9)

# Rewritten in place: (address, the original's bytes, the new ones). The
# actual roster count stays what resources and the countdown read; only
# what must survive a growing roster takes the fixed capacity.
LATE_JOIN_PATCHES = (
    # base_match_client::set_players_count, both implementations (the
    # journaling vtable 0xA083D8+34h and the live match_client's
    # 0xA08864+34h): the ED/EE input masks have three bytes from the first
    # connection, whatever the count. `mov eax,3` and nops.
    (0x279610, bytes.fromhex("0fb6442404489983e20703c2c1f803fec0"), bytes.fromhex("b803000000") + b"\x90" * 12),
    (0x27A2E0, bytes.fromhex("0fb6442404489983e20703c2c1f803fec0"), bytes.fromhex("b803000000") + b"\x90" * 12),
    # kd_stats_rule: all twenty entries of its array, which the constructor
    # zeroes. `mov dl,[ecx+577B5h]` -> `mov dl,14h`.
    (0x3237B4, bytes.fromhex("8a91b5770500"), b"\xb2\x14" + b"\x90" * 4),
    # base_game_statistics_handler::start_match: all twenty scores
    # (STATISTICS_COUNT above).
    STATISTICS_COUNT,
    # shared_statistics::serialize and deserialize: twenty records, not the
    # live count (which rewards and event handlers go on reading).
    # `cmp [esi+31E0h],bl` / `cmp bl,[esi+31E0h]` -> `cmp bl,14h`.
    (0x2F5ACF, bytes.fromhex("389ee0310000"), b"\x80\xfb\x14" + b"\x90" * 3),
    (0x2F5AF4, bytes.fromhex("3a9ee0310000"), b"\x80\xfb\x14" + b"\x90" * 3),
    (0x2F5BE6, bytes.fromhex("389ee0310000"), b"\x80\xfb\x14" + b"\x90" * 3),
    (0x2F5C03, bytes.fromhex("3a9ee0310000"), b"\x80\xfb\x14" + b"\x90" * 3),
)
# Calls and jumps into the new code: (address, the original's bytes, the
# entry's offset in the code, 0xE8 call or 0xE9 jmp); the rest of the
# original's bytes become nops.
# The camera's projection (patch 22, FOV_PATCHES below): its first
# instruction, `fld dword [ecx+8Ch]`, jumps to fov_projection, which does the
# whole projection with the angle of the field-of-view setting.
FOV_PROJECTION_VA = 0x242900
FOV_PROJECTION_OFFSET = 576
FOV_PROJECTION_HOOK = (FOV_PROJECTION_VA, bytes.fromhex("d9818c000000"), FOV_PROJECTION_OFFSET, 0xE9)
# The original's whole body, which the self-test reads (int3 after it).
FOV_PROJECTION_BODY = bytes.fromhex(
    "d9818c0000008b442408f30f1000f30f5e4004568b74240883ec0cd95c2408"
    "d98188000000d95c2404f30f110424f30f108190000000f30f5905ecd9a200"
    "e8edc4eaff83c40c8bc65ec20800cccccccc")
LATE_JOIN_HOOKS = (
    (0x2CBF9B, bytes.fromhex("e860c10000"), 3072, 0xE8),         # a player's animations: register_animations
    (0x2D3880, bytes.fromhex("e89bdf0400"), 0, 0xE8),            # a slot's ids: bind_slot
    (0x2D3906, bytes.fromhex("03f28d8de4e30000"), 96, 0xE9),     # twenty histories: history_capacity
    (0x27A23D, bytes.fromhex("881c388b44241c"), 128, 0xE9),      # 0xD8's capability byte: connect_capability
    (0x27A378, bytes.fromhex("83be641c1f0001"), 1856, 0xE9),     # the 0xE4 case: prepare_hook
    (0x1F2013, bytes.fromhex("e8e8000000"), 2048, 0xE8),         # player's destructor: player_destroyed_hook
    (0x27B517, bytes.fromhex("8b8f401c1f00"), 2336, 0xE9),       # on_match_disconnected: disconnect_hook
    (0x219E60, bytes.fromhex("558bec83e4f8"), 2432, 0xE9),       # network_client's destructor: client_destroyed_hook
    (0x23572B, bytes.fromhex("8b8c2498000000"), 3456, 0xE9),     # the hud's lists of players, made again: lists_hook
    (0x39E52, bytes.fromhex("f30f7e00660fd64704"), 3520, 0xE9),  # a box that is no box, in the tree: box_hook
    WEAPON_RANDOM_HOOK,                                          # a spawn's weapons' random state: weapon_random_hook
    KIT_STATE_HOOK,                                              # a spawn's weapons' kept state: kit_state_hook
    FIRST_LOAD_INPUT_HOOK,                                       # a first world's inputs, in time order: first_load_input
    FIRST_LOAD_KIT_HOOK,                                         # a first world's kit choices: first_load_kit
    FOV_PROJECTION_HOOK,                                         # the camera's angle: fov_projection
)
# on_match_ready's jump (HOOKS[0], which goes to the upload code without
# the late join) goes to ready_hook, which goes on to the upload code.
LATE_JOIN_READY_VA = 0x27AEA1
LATE_JOIN_READY_OFFSET = 1664

# engine_world::logic_tick 0x1A030, after the window was shown
# (engine_world+313h): `mov edx,[ebx+8]` / `mov eax,[edx+30h]` /
# `lea ecx,[ebx+8]` / `call eax` (is_application_active) / `test al,al` /
# `jz 1A113h`. Not active: the branch at 0x1A113 calls the game's
# on_waiting_for_render (it sends what is queued and ticks the lobby link)
# and game::tick is not called (transport.md section 6.1). The `jz`
# becomes two nops; the call stays, so whatever it does is still done.
# In the builds of patch revision 5 only (the late join needs every game
# of a match to answer). (address, the original's bytes, the new ones.)
# vostok::render::scene::remove_model 0x14FF60. It looks the model up in the
# scene's list (0x14FF88); when it is not there (`cmp edi,esi` / `jnz`,
# 0x14FF93) the original writes "remove_model: model is not inserted now"
# and goes on all the same: it takes the model's object out of the tree and
# erases the list's end (0x1501B4), which moves what lies after the list
# and adds one to a reference count through it (access violation at
# 0x15EE8D, live 2026-10-13: a game that had loaded a match and never
# entered it, when the server closed its link). The tree's erase before
# that did not fault, so the model's object was in a tree: LIKELY the model
# is another scene's, which holds it and lets go of it in its own time. The
# first instruction of that branch, `cmp [1F1D60Ch],ebx`, becomes a jump to
# the function's own end (0x1501F2): there it lets go of the model it was
# given (the pointer is passed by value, and the function that takes it
# counts it down: `lock xadd [model+0D0h]`, and 0xE0210 at zero), restores
# the three registers it saved and returns (`ret 8`). A jump past that
# (0x150215) would keep the model for ever. The branch's address has a base
# relocation, which is disabled.
REMOVE_MODEL_VA, REMOVE_MODEL_END = 0x14FF9B, 0x1501F2
REMOVE_MODEL = (REMOVE_MODEL_VA, bytes.fromhex("391d0cd6f101"),
                b"\xE9" + struct.pack("<i", REMOVE_MODEL_END - REMOVE_MODEL_VA - 5) + b"\x90")

# The game's own setting `time_floating_factor`: a console variable (the
# object at 0xA9D0D0, registered by 0x851330: its value is the float at
# 0xA799C8 in .data, from 0.001 to 0.5, the two floats the registration
# reads at 0x91A8F0 and 0x927A44). The `game` constructor copies the value
# into the game clock's timer once (0x1E9848: `movss xmm0,[0A799C8h]`, then
# timer+28h at 0x1E986D); nothing else reads it, and it is not among the
# settings the game keeps in user.cfg. When the server tells a game how far
# its clock is off (0xE7 -> floating_timer::set_offset 0x1EE9E0), the clock
# runs at 1 + the factor, or 1 - it, until the whole is made up: `offset /
# factor` long. With the original's 0.05 a game that starts from a world
# 465 ms behind (a round trip of 200 ms) needs 9.3 s, and the server drops
# every input that is more than 250 ms late: for 6 to 9 s after every
# start, late join and resync the player's keys do nothing (live,
# 2026-10-14; 13 to 15 s at a round trip of 300 ms). The default becomes
# 0.3, which the game's own range allows: 1.6 s. Four bytes of data, no
# code and no address (no base relocation is under them). Nothing that a
# match computes reads the factor, so games of either play one match.
CLOCK_FACTOR_VA = 0xA799C8
CLOCK_FACTOR_ORIGINAL, CLOCK_FACTOR = 0.05, 0.3
CLOCK_FACTOR_READ_VA = 0x1E9848               # the constructor's `movss`
CLOCK_FACTOR_REGISTER_VA = 0x851369           # `mov dword [0A9D110h],0A799C8h`
CLOCK_FACTOR_OPTION = 0xA9D0D0                # the console variable; its name at +10h
CLOCK_FACTOR_MIN_VA, CLOCK_FACTOR_MAX_VA = 0x91A8F0, 0x927A44
# .data: the only section but .text that a patch writes into.
DATA_VA, DATA_FILE, DATA_FILE_SIZE = 0xA5E000, 0xA4C400, 0x92200
CLOCK_FACTOR_PATCH = (CLOCK_FACTOR_VA, struct.pack("<f", CLOCK_FACTOR_ORIGINAL), struct.pack("<f", CLOCK_FACTOR))

# game_world_ui::update_ui (0x23B200), when the hud's state has changed:
# while the match waits or counts down (state+138h, the timelimit rule's)
# it shows the countdown (0x236AD0, 0x236B50) and jumps past the rest to the
# players' rows (0x23B328 -> 0x23B421); otherwise it shows the match time
# (0x236A00) and goes on at 0x23B383: the team points (0x2364C0,
# `root.set_game_progress`), in Team Deathmatch the last players
# (0x236610, `root.set_last_players`), and the respawn time (0x236C30,
# `root.set_respawn_time`). The rules fill the state's points every tick,
# the countdown too (tdm 0x316430: the tickets; gather 0x3140C0: the
# points), so they are the match's own then, but the hud kept the bars of
# the match before until play began (seen: 63 and 53, the last match's end,
# under "Awaiting match start"). The jump goes on to 0x23B383 instead: the
# same three, with the match time and the start's tip left out. During the
# countdown the respawn time is 0 (no player waits for one: the saved
# worlds of a real match), which shows an empty text, and the hud movie
# hides the last players while a team has tickets (HUD.as,
# set_game_progress): nothing but the bars changes, and they are drawn as
# play would draw them a few seconds later. Both paths reach 0x23B383 with
# the stack and the registers the code after it reads alike. The jump's
# rel32 holds no address. `jmp 0x23b421` -> `jmp 0x23b383`.
PREGAME_PROGRESS_VA, PREGAME_PROGRESS_TARGET = 0x23B328, 0x23B383
PREGAME_PROGRESS = (PREGAME_PROGRESS_VA, bytes.fromhex("e9f4000000"),
                    b"\xE9" + struct.pack("<i", PREGAME_PROGRESS_TARGET - PREGAME_PROGRESS_VA - 5))

# A field-of-view setting (patch 22). The video options' constructor
# (0x262929) makes option 7, a float slider of snap 1 labelled
# `st_fov_option` in all five languages, and names its console variable by
# `mov eax,offset "fov"` (0x262930; "fov" at 0xA0659C, read nowhere else).
# No console variable is called "fov", so the slider was never shown (the
# menu has no instance of it either; main_menu's own Gameplay slider is
# flash/main_menu/src/SrpFieldOfView.as). `uro_fov` (float at 0xA6FA28, 65.0, saved in user.cfg; the
# console variable at 0xAA6510, its name "uro_fov" at 0xA281D0) is
# registered with the range 0 to 100 and read by nothing. Option 7 stays the
# original's, dead: the Gameplay tab's slider (exe patch 83, `uro_fov` in
# the Settings' call) sets uro_fov, its one owner in the menu (a video
# option named it would write the value it read at the window's opening at
# the video tab's every Apply: options_item_float::apply 0x2616E0).
FOV_VALUE = 0xA6FA28
# The camera's projection (FOV_PROJECTION_HOOK above; 0x242900, slot 0 of
# the vtables of game_camera, lobby_camera, free_fly_camera, demo_camera and
# player_input_handler): far, near and the viewport's aspect on the stack,
# xmm0 = the zoom (this+90h) * 1.134464 (65 degrees in radians, the float at
# 0xA2D9EC, read here alone), then the matrix builder 0xEEE30, `ret 8`. The
# zoom is set at every frame by 0x1F3480: 1 + (target - 1) * the aim's
# progress (weapon+5FCh), the target being a fitted scope's fov_factor
# (scope+114h, 0.25 in all three scopes' configs) or else the weapon's
# 1 / aim_zoom_factor (weapon+5B4h, from 1.0 to 1.2: 1 to 0.833), 1 when no
# weapon is aimed. fov_projection (late_join_026g.asm) passes the same
# arguments to the same builder with the angle
#   65 z + (uro_fov - 65) * max(0, (z - 0.25) / 0.75)  degrees:
# uro_fov unaimed, nearly it with iron sights, and through a scope exactly
# the original's 65 * 0.25, whatever the setting, so no setting magnifies a
# scope more than another. The rest of the original's body stays, never
# reached, with the constant's relocation.
# uro_fov's registration (0x85ADF0): `xorps xmm0,xmm0; movss [least],xmm0`
# becomes `mov dword [least],50.0; nop` (xmm0 is loaded with the most, 100,
# right after). At 0 the projection would divide by tan 0. The setter of every float console variable (0xECB70) stores the
# least for a value out of range or not a number, as the game always did:
# a wrong uro_fov in user.cfg gives 50. The relocation of the address in
# the replaced store (0x85AE0D) is disabled.
FOV_MIN = 50.0
FOV_MINIMUM = (0x85AE06, bytes.fromhex("0f57c0f30f11055465aa00"),
               bytes.fromhex("c7055465aa00") + struct.pack("<f", FOV_MIN) + b"\x90")
FOV_MINIMUM_RELOC = 0x85AE0D
FOV_PATCHES = (FOV_MINIMUM,)
# The high-FOV LOD compensation (patch 40; client_patch.md section 3.37,
# ../docs/notes/fov_lod.md). The game measures a model by its size on the
# screen, through the projection the camera gave: a static model's LOD
# (static_render_model_instance::select_lod 0x16EEC0: type 1, half the
# larger NDC extent of its box, LOD 3 below param2 draws nothing, 0x16F46A)
# and each surface's screen factor (render_surface_instance::
# calculate_screen_factor 0x158D80: the share of the screen times 100; the
# shader LOD, the sun's shadow casters 0x176340, spot shadows, rain
# occluders). They were tuned at 65 degrees or less. A wider angle makes a
# model smaller on the screen, so it lost detail and went out sooner: at
# 100 at 0.53 of the distance (tan 32.5 / tan 50). fov_projection
# (late_join_026g.asm) keeps k = max(1, tan(A/2) / tan(65 z/2)) at
# FOV_LOD_STATE_OFFSET of the state page, A its angle and 65 z the
# original's at that zoom. The two constants' instructions call
# fov_lod_scale and fov_screen_scale, which do the original's
# multiplication and then by k; with the page still zero (before the first
# projection) they leave the original's. Each site held the constant's
# address: its base relocation is disabled (FOV_LOD_RELOCS). Rendering
# only: nothing a match computes reads either value.
# calculate_screen_factor has just spilled the larger extent and 1.0f.
# The two CRT pow paths agree with reloading that float (performance-026g.md).
# Keep the original argument slots and caller cleanup, then scale ST0 as usual.
SCREEN_EXTENT = (0x1590AA, bytes.fromhex("e80119eeff"), bytes.fromhex("d904249090"))
FOV_LOD_HOOKS = (
    (0x16F2A4, bytes.fromhex("f30f5905447a9200"), 1760, 0xE8),  # select_lod's `mulss xmm0,[0x927A44]` (0.5)
    (0x1590AF, bytes.fromhex("d80dd010a700"), 1792, 0xE8),      # the screen factor's `fmul dword [0xA710D0]` (100)
)
FOV_LOD_RELOCS = [0x1590B1, 0x16F2A8]
FOV_LOD_STATE_OFFSET = 0xE50                  # after the scoreboard's (TAB_LIST_STATE_OFFSET)
FOV_LOD_STATE_SIZE = 4
# The screen factors refreshed over five frames, not together (patch 398, #3674).
# scene::calculate_screen_factors (0x150270) refreshes a model's factors (its
# calculate_screen_factor, vtable +64h) when a byte of the model,
# render_model_instance_impl+25Ch, is a multiple of 5, then adds one. The
# constructor (0x159287) sets it 0 and only this loop reads or writes it, so
# the models that came into the scene on one frame (a level's) refreshed
# together: one frame in five was 0.9 ms longer (frame logs, 5 and 16 players).
# The byte is a countdown now: 0, a new model, is refreshed at once as before
# and takes a phase by its place in the list (5, 4, 3, 2, 1); 1 is refreshed
# and goes back to 5; 2..5 count down. The loop's end (`add edi,4 / cmp
# edi,ebp / jnz`, 0x150448) and the call are the original's bytes. The path of
# r_screen_factors_calculation_with_tasks (the byte 0x1F1D98F, off by default:
# every model every frame) is the original's. Rendering only (the factor's
# readers: patch 40 above). Only the function's own branches reach the site,
# at its ends; no base relocation under it.
SCREEN_FACTOR_PHASES = (0x150409, bytes.fromhex(
    "8da42400000000"                              # lea esp,[esp] (alignment)
    "8b37" "8a8e5c020000" "0fb6c1"                # mov esi,[edi] / mov cl,[esi+25Ch] / movzx eax,cl
    "33d2" "bb05000000" "f7f3" "85d2" "0f94c0"    # xor edx,edx / mov ebx,5 / div ebx / test edx,edx / setz al
    "fec1" "888e5c020000" "84c0" "7413"           # inc cl / mov [esi+25Ch],cl / test al,al / jz 0x150448
    "8b4c2464" "8b06" "8b542460" "8b4064" "51" "52" "8bce" "ffd0"),   # the call (+64h)
    bytes.fromhex(
    "bb05000000" "6690"                           # mov ebx,5 (a new model's phase) / nop: the loop at 0x150410
    "8b37" "0fb6865c020000" "ba05000000"          # mov esi,[edi] / movzx eax,byte [esi+25Ch] / mov edx,5
    "83e801"                                      # sub eax,1: CF new, ZF due, else one frame less
    "0f44c2" "0f42c3"                             # cmovz eax,edx (due: 5) / cmovc eax,ebx (new: its phase)
    "88865c020000" "7713"                         # mov [esi+25Ch],al / ja 0x150442 (2..5: not this frame)
    "8b4c2464" "8b06" "8b542460" "8b4064" "51" "52" "8bce" "ffd0"     # the call (+64h)
    "4b" "7503" "83c305"))                        # dec ebx / jnz 0x150448 / add ebx,5 (0 -> 5)

# A battery under the floor (patch 23, client_patch.md section 3.23): the
# Rust patch use_scan (rust/patches/src/use_scan.rs), which is the whole of
# base_player::detect_usable_object (a lohook at its start, use.detect of
# sites_026g.tsv, leaving by its `ret 8`). Until then pickup_below_026g.asm
# at .srp+800h, three hooks inside the native scan; that room is free now.

RUN_UNFOCUSED_VA = 0x1A0E1
RUN_UNFOCUSED_BRANCH_VA = 0x1A0EE
RUN_UNFOCUSED = (RUN_UNFOCUSED_VA, bytes.fromhex("8b53088b42308d4b08ffd084c07423"),
                 bytes.fromhex("8b53088b42308d4b08ffd084c09090"))


def late_join_state_va(code):
    """Where the state page of this late-join code is: the page after it."""
    end = LATE_JOIN_VA + len(code)
    return (end + 0xFFF) // 0x1000 * 0x1000


def death_camera_va(late_join):
    """Where `.srpc` is: the page after the late join's state page."""
    return late_join_state_va(late_join) + LATE_JOIN_STATE_SIZE


# A weapon wears the camouflage its item holds (patch 44, client_patch.md
# section 3.41): weapon_camo_026g.asm, in `.srpw`, the three pages after the
# death camera's (weapon_camo_va): a section of its own until the arena's
# data took its entry of the section table, now the rest of the code section
# `.srpc` at the same addresses (build_image). weapon_cook::
# on_weapon_subresources_ready's `lea eax,[esp+20h] / push eax` (0x24B0D2,
# the model loaded, before it is given to the weapon at 0x243A30) calls
# weapon_ready, which asks for the camouflage's bake of each of the model's
# surfaces when the weapon's merged config has `data/camouflage`, and does
# the two instructions. No base relocation is under the site.
WEAPON_CAMO_SIZE = 0x3000                      # `.srpw`'s three pages: the arena follows them (ARENA_VA)
WEAPON_CAMO_HOOK = (0x24B0D2, bytes.fromhex("8d44242050"), 0, 0xE8)
WEAPON_CAMO_ENTRY = bytes.fromhex("609c89e5") # pushad; pushfd; mov ebp,esp
WEAPON_CAMO_BAKE_NAME = "weapon_camo_on_bake_name"   # the generated entry of weapon_camo.bake_name: the last dword
# Patch 32 grown (client_patch.md section 3.30): weapon_stash_026g.asm at
# WEAPON_STASH_OFFSET of `.srpw`, after the camouflage's code. An upgrade
# window's item the lobby character does not show is shown on it from a
# scratch copy of the account's profile: a weapon no kit holds in the chosen
# kit's hands (find_kit_or_show, at WEAPON_STASH_FIND, which
# weapon_preview_026g.asm's two finds call: -DFIND), armour the chosen kit
# does not wear worn (patch 32's start, exit and setup_profile hooks go to
# the stash's entries first, which go on to patch 32's: -DPREVIEW).
WEAPON_STASH_OFFSET = 0x360
WEAPON_STASH_FIND = 0x0F
WEAPON_STASH_ENTRIES = {0x265E73: (0x00, 0x00), 0x265F44: (0x05, 0x6D), 0x284B10: (0x0A, 0xAD)}
#   hook site: (the stash's entry, patch 32's entry it goes on to)
WEAPON_PREVIEW_FIND_CALLS = (0x2B, 0xCC)       # weapon_preview_026g.section.bin: the two `call FIND`
# A weapon's upgrade window shows the weapon in the air above the lobby's
# workbench (patch 45, README; client_patch.md section 3.42):
# weapon_table_026g.asm at WEAPON_TABLE_OFFSET of `.srpw`, after the stash
# code; its state (WEAPON_TABLE_STATE_SIZE bytes) at WEAPON_TABLE_STATE_OFFSET
# of `.srpd`, after the others'. It begins with a table of five `jmp near`:
# camera (+0), which patch 32's start_cam and exit_cam jump to instead of the
# lobby camera's setter (WEAPON_PREVIEW_CAMERA_JUMPS, -DCAMERA), and the four
# hooks' entries:
# - the lobby camera's tick (0x283EF0, ebx = camera+4), `movss xmm0,
#   [ebx+0C8h]` at 0x284020 (the drag's yaw of the frame; every tick passes
#   it): tick, which turns the weapon by the drag and flies the camera;
# - player::mt_draw (0x2474A0), `cmp byte [ebp-1],0 / jne 247592h` at
#   0x247576 (a player not seen and not the world's own goes to the culled
#   draw): cull, which sends the table's player to the draw path;
# - mt_draw, `cmp byte [ebx+0F49Ch],0 / je 2477C2h` at 0x24778F (the held
#   item's transform: the decal pose's or the hand's): matrix, which gives
#   the table's player's held item the bench's transform, its middle at the
#   bench, once the character makes no player;
# - the lobby camera's on_mouse_move (0x283D30), `test byte [eax+0Ch],52h /
#   setne al` at 0x283D81 (its drag buttons): left, which at the bench also
#   drags with the left button pressed off the movie (is_mouse_over_ui);
# - the camera's tick, `call 0x2844D0` at 0x284309 (its collision ray from
#   the point back to the eye, which shortens the distance at a hit): ray,
#   which casts none while the camera is the table's (round 5c).
# No base relocation is under a site; the code holds no absolute address but
# the game's functions' and finds its state with call/pop.
WEAPON_TABLE_OFFSET = 0x6B0                    # round 5d: 0x800 until it outgrew the page (the stash ends at +6A5h)
WEAPON_TABLE_STATE_OFFSET = 0xF00
WEAPON_TABLE_STATE_SIZE = 0xF4                 # the view's two mouse deltas and three AXES rows after TURN_SIN
# The interface other patches read (weapon decals): while the state's TABLE
# (+0) and READY (+28h) are 1, the transform the held weapon was last drawn
# with at the bench, a float4x4 in rows (v * M, as the game's: row 3 the
# translation), at +WEAPON_TABLE_MATRIX_OFFSET of the state, and a u32 stamp
# at +WEAPON_TABLE_STAMP_OFFSET that grows by 1 at each one written.
WEAPON_TABLE_STAMP_OFFSET = 0x48
WEAPON_TABLE_MATRIX_OFFSET = 0x50
WEAPON_PREVIEW_CAMERA_JUMPS = (0x68, 0xA8)     # weapon_preview_026g.section.bin: the two `jmp CAMERA`
WEAPON_TABLE_ENTRIES = (0x0, 0x5, 0xA, 0xF, 0x14, 0x19)  # camera, tick, cull, matrix, left, ray: `jmp near` each
# A weapon's upgrade window shows an upgrade dropped on the weapon at once
# (patch 48, README; client_patch.md section 3.45): upgrade_preview_026g.asm
# at UPGRADE_PREVIEW_OFFSET of `.srpw`, a page of its own (the second page is
# the weapon decals', patch 47); its state at UPGRADE_PREVIEW_STATE_OFFSET of
# `.srpd`, after the patches' mount's (MOUNT_STATE_OFFSET) and before patch
# 32's (WEAPON_PREVIEW_STATE_OFFSET). Seven `jmp near`, the entries:
# - relocate_upgrade_item's handler (0x29A8B0), `mov edx,[esi+4620h]` at
#   0x29A9B2 (before its `46 01` is written): relocate, which queues the
#   change for the window's weapon and makes the character again at once;
# - drop_upgrade_item's handler (0x29A9D0), `mov ecx,[esi+4620h]` at
#   0x29AACF (before patch 30's `46 02`): drop, the same;
# - the 0x87 reader (0x270260), `call 0x270320` at 0x270313, its last call:
#   account, the server's account answers the oldest queued change;
# - patch 32's two `call FIND` (WEAPON_PREVIEW_FIND_CALLS): find, which calls
#   weapon_stash_026g.asm's find_kit_or_show and builds the window's weapon
#   from the scratch with the queue applied;
# - setup_profile past its early return, `cmp dword [ebx+0D2C4h],-1` at
#   0x284B89: again, which returns when the player being made is of the
#   kit's id and revision asked;
# - on_player_ready, `cmp byte [ebx+0D2C9h],0` at 0x284F7F: made, a log line
#   with the time the lobby character's player took;
# - setup_profile's early return, `cmp byte [ebx+0D2C8h],0` at 0x284B7C (its
#   last test before `jz 284CF8h`): early, which for the lobby's own
#   character returns early only while no player is being made (patch 32's
#   window closed while its scratch's player was being made: the owner's
#   report of 2026-10-23, client_patch.md section 3.42).
# No base relocation is under a site and no branch aims inside one; the code
# holds the absolute addresses of its state, patch 32's and its strings (the
# exe is never rebased).
UPGRADE_PREVIEW_OFFSET = 0x2000
UPGRADE_PREVIEW_STATE_OFFSET = 0xD60
UPGRADE_PREVIEW_STATE_SIZE = 0xA0
UPGRADE_PREVIEW_FIND = 0x0F
UPGRADE_PREVIEW_ENTRIES = (0x0, 0x5, 0xA, 0xF, 0x14, 0x19, 0x1E)  # relocate, drop, account, find, again, made, early
# a dword after the entries: patch 68's entry weapon_kit.preview_apply (the Rust
# patch weapon_kit, a generated entry that aligns the stack), which the build writes once the arena
# is linked (0 in the file and without an arena: patch 48's own apply)
UPGRADE_PREVIEW_KIT_APPLY = 0x23
WEAPON_KIT_PREVIEW_APPLY = "weapon_kit_on_preview_apply"   # the generated entry of weapon_kit.preview_apply
# the dword after it: patch 418's entry range_bench.find (the Rust patch range_bench: the shooting range's
# sandbox weapon, which no inventory holds, shown on the lobby's character from patch 32's scratch), which
# its find calls for an item no kit and no stash shows (0 in the file and without an arena: no call)
UPGRADE_PREVIEW_BENCH_FIND = 0x27
RANGE_BENCH_FIND = "range_bench_on_find"   # the generated entry of range_bench.find
UPGRADE_PREVIEW_HOOKS = (
    (0x29A9B2, bytes.fromhex("8b9620460000"), 0x0, 0xE8),          # relocate_upgrade_item: relocate
    (0x29AACF, bytes.fromhex("8b8e20460000"), 0x5, 0xE8),          # drop_upgrade_item: drop
    (0x270313, bytes.fromhex("e808000000"), 0xA, 0xE8),            # the 0x87 reader's last call: account
    (0x284B89, bytes.fromhex("83bbc4d20000ff"), 0x14, 0xE8),       # setup_profile past its early return: again
    (0x284F7F, bytes.fromhex("80bbc9d2000000"), 0x19, 0xE8),       # on_player_ready: made
    (0x284B7C, bytes.fromhex("80bbc8d2000000"), 0x1E, 0xE8),       # setup_profile's early return: early
)
UPGRADE_PREVIEW_EXITS = (0x284CF8,)   # setup_profile's epilogue (upgrade_preview_026g.asm SETUP_DONE)
WEAPON_TABLE_HOOKS = (
    (0x284020, bytes.fromhex("f30f1083c8000000"), 0x5, 0xE8),        # the camera's tick: tick
    (0x247576, bytes.fromhex("807dff007516"), 0xA, 0xE8),            # mt_draw's culled player: cull
    (0x24778F, bytes.fromhex("80bb9cf4000000742a"), 0xF, 0xE8),      # mt_draw's held item's transform: matrix
    (0x283D81, bytes.fromhex("f6400c520f95c0"), 0x14, 0xE8),        # the camera's drag buttons: left
    (0x284309, bytes.fromhex("e8c2010000"), 0x19, 0xE8),            # the camera's collision ray: ray
)

# Decals on a weapon (patch 47, README; client_patch.md section 3.44):
# weapon_decals_026g.asm at WEAPON_DECALS_OFFSET of `.srpw`, after patch
# 45's code (the section's second page until patch 45 grew, 2026-10-29); its state (WEAPON_DECALS_STATE_SIZE bytes: the left button's
# press) at WEAPON_DECALS_STATE_OFFSET of `.srpd`, after patch 45's, whose
# published transform (WEAPON_TABLE_MATRIX_OFFSET) it reads, as patch 32's
# mode and item. It begins with seven `jmp near`: lookup (+0) and fill (+5), which patch 44 calls
# once each (WEAPON_CAMO_DECALS_CALLS: what a weapon's bake paints, the
# camouflage and the decals of `data/decals`), and the decal editor's four
# sites, for a weapon above the workbench:
# - the preview's pick, `call 0x264960` at 0x265999 of lobby_character's
#   per-frame decal preview (0x265980): pick;
# - the preview's matrix, `call 0x263D00` at 0x2659B2: decode;
# - the editor's bake, 0x2641A0 (`push ebp / mov ebp,esp / and esp,-8`, the
#   entry): `jmp bake` and a nop;
# - the start's query, `call 0x264CF0` at 0x263938 (the end of 0x2636B0):
#   start;
# - the character's mouse key handler, 0x265C20 (`push ebp / mov ebp,esp /
#   and esp,-8`, the entry; in the input vtable 0xA09F6C): `jmp click` and a
#   nop: the left button places the decal on a click, not after a drag.
# Two of them hold for armour too (the owner's crash of 2026-11-26, a "change"
# clicked before the server's answer): start goes on only when the host
# holds the edited decal, and the preview's textures, `call 0x264F80` at
# 0x264F4D in the host's config callback 0x264EA0: textures, only when the
# merged config has the decal's entry (else the edit ends, the callback's
# bake skipped: WEAPON_DECALS_AFTER_HOST_BAKE).
# No base relocation is under a site and no branch aims inside one.
WEAPON_DECALS_OFFSET = 0x1200                  # 0x1000 until patch 45 read the lobby's spot (2026-10-29)
WEAPON_DECALS_ENTRIES = (0x0, 0x5, 0xA, 0xF, 0x14, 0x19, 0x1E, 0x23)  # lookup, fill, pick, decode, bake, start,
#                                                                       click, textures
WEAPON_DECALS_AFTER_HOST_BAKE = 0x264F68       # textures' way back when it ends the edit: 0x264EA0's epilogue
WEAPON_DECALS_STATE_OFFSET = 0xFF4            # after patch 45's three AXES rows
WEAPON_DECALS_STATE_SIZE = 12
WEAPON_DECALS_HOOKS = (
    (0x265999, bytes.fromhex("e8c2efffff"), 0xA, 0xE8),         # the preview's pick
    (0x2659B2, bytes.fromhex("e849e3ffff"), 0xF, 0xE8),         # the preview's matrix
    (0x2641A0, bytes.fromhex("558bec83e4f8"), 0x14, 0xE9),      # the editor's bake
    (0x263938, bytes.fromhex("e8b3130000"), 0x19, 0xE8),        # the start's query
    (0x265C20, bytes.fromhex("558bec83e4f8"), 0x1E, 0xE9),      # the mouse key handler
    (0x264F4D, bytes.fromhex("e82e000000"), 0x23, 0xE8),        # the preview's textures
)
WEAPON_CAMO_DECALS_CALLS = (0x0, 0x5)                           # the entries patch 44 calls

# The artefacts (patch 54, README; client_patch.md section 3.51; the rules:
# ../docs/notes/artefacts.md): artefacts_026g.asm in the arena's block
# artefacts.code (ARENA below). Its numbers are the artefacts'
# configs' (release/content.tsv, artefacts.tsv). It begins with ten
# `jmp near`, one for each site, each a global symbol the hook jumps to:
# - Spring's loader 0x33ACF0, `mov dword [esi+48h],13h` at 0x33AE13 (its
#   active's third node): loader. The passive's second node (+350h,
#   max_carried_weight 0 in retail) becomes aim_time (49) with the value of
#   `passive/aim_time_mod`; two more nodes are the active's: +3B8h aim_time
#   with `active/aim_time_mod`, +3C8h list 42 with
#   `active/stopping_power_mod`;
# - the link of Spring's active nodes, 0x311BC0 (`push ebx / push esi /
#   mov esi,eax / mov eax,[esi+250h]`, the entry): link the two too;
# - their unlink, 0x311DA0 (`push ebx / mov ebx,[esp+8]`, the entry): unlink;
# - Lifebone's enable_active after its remove_affects, `mov ecx,[edi+250h]`
#   at 0x3122AA: every body part's pool (pain, body, head, both hands, both
#   legs) filled to its maximum (increase_health, as a medkit);
# - artefact_base::action 0x313300 (`push esi / mov esi,ecx / cmp dword
#   [esi+280h],3`, the entry): a key-down activates every ready artefact of
#   the pressed one's class in the artefact slots, as action activates one,
#   and returns; a key-up goes on in action;
# - the player's stagger 0x2DBCD0, `movss xmm2,[esi+31Ch]` at 0x2DBD89 (the
#   recent hits' stopping power summed): the sum times max(0, 1 + list 42),
#   list 42 (artefact_synergy) being read by no code of 0.26g and set by no
#   config, so an active Spring's -1 takes the slow away;
# - Onyx's hit callback 0x312BF0, `cmp dword [ecx+280h],3` at 0x312C03 (after
#   its hit type test): an active Onyx that is not the first active one of
#   the slots leaves the hit as it is (`ret 0Ch`), so n active Onyx reduce a
#   hit once; the passive as before. With the action's entry: each Onyx
#   fired with others adds 1 s to the active time (+F14h) of all of them;
# - Onyx's client update 0x25F640, `mov ecx,[ebx-0C30h] / push 0BB8h` at
#   0x25F9DD (its activation hint's set_parameterized_message): the time on
#   screen is the active's time left (the hud writes it for the hint's %s),
#   and only the first Onyx of the slots fired by the same press shows it;
# - Spring's passive link 0x311AD0 (`push ebx / push esi / mov esi,eax /
#   mov eax,[esi+250h]`, the entry) and unlink 0x311D10 (`push ebx / mov
#   ebx,[esp+8]`): Spring II's passive reload node in and out (patch 109's
#   entry artefact_skills_on_spring_reload gives both reload nodes their values
#   at the link); the active's reload node goes with the active's.
# The four nodes are after a Spring's own fields: the two sizes of a Spring,
# artefact<artefact_spring_core> (0x3B8, 0x25E7A8) and the bare core (0x398,
# 0x2EEA74), become ARTEFACTS_SPRING_SIZE. No base relocation is under a
# site and no branch aims inside one; the code holds the absolute addresses
# of its two names (the exe is never rebased).
ARTEFACTS_HOOKS = (
    (0x33AE13, bytes.fromhex("c7464813000000"), "artefacts_loader", 0xE9),        # Spring's loader: its active's third node
    (0x311BC0, bytes.fromhex("53568bf08b8650020000"), "artefacts_link", 0xE9),    # Spring's active link
    (0x311DA0, bytes.fromhex("538b5c2408"), "artefacts_unlink", 0xE9),            # Spring's active unlink
    (0x3122AA, bytes.fromhex("8b8f50020000"), "artefacts_lifebone", 0xE9),        # Lifebone's enable_active
    (0x313300, bytes.fromhex("568bf183be8002000003"), "artefacts_fire", 0xE9),    # artefact_base::action: its entry
    (0x2DBD89, bytes.fromhex("f30f10961c030000"), "artefacts_stagger", 0xE9),     # the player's stagger: its sum
    (0x312C03, bytes.fromhex("83b98002000003"), "artefacts_onyx", 0xE9),          # Onyx's hit callback: its state test
    (0x25F9DD, bytes.fromhex("8b8bd0f3ffff68b80b0000"), "artefacts_popup", 0xE9), # Onyx's client update: its pop-up
    (0x311AD0, bytes.fromhex("53568bf08b8650020000"), "artefacts_link_passive", 0xE9),   # Spring's passive link
    (0x311D10, bytes.fromhex("538b5c2408"), "artefacts_unlink_passive", 0xE9),           # Spring's passive unlink
)
ARTEFACTS_BACKS = (0x33AE1A, 0x311BCA, 0x311DA5, 0x3122B0, 0x31330A, 0x2DBD91, 0x312C0A,
                   0x25F9E8, 0x311ADA, 0x311D15)  # where each goes on (the pop-up's skip: 0x25F9F8)
ARTEFACTS_EXITS = (0x25F9F8,                    # the Onyx pop-up's skip past set_parameterized_message (POPUP_SKIP)
                   0x3135BD)                    # an active's end from its cooldown on (COOLDOWN_START: recool)
ARTEFACTS_SPRING_SIZE = 0x3F8                  # the active's two nodes at +3B8h and +3C8h, Spring II's at +3D8h, +3E8h
ARTEFACTS_SIZES = (
    (0x25E7A8, bytes.fromhex("b8b8030000"), b"\xB8" + struct.pack("<I", ARTEFACTS_SPRING_SIZE)),
    (0x2EEA74, bytes.fromhex("b898030000"), b"\xB8" + struct.pack("<I", ARTEFACTS_SPRING_SIZE)),
)

# The kit keys and the match chat option (patch 58, README; client_patch.md
# section 3.53; the rules: ../docs/notes/match-hud-options.md):
# match_keys_026g.asm in the arena's blocks match_keys.code and
# match_keys.state (ARENA below), three entries:
# - the game world's on_keyboard_action 0x25CD00 at its kind's test,
#   `cmp dword [ebp+10h],1 / jnz near 0x25CF0D` at 0x25CD41 (after the Tab
#   test; edi = its input handler): a key 1, 2 or 3 going down while the hud
#   shows the cursor (the kits) invokes the hud movie's
#   root.select_kit_key(kit), then the function goes on as before at
#   0x25CD4B or 0x25CF0D (the key is not taken);
# - the game world's constructor's `call 0x233810` (the hud's constructor)
#   at 0x1F6845: the hud made, then a cc_bool named as the gameplay options'
#   dead option 4 ("g_private_messages_in_game" 0xA064FC) registered on the
#   option's byte, saved in user.cfg, before the configs run and the options
#   look their variables up;
# - process_incoming_text_message's `call 0x208AD0` (add_message) at
#   0x26B916: with the option on, in a match, a player's line on a channel
#   the hud shows (3, 5..10) is dropped (`ret 14h`, add_message's).
# No base relocation is under a site and no branch aims inside one.
# And a slot (MATCH_KEYS_POLL_SLOT): the game world's input handler's +14h
# (its vtable 0x9FC588; `ret 4` at 0x75AF0 in the original), which the input
# world's tick (0x3B7BD0) calls for every handler after it polled the devices
# and before they hand out the keys: match_keys_poll sets the kits' screen's
# state from the hud's cursor and GetTickCount (CLOSED; OPENING from the
# first poll the kits are up at, with its time; OPEN from the first poll 1
# s, KIT_KEYS_DELAY, after it), and a key picks a kit only in OPEN: a key
# that went down in the frame the kits came, in play, is handed out in their
# first tick and picks nothing, nor does one pressed in their first second
# (the owner, 2026-10-25: "I press 3 mid-fight to heal with the medkit, I
# die, and I swap to my 3rd kit"; then: ignore them for 300 ms; 1 s since 2026-11-18).
# The Rattle, artefact type 8 (patch 59 with the Sponge, README; client_patch.md
# section 3.53; docs/notes/rattle.md): rattle_026g.asm's nine entries and
# stubs, then the C code of rattle_026g.c and its constant data, in the
# arena's block rattle.code; the C code's state (rt_g: the steps' pending
# quiet) in rattle.state, zeroed. 0.20e left artefact_rattle_core's effect
# as stubs (0.26g's vtable 0xA06124 too): the Rattle gets a vtable of its own
# with an active of a duration, and quiets the sounds its carrier makes, for
# others and for himself alike. Nine hooks, `call` or `jmp` to an entry:
# - the artefact cook's case for type 8, `call 0x25FA10` at 0x25E72C:
#   Rattle's constructor, then the Rattle's vtable and its config's numbers;
# - on_player_sound_event 0x2A6470 (its entry, `mov eax,ecx / mov
#   edx,[eax+3Ch]`; the feet, a jump's included, and the rustles) and
#   on_landing's step (`call 0x23FBE0` at 0x1F3BB6): run with the player's
#   steps' quiet pending;
# - 0x657C0's point proxy (`call 0x64F80` at 0x65874): marked with that
#   quiet (u16 at proxy+3Ah);
# - play_sound_callback's point proxy (`call 0x65670` at 0x297F79): a fire
#   state's marked with its weapon user's shot quiet;
# - calculate_hdr_audio_frame (sound thread), its stores of a propagator's
#   amplitude (`movss [esi+4Ch],xmm0` at 0x5CA37) and HDR loudness (`movss
#   [esi+40h],xmm0` at 0x5C8BA): x the proxy's gain, + 20 log10 of it;
# - the hud proxies of the same two (`call 0x65100` at 0x65803 and
#   0x297F5E: one's own steps and shots in first person): marked as the
#   point proxies.
# The object grows from Rattle's 360h to RATTLE_OBJECT_SIZE (the cook's size
# 0x25E7C9). No base relocation is under a site and no branch aims inside one.
RATTLE_HOOKS = (
    (0x25E72C, bytes.fromhex("e8df120000"), "rattle_construct", 0xE8),       # the cook's case for type 8
    (0x2A6470, bytes.fromhex("8bc18b503c"), "rattle_steps", 0xE9),           # on_player_sound_event's entry
    (0x1F3BB6, bytes.fromhex("e825c00400"), "rattle_landing", 0xE8),         # on_landing's step
    (0x065874, bytes.fromhex("e807f7ffff"), "rattle_point", 0xE8),           # 0x657C0's point proxy
    (0x297F79, bytes.fromhex("e8f2d6dcff"), "rattle_shot", 0xE8),            # play_sound_callback's point proxy
    (0x05CA37, bytes.fromhex("f30f11464c"), "rattle_amplitude", 0xE9),       # a propagator's amplitude
    (0x05C8BA, bytes.fromhex("f30f114640"), "rattle_loudness", 0xE9),        # its HDR loudness
    (0x065803, bytes.fromhex("e8f8f8ffff"), "rattle_hud", 0xE8),             # 0x657C0's hud proxy
    (0x297F5E, bytes.fromhex("e89dd1dcff"), "rattle_shot_hud", 0xE8),        # play_sound_callback's hud proxy
)
RATTLE_OBJECT_SIZE = 0x378                                                    # struct rattle (rattle_026g.c)
RATTLE_SIZES = ((0x25E7C9, bytes.fromhex("b860030000"), b"\xB8" + struct.pack("<I", RATTLE_OBJECT_SIZE)),)

MATCH_KEYS_HOOKS = (
    (0x25CD41, bytes.fromhex("837d1001" "0f85c2010000"), "match_keys_keyboard", 0xE9),   # on_keyboard_action: the kind
    (0x1F6845, bytes.fromhex("e8c6cf0300"), "match_keys_hud", 0xE8),          # the hud's constructor call
    (0x26B916, bytes.fromhex("e8b5d1f9ff"), "match_keys_chat", 0xE8),         # a received line's add_message
)
MATCH_KEYS_BACKS = (0x25CD4B, 0x25CF0D)        # on_keyboard_action: a key down, any other
MATCH_KEYS_POLL_SLOT = (0x9FC59C, struct.pack("<I", 0x75AF0), "match_keys_poll")   # the handler's slot +14h

# The key that hides the interface (patch 62, README; client_patch.md section
# 3.54; the rules: ../docs/notes/hide-ui-key.md): hide_ui_026g.asm in the
# arena's blocks hide_ui.code and hide_ui.data (ARENA below), three entries:
# - the game world's on_keyboard_action 0x25CD00, its case of action 19h
#   (toggle_replay_ui, F11; the switch's table 0x25CF30 + 8 * 4), `mov
#   esi,[esp+10h] / cmp dword [esi+18h],0 / jz 0x25CF0D` at 0x25CED1: with
#   the replay's movie (the handler's +18h) it goes on at 0x25CEDB as before;
#   without it the hud movie ([[hud+8]+108h]+4, the hud the handler's +4) is
#   asked root.interface_hidden and it and the player icons' movie
#   ([[hud+10h]+108h]+4) get root.hide_interface(not that), whatever the
#   cursor; both ways the key is not taken (0x25CF0D). Not the game world's
#   show_ui (0x1F95F0): the movies it hides stand still, and what came
#   meanwhile played at once when shown (the owner's test of 64ce3ce7);
# - lobby_menu::on_keyboard_action's `call 0x207D50` (get_binded_action,
#   kind 2) at 0x26CCD2: a key with no lobby action is asked again for kind
#   1; toggle_replay_ui invokes the lobby movie's root.toggle_interface and
#   returns at 0x26CCAE (al 1: taken, the movie does not get the key); any
#   other key, while the movie answers root.interface_hidden true, returns at
#   0x26CDD2 (the key to the movie, which shows the interface; no window key,
#   no F6 Play).
# - initialize_match's `call 0x511600` (Invoke, root.reset) at 0x234AE8 (ecx
#   the hud movie, ebp the hud): the reset, then the hud and the player icons'
#   root.hide_interface(false): a new match starts shown (the movies are the
#   last match's).
# No base relocation is under a site and no branch aims inside one.
HIDE_UI_HOOKS = (
    (0x25CED1, bytes.fromhex("8b742410" "837e1800" "7432"), "hide_ui_match", 0xE9),   # on_keyboard_action: case 19h
    (0x26CCD2, bytes.fromhex("e879b0f9ff"), "hide_ui_lobby", 0xE8),                 # the lobby's binder call
    (0x234AE8, bytes.fromhex("e813cb2d00"), "hide_ui_reset", 0xE8),                 # a match's root.reset
)
# The options' controls (the same patch): the six functions of game_options
# that read the table of 28h rows at 0xA9DB28 read `controls` (hide_ui.data:
# the game's rows and CONTROLS_ADDED, in the order the options list them)
# instead: (site, its bytes, where in
# them the address is, the row's field it names) and (site, its bytes, where
# the count 28h is).
HIDE_UI_TABLE = 0xA9DB28
HIDE_UI_ROWS = 0x28
HIDE_UI_TABLE_REFS = (
    (0x201150, bytes.fromhex("b828dba900"), 1, 0x0),           # the conflicts' loop: mov eax,table
    (0x201248, bytes.fromhex("be2cdba900"), 1, 0x4),           # the conflict message: mov esi,table+4
    (0x2013BF, bytes.fromhex("0528dba900"), 1, 0x0),           # a key set: add eax,table
    (0x201A19, bytes.fromhex("be34dba900"), 1, 0xC),           # the movie's rows: mov esi,table+0Ch
    (0x201D05, bytes.fromhex("c744240c28dba900"), 4, 0x0),     # the keys from the binder: mov [esp+0Ch],table
    (0x201F2B, bytes.fromhex("be38dba900"), 1, 0x10),          # the apply: mov esi,table+10h
)
HIDE_UI_TABLE_COUNTS = (
    (0x201159, bytes.fromhex("c744241828000000"), 4),
    (0x20124D, bytes.fromhex("bb28000000"), 1),
    (0x20140B, bytes.fromhex("80fb28"), 2),
    (0x201A1E, bytes.fromhex("c744244428000000"), 4),
    (0x201D0D, bytes.fromhex("c744241028000000"), 4),
    (0x201F34, bytes.fromhex("c745f828000000"), 3),
)


def hide_ui_table_writes(linked):
    """[(site, its bytes, the new bytes)] of the six functions' table and
    counts, `controls` being the link's."""
    table = linked.symbols["controls"]
    out = [(va, old, old[:at] + struct.pack("<I", table + field) + old[at + 4:])
           for va, old, at, field in HIDE_UI_TABLE_REFS]
    out += [(va, old, old[:at] + bytes([HIDE_UI_ROWS + len(CONTROLS_ADDED)]) + old[at + 1:])
            for va, old, at in HIDE_UI_TABLE_COUNTS]
    return out


# The rows `controls` adds to the game's 28h: (action, label key). Patch
# 78's carry key (../docs/notes/held_artefact_transfer.md) is the game's own
# action `artefact` (23h), which nothing in the game reads; its default H is in
# its row of the moved action table (patch 149's `actions`, below), the game's
# row having none. Patch 149's sixteen
# (../docs/notes/item-hotkeys.md) are `actions`' (below).
CONTROLS_ADDED = ((0x19, "st_hide_interface_action"), (0x23, "st_hold_artifact_action"),
                  (0x37, "st_ptt_nearby_action"), (0x1A, "st_screenshot_action"),
                  (0x1B, "st_screenshot_no_ui_action"),
                  (0x4A, "st_use_onyx_action"),
                  (0x4B, "st_use_spring_action"),
                  (0x4C, "st_use_lifebone_action"),
                  (0x4D, "st_use_bandages_action"),
                  (0x4E, "st_use_medkit_action"),
                  (0x4F, "st_use_military_medkit_action"),
                  (0x50, "st_use_blackmarket_medkit_action"),
                  (0x51, "st_use_science_medkit_action"),
                  (0x52, "st_use_antitoxin_action"),
                  (0x53, "st_use_painkiller_action"),
                  (0x54, "st_use_rgd5_action"),
                  (0x55, "st_use_rdgm_action"),
                  (0x56, "st_use_trap_action"),
                  (0x57, "st_use_oxygen_tank_action"),
                  (0x58, "st_use_next_artefact_action"),
                  (0x59, "st_use_next_medkit_action"),
                  (0x5A, "st_srp_scope_next_action"),     # patch 206's second sight switch, default Y
                  (0x5B, "st_ptt_all_action"),            # patch 66's push-to-talk of the radio to all, default I
                  (0x5C, "st_srp_reticle_next_action"),
                  (0x61, "st_srp_reticle_previous_action"),
                  (0x5D, "st_srp_reticle_size_action"),
                  (0x5E, "st_srp_reticle_colour_action"),
                  (0x5F, "st_srp_reticle_brighter_action"),
                  (0x60, "st_srp_reticle_dimmer_action"),
                  (0x62, "st_kb_pump_weapon"),
                  (0x63, "st_srp_call_companion_action"),  # patch 611, default B
                  (0x64, "st_srp_night_vision_action"))  # patch 632, default L

# A key per item type uses it (patch 149, README; client_patch.md section
# 3.105; the rules: ../docs/notes/item-hotkeys.md). The game's action table (60
# rows of 20 bytes at 0xA74AF0: name, id, kinds, toggle, default key's name)
# ends where the key names' table begins (0xA74FA0), so its rows are moved:
# `actions` (item_hotkeys_026g.asm, the arena's block item_hotkeys.data) is the
# game's 60, sixteen more (ids 4Ah..59h, ITEM_HOTKEYS_BINDER below), patch 206's scope_next (5Ah,
# default Y) and patch 66's ptt_all (5Bh, kind 8, default I), then patch 396's six reticle controls.
# The four functions of the key binder that read the table by its
# address read `actions`: (site, its bytes, where in them the address is, the
# row's field it names); the binder's construction compares its pointer with
# the table's end (ITEM_HOTKEYS_TABLE_END), the other three count its bytes,
# 4B0h (ITEM_HOTKEYS_TABLE_COUNTS: site, bytes, where the count is). Every
# other reader takes a row through a binding's description pointer. Patch 78's
# default H for `artefact` (set_default_controls 0x2078A0 binds a row's +10h at
# the binder's construction, before user.cfg) is in the moved row: the game's
# row 0xA74D5C has none and is no longer read. Each address has its base
# relocation, kept: the new one is the image's too (the arena); no relocation
# is under a count.
ITEM_HOTKEYS_TABLE = 0xA74AF0
ITEM_HOTKEYS_GAME_ROWS = 60
ITEM_HOTKEYS_ROWS = 87
ITEM_HOTKEYS_TABLE_REFS = (
    (0x20755B, bytes.fromhex("b8f04aa700"), 1, 0x0),           # the binder's construction: mov eax,table
    (0x2078AB, bytes.fromhex("8b83004ba700"), 2, 0x10),        # set_default_controls: mov eax,[ebx+table+10h]
    (0x2078B5, bytes.fromhex("8bbbf04aa700"), 2, 0x0),         # its name: mov edi,[ebx+table]
    (0x2079E5, bytes.fromhex("3b90f44aa700"), 2, 0x4),         # id_to_action_name: cmp edx,[eax+table+4]
    (0x207A52, bytes.fromhex("8b0485f04aa700"), 3, 0x0),       # its name: mov eax,[eax*4+table]
    (0x207AE6, bytes.fromhex("8b86f04aa700"), 2, 0x0),         # action_name_to_ptr: mov eax,[esi+table]
    (0x207B65, bytes.fromhex("8d0485f04aa700"), 3, 0x0),       # its row: lea eax,[eax*4+table]
)
ITEM_HOTKEYS_TABLE_END = (0x20756C, bytes.fromhex("3da04fa700"), 1)    # the construction: cmp eax,table end
ITEM_HOTKEYS_TABLE_COUNTS = (
    (0x2078F0, bytes.fromhex("81fbb0040000"), 2),              # set_default_controls: cmp ebx,4B0h
    (0x2079F1, bytes.fromhex("3db0040000"), 1),                # id_to_action_name: cmp eax,4B0h
    (0x207B01, bytes.fromhex("81feb0040000"), 2),              # action_name_to_ptr: cmp esi,4B0h
)


def item_hotkeys_table_writes(linked):
    """[(site, its bytes, the new bytes)] of the four functions' table, end
    and counts, `actions` being the link's."""
    table, size = linked.symbols["actions"], 20 * ITEM_HOTKEYS_ROWS
    put = lambda old, at, value: old[:at] + struct.pack("<I", value) + old[at + 4:]
    out = [(va, old, put(old, at, table + field)) for va, old, at, field in ITEM_HOTKEYS_TABLE_REFS]
    va, old, at = ITEM_HOTKEYS_TABLE_END
    out.append((va, old, put(old, at, table + size)))
    out += [(va, old, put(old, at, size)) for va, old, at in ITEM_HOTKEYS_TABLE_COUNTS]
    return out


# The key binder's bindings, more of them (the same patch). The binder (a heap
# object of 364h bytes, game+5344h) is 48h bindings of 0Ch bytes indexed by
# the action id ({description, key, second key}), then the game at +360h. Its
# readers (every load of game+5344h, 16, and the bind commands' +64h): the
# allocation (0x1EA265), the construction (0x207544 the memset, 0x20754D the
# game's place), get_binded_action (0x207D87, its loop over the bindings),
# bind_key (0x207E8E: its loop clearing the key from the others, 6 bindings a
# pass), the bind command's save (0x207524), the key names' translation
# (0x207937, the game at +360h); the options, the hud, the chat and the input
# handlers index a binding by an action id (layout unchanged), unbind
# (0x207FF0) too. The binder becomes ITEM_HOTKEYS_BINDINGS bindings (a multiple
# of 6, under 80h: get_binded_action's count is a signed byte), the game after
# them. 48h and 49h stay without an action: 48h is the options' "no key being
# set" (game_options +3Ch), 49h get_binded_action's "none", and the binding an
# unbind of an unknown name clears (0x20801D: in the game, past the binder's
# 364h bytes). (site, its bytes, where in them the value is, its size, what it
# is: "bytes" the bindings' size, "end" the game's place (the same), "object"
# the allocation, "count" the bindings, "passes" bind_key's passes of 6.)
ITEM_HOTKEYS_BINDINGS = 0x66
ITEM_HOTKEYS_BINDER = (
    (0x1EA265, bytes.fromhex("b864030000"), 1, 4, "object"),          # the game's init: mov eax,364h / call alloc
    (0x207544, bytes.fromhex("6860030000"), 1, 4, "bytes"),            # the construction: push 360h (memset)
    (0x20754D, bytes.fromhex("898660030000"), 2, 4, "end"),            # mov [esi+360h],eax (the game)
    (0x207524, bytes.fromhex("81fa60030000"), 2, 4, "bytes"),          # the bind command's save: cmp edx,360h
    (0x207937, bytes.fromhex("8b8860030000"), 2, 4, "end"),            # the key names: mov ecx,[eax+360h]
    (0x207D87, bytes.fromhex("83fa48"), 2, 1, "count"),                # get_binded_action: cmp edx,48h
    (0x207E8E, bytes.fromhex("c744240c0c000000"), 4, 4, "passes"),     # bind_key: mov dword [esp+0Ch],0Ch
)


def item_hotkeys_binder_writes():
    """[(site, its bytes, the new bytes)] of the binder's readers."""
    n = ITEM_HOTKEYS_BINDINGS
    assert n % 6 == 0 and n < 0x80
    values = {"object": 12 * n + 4, "bytes": 12 * n, "end": 12 * n, "count": n, "passes": n // 6}
    return [(va, old, old[:at] + values[what].to_bytes(size, "little") + old[at + size:])
            for va, old, at, size, what in ITEM_HOTKEYS_BINDER]


# The screenshot keys (patch 152, README "Two keys save a screenshot"; the
# rules: ../docs/notes/screenshots.md): the safe Rust module screenshot.rs
# and its named sites in screenshot.toml. Its two keys are the action
# table's entries of 1Ah and 1Bh, the game's `torch` and `night_vision`
# (kinds 5, no default key; nothing in the game reads either: the game
# world's switch is 11h..19h, the player's input table 0xA746E0 has neither),
# named `screenshot` and `screenshot_no_ui` with the default keys F11 and
# F12. F11 was patch 62's: its action, the entry of 19h, is named
# `hide_interface` with the default key F9. The new name is what moves that
# key for every player: a saved user.cfg's `bind toggle_replay_ui kF11` names
# no action now, so bind_key (0x207DC0) binds nothing and the three defaults
# stand; with the old name it would take F11 back from `screenshot` (a key
# has one action of a kind). The three rows are in the moved action table
# (patch 149's `actions`, item_hotkeys_026g.asm), their names hide_ui_026g.asm's.


HIDE_UI_BACKS = (0x25CEDB, 0x25CF0D, 0x26CCAE, 0x26CDD2)
# the replay's toggle, the key not taken; the lobby's key taken, and the key to the movie

# Voice chat (patch 66, README; client_patch.md section 3.71; the rules:
# ../docs/notes/voice-chat.md): the safe Rust module voice.rs and its named
# sites in voice.toml, in the shared patches blocks (ARENA below), with
# skhid_voice.dll beside the exe (srp-026g/client-voice). Two push-to-talk
# keys (the owner, 2026-11-16: "two voice buttons one for 10m one for
# radio"), and a third (2026-12-07: "let's add all radio voice button"):
# ptt_all, a row of the moved action table (5Bh, kind 8, default I), the radio
# to all, both teams. The radio's is the game's own ptt (47h, kind 8: only the chat
# handler and this patch ask kind 8, default P). The 10 m voice's is the
# action table's entry 0xA74E10, serialize_player_state (37h, kinds 5, kO; a
# debug action whose console command does not exist), which becomes
# ptt_nearby, kind 8, its default key O kept (in a match only that debug
# action had it; the lobby's `options`, kind 2, has it too, as C is both
# crouch_toggle's and the lobby's `character`'s). It has a Controls row
# (CONTROLS_ADDED), beside the radio's push-to-talk. Its row is in the moved action table
# (patch 149's `actions`, item_hotkeys_026g.asm). The game's row
# {name, id, kinds, toggle, default key} of 37h, no longer read:
VOICE_ACTION = 0xA74E10
VOICE_ACTION_OLD = struct.pack("<5I", 0x9FDDF8, 0x37, 5, 0, 0x9FDDF4)


# The kill feed's wall, ricochet and pain icons (patch 67, README; client_patch.md
# section 3.55; the rules: ../docs/notes/kill-feed-icons.md):
# kill_feed_026g.asm in the arena's block kill_feed.code (ARENA below), two
# entries called in place of the site's instructions (INLINE), and one load
# widened:
# - generate_killed_event 0x2DA170, `mov [eax+4],bl / mov edx,[esi+120h]` at
#   0x2DA3D1 (eax = the event's node, esi = the victim, ebp = the bullet or
#   0): kill_feed_event writes the cause icon and the flags byte (+5), and
#   edx as the site did;
# - the hud's event handler 0x23B5F0, `movzx edx,byte [edi+4]` at 0x23B6F0
#   (the fifth argument of on_player_killed): the word, the flags its second
#   byte (KILL_FEED_ARGUMENT);
# - on_player_killed 0x237C70, `mov edx,[esp+30h] / mov ecx,[esp+2Ch]` at
#   0x23814F (after extra_icon): kill_feed_row sets penetration_icon,
#   ricochet_icon and pain_icon and does the two moves.
# No base relocation is under a site and no branch aims inside one.
KILL_FEED_HOOKS = (
    (0x2DA3D1, bytes.fromhex("885804" "8b9620010000"), "kill_feed_event", 0xE8),   # the event's cause icon
    (0x23814F, bytes.fromhex("8b542430" "8b4c242c"), "kill_feed_row", 0xE8),       # before mastery_icon
)
KILL_FEED_ARGUMENT = (0x23B6F0, bytes.fromhex("0fb65704"), bytes.fromhex("0fb75704"))

# The baked camouflage and decal textures kept, and baked or loaded once while
# asked for again (patch 70, README; client_patch.md section 3.57; the rules:
# ../docs/notes/baked-textures.md): the Rust patch bake_cache (its lohooks
# rust/patches/src/bake_cache.toml, sites_026g.tsv bake.* and crc32.step:
# game::game before its delete 0x1E944E, check_loaded's CRC compare
# 0x131C90, translate_query before its look-up 0x12D4C5, the textures made
# 0x12F194 and 0x12DDB9, finish_query 0xF0D00, remove_unwanted_files 0x131F90,
# the CRC-32 step 0x42050), and
# game::exit's delete (0x1EC832) nops (BAKE_CACHE_KEEP).
BAKE_CACHE_KEEP = (0x1EC832, bytes.fromhex("e869c5ffff"), bytes.fromhex("0f1f440000"))   # game::exit's delete

# The lobby's sharing (patch 150, README; client_patch.md "The game shares in
# the lobby"): the game's own enable_torrent_seeding (0xA712B6, a cc_bool of
# user.cfg, read by game::switch_to_lobby 0x1ED206, switch_to_login 0x1ED296
# and its callback 0x1EE59B) is "Allow torrent": off until the player turns it
# on (the launcher's box writes its line). Its initial value, the byte in
# .data, 1 in the original, is 0: a user.cfg without the line leaves it off.
# The Rust patch lobby_seeding (sites_026g.tsv seeding.*) names the pipe and
# starts the updater. The sharing goes on in a match (the owner, 2026-11-18):
# game::switch_to_game_world's jz over its "in a match" byte
# (torrent_client+1Ch := 1, 0x1ED193) and its stop_seeding (0x1ED1A5), taken
# only by a replay, is a jmp (MATCH_SEEDING_KEEP).
LOBBY_SEEDING_DEFAULT = (0xA712B6, b"\x01", b"\x00")
MATCH_SEEDING_KEEP = (0x1ED184, bytes.fromhex("7424"), bytes.fromhex("eb24"))

# The grass sort's one order of distance (patch 146, README; client_patch.md
# "The grass sort's distance"). grass_world::process_culling (0x160470) sorts
# the visible patches (std::sort 0x1610B0) by patch+50h, then by the squared
# distance of patch+4084h to the camera. The out-of-line comparator 0x1603B0
# (median of three, and __linear_insert's test against the first element at
# 0x161E66) summed its left side dz2 + dx2 + dy2; every inlined copy, and its
# own right side, sum dz2 + dy2 + dx2. One ulp apart, the test said "not below
# the first" while the unguarded walk (0x162060) found it below and read the
# word before the array: a null patch, read of 0x50 at 0x162085 (rev58, a
# match's first seconds). Swapping the two adds makes every copy one function
# of the patch. No relocation is under the site; 0x1603B0 has no other caller.
GRASS_SORT_ORDER = (0x160430, bytes.fromhex("f30f58f2" "f30f58f0"), bytes.fromhex("f30f58f0" "f30f58f2"))

# The linear depth target in 32 bits (patch 343, README "The view depth in 32
# bits"; renderer-026g.md 1.1). create_targets (0x162DA0) makes
# $user$position (target 9), the view depth every stage after the G-buffer
# rebuilds its points from, as R16_FLOAT: steps of 2 to 8 mm at 2 to 16 m.
# The ambient occlusion (patch 240's contact program) takes its normal and its
# angles from neighbouring texels of it, and on a wall seen at a slant those
# steps became occlusion in bands along the lines of equal depth, which cross
# the wall as the camera turns. new_rt's format for it (the push at 0x163561)
# is R32_FLOAT (DXGI 41), and bytes_per_pixel's table (0x162910, the size the
# context counts) gives 41 four bytes as it does every other 32-bit format
# (its 5 jumped through the table's missing sixth entry: nothing made a
# format-41 target before). No relocation is under either site.
POSITION_PRECISION = (
    (0x163561, bytes.fromhex("6a36"), bytes.fromhex("6a29")),
    (0x162952 + 41, b"\x05", b"\x02"),
)

# The lamps' shadow maps in 32 bits (patch 495, README; renderer-026g.md 4.3). They were R16_TYPELESS
# (DXGI 53), a D16 depth: under a lamp's projection (near = range / 1000 for a spot) its step is 4.5 cm
# at 5.5 m. R32_TYPELESS (39) is drawn as D32_FLOAT and read as R32_FLOAT by the engine's own view
# tables (0x3D257C, 0x3D0D38). The five shared maps (stage_lights' constructor), a static_shadows
# lamp's kept ones where they are first made (0x1C97D0) and where their size changed (0x1C9A40), each
# with its second try; render_target's constructor lets 39 through as a depth format in place of
# 55 (D16_UNORM), which nothing asks for; bytes_per_pixel's table gives 39 four bytes. The render
# targets' pool, which these ask first (resource_pools::allocate_rt_pool 0x11AAE0), holds them in the
# same format: its rows of 200 maps of 256 (128 with 1 GB of video memory or less) and of one each of
# 1024, 512, 256, 128 and 64 have no other user. Its first row of one 256 (0x11AB7D, the decals'
# occlusion bake 0x1307E2) and the sun's cascades' rows stay 53. No relocation is under the sites.
LAMP_SHADOW_DEPTH = tuple((va, bytes.fromhex("6a35"), bytes.fromhex("6a27")) for va in (
    0x18EF86, 0x18EFD3, 0x18F026, 0x18F073, 0x18F0BB, 0x1C98D4, 0x1C999B, 0x1C9AF6, 0x1C9B49)) + (
    (0x3D1F48, bytes.fromhex("83ff37"), bytes.fromhex("83ff27")),
    (0x162952 + 39, b"\x05", b"\x02"),
) + tuple((va, bytes.fromhex("c744241c35000000"), bytes.fromhex("c744241c27000000")) for va in (
    0x11ABCF, 0x11ABFE, 0x11AC2D, 0x11AC5C, 0x11AC8B, 0x11ACBA))

# Hardware sRGB albedo (patch 427). RT 13 is R8G8B8A8_TYPELESS (27) with two
# views, made with its texture by srgb_albedo_026g.asm: sRGB for the draws
# that replace its texels, and for its readers; UNORM for the draws that
# blend into them. In the format table a typeless texel is four bytes, as for
# patch 343. No present-colour operations may touch these views. RT 32,
# cleared by ambient lighting and free after that stage, is full-size
# RGBA8_UNORM. The two absolute name operands keep their existing
# relocations. Patch 350 chooses the matching paths in Rust.
SRGB_ALBEDO = (
    (0x1632EB, bytes.fromhex("6a1c"), bytes.fromhex("6a1b")),
    (0x162952 + 27, bytes([5]), bytes([2])),
    # Geometry draws bind albedo then normal. WineD3D's OpenGL backend
    # enables sRGB writes according to the first RTV.
    (0x177C45, bytes.fromhex("8b55f48b4df0"), bytes.fromhex("8b4df48b55f0")),
    # The materials with draw_to_gbuffer blend into the stored texels:
    # render_forward_models takes the target's view at +10h, not +14h.
    (0x1771CF, bytes.fromhex("8b5114"), bytes.fromhex("8b5110")),
    # So do the deferred decals, in the game's own order of targets.
    # set_render_targets (0x11B650) reads nothing of a target but its view
    # at +14h: the albedo's address less 4 gives it the one at +10h.
    # push ecx / mov ecx,[eax] / xor edi,edi / lea edx,[ebx-4] / nop
    (0x178B2B, bytes.fromhex("8b00" "51" "33ff" "8bd3" "8bc8"),
     bytes.fromhex("51" "8b08" "33ff" "8d53fc" "90")),
    # TAA's copy destination, the last pass's target and its copy source.
    *((va, bytes.fromhex("b90d000000"), bytes.fromhex("b920000000"))
      for va in (0x1B2E8D, 0x1B3476, 0x1B3494)),
    # effect_channel_blur and effect_temporal_antialiasing read RT 32.
    *((va, struct.pack("<I", 0x9F1EC0), struct.pack("<I", 0x9F20E0))
      for va in (0x1D6936, 0x1D6A09)),
)

# The hi-Z's depth with its nearest and its spread beside its farthest (patch 392,
# renderer-026g.md 5.7). hw_hiz_occlusion_manager's constructor (0x1D6AA0) makes its depth levels
# R16_FLOAT (DXGI 54): the work targets (0x1D6C3D), the mip chain (0x1D6D79), its staging copy
# (0x1D6DC4) and the chain's level targets (0x1D6E8D). R16G16B16A16_FLOAT (10) holds the farthest in
# x as before (what the post-process's t_hiz_depth reads) and the nearest and the spread in y and z
# (pack hiz-travel's programs); bytes_per_pixel's table (0x162952) gives 10 eight bytes. No
# relocation is under the pushes.
HIZ_DEPTH_RANGE = tuple((va, bytes.fromhex("6a36"), bytes.fromhex("6a0a"))
                        for va in (0x1D6C3D, 0x1D6D79, 0x1D6DC4, 0x1D6E8D))

# The glass layer (patch 447, docs/notes/glass-layer.md) runs the lighting stages a second time
# with the stencil 0 wherever there is no glass. The sun mask's cascade cuboids (effect_shadow_mask,
# compile 0x1D1B00) replaced the stencil with the cascade's number 1, 2, 4, 8 wherever a surface is
# in front of the cuboid's far faces, whatever the stencil held (func ALWAYS, 8): the whole view was
# marked again and the sun's shadow, the composition and the fog ran over all of it. With func LESS
# (2: the reference under the stencil) a cuboid marks only where something was drawn: geometry holds
# 81h or 82h, a mark of a farther cascade is a larger number (they are drawn last first), nothing is
# 0. The first run marks the pixels it always did.
SUN_MASK_DRAWN_ONLY = (0x1D1BE1, bytes.fromhex("b908000000"), bytes.fromhex("b902000000"))

# The scope lenses (forward group 1, forward_default_view_angle_dependent) after the water and the
# glass (patch 447). stage_forward::execute (0x1AB900) draws that group, the world's and the first
# person's, in the forward sky's stage (mode 1, slot 13); here in the opaque forward stage (mode 0,
# slot 15), before its own draws: a lens in front of a pane or of water is then drawn over it, and one
# behind a pane as under it. render_forward_models binds its own target and depth, and its return
# addresses, by which patch 386 knows its callers, stay.
LENSES_AFTER_WATER = (0x1ABB02, bytes.fromhex("7530"), bytes.fromhex("7430"))

# create_targets passes its HDR colour format to new_rt for target 18,
# $user$object_motion_vectors. R11G11B10_FLOAT loses negative velocities.
# Use the engine's signed RGBA16_FLOAT format (10) on both feature paths.
# push 10 / push 18 / pop edx / nop keeps the flags, the stack at the call
# and EBP (the HDR format for the other targets) intact.
SIGNED_OBJECT_MOTION = (0x163432, bytes.fromhex("55 ba12000000"), bytes.fromhex("6a0a 6a12 5a 90"))

# effect_temporal_antialiasing::compile sets the colour write mask. Patch 451
# draws its history, whose alpha holds how many frames it is of, and the
# picture, whose alpha is the frame's, with this effect.
TAA_HISTORY_RGBA = (0x1D6A71, bytes.fromhex("b007"), bytes.fromhex("b00f"))

# Streamed textures one mip ahead (patch 327, README "Streamed textures one mip
# ahead"; client_patch.md 3.141). The wanted mips of a streamed texture's
# instance (0x1C8640, from update_wanted_mips 0x1C22CC) are
# trunc(max(log2(s) - 1, 1) - quality offset), clamped to 5 and to the texture's
# own mips, s the size in texels its bound sphere estimates on the screen. Walking
# toward a surface, its next mip is asked for late and arrives frames later: in a
# 2 m/s walk on map 500, 2 to 10 % of the picture was blurrier than with every mip
# loaded, each part sharpening in one frame when its mip came. Without the
# `subss xmm1,xmm2` (the - 1) each instance asks for the mip one size up, so it is
# loaded before it is drawn; the two clamps stay. No relocation is under the site.
# The function's other caller, stage_view_mode::execute (0x1BBA38), is an editor
# view.
STREAMING_MIP_AHEAD = (0x1C8942, bytes.fromhex("f30f5cca"), bytes.fromhex("90909090"))

# Patch 499 keeps the lobby active while the match is built. A timed battery
# station's render_visual belongs to game.world even then. The three lists
# are attached_objects.collision_geometries, attached_objects.boxes and
# attached_c_objects.collision_geometries. Use the same scene on removal,
# including a match closed while loading (client_patch.md section 3.161).
# ECX is the game at each site. mov ecx,[ecx+539Ch] -> lea ecx,[ecx+18h]
# as in game::switch_to_game_world. Both keep the flags and take six bytes.
CHARGER_SCENES = tuple(
    (va, bytes.fromhex("8b899c530000"), bytes.fromhex("8d8918000000"))
    for va in (
        0x266BDB, 0x266CEB, 0x266E8B,  # on_match_ready, render_visual::insert
        0x2672FB, 0x26740B, 0x2675AB,  # on_match_finished, render_visual::remove
    )
)

# No Scaleform AMP server (patch 376, README "No Scaleform AMP server"). GFx's
# System::Init (0x5057F0) ends in a jump to AMP::Server::Init (0x542600), which
# makes the profiler's server (its "AMP" heap, a 0x270-byte object, vtable
# 0x8C05E0) and stores it in the singleton 0xAF3128. Nothing attaches to it, and
# flash_renderer::present (0x2AF0F0) steps it every frame on the render thread
# (AdvanceFrame 0x543A90: its lists of every movie rebuilt, a 12-byte handle
# allocated per movie). The jump goes to AmpServer::GetInstance (0x50E9C0)
# instead: with the singleton empty it makes the library's own null server (the
# static 0xAF312C, vtable 0x8BDD30, every slot a stub popping what the server's
# pops) and returns it from then on, made here before any other thread asks.
# The static's exit handler (0x86EF50) would set its vtable to the abstract
# base's (0x8BDC40, every slot _purecall) while the game closes; it returns at
# once, so the null server stays whole to the end, as the server did (nothing
# destroyed it). A relative jump and an opcode byte: no relocation under either.
AMP_SERVER_NOT_MADE = (
    (0x505802, bytes.fromhex("e9f9cd0300"), bytes.fromhex("e9b9910000")),
    (0x86EF50, b"\xc7", b"\xc3"),
)

# A maps_dict id over a byte (patch 154, README "Map ids over a byte";
# client_patch.md, the same). match_options::deserialize (0x1F0E70) stores the
# map as one byte at +577B4h (0x1F0EAD), and these six read it as one:
# initialize_match's game type 0x234CFD, query_players 0x27AFA7,
# process_static_match_info's log 0x27BC26 and its level loading 0x27BE8B,
# refresh_quest_ui_data 0x2A3603 and game_world_core's constructor 0x2D01F3
# (each `movzx r32, byte [r+577B4h]`; nothing else names the field but the
# store). Each reads the dword +577B8h instead (`mov r32, [r+577B8h]`, a nop
# after it: the same modrm, the same length), the game's "match maker id",
# logged only (0x27BB57) and written by nothing else, which map_id.rs fills at
# the options' read with the whole id. No relocation is under the sites.
MAP_ID_READERS = tuple(
    (va, bytes.fromhex("0fb6") + bytes([modrm]) + bytes.fromhex("b4770500"),
     bytes.fromhex("8b") + bytes([modrm]) + bytes.fromhex("b877050090"))
    for va, modrm in ((0x234CFD, 0xB8), (0x27AFA7, 0xBE), (0x27BC26, 0x8E),
                      (0x27BE8B, 0x96), (0x2A3603, 0xB8), (0x2D01F3, 0xB8)))

# An empty shot is not logged (patch 148, README; docs/notes/fire-queue-assert.md).
# weapon_core_fire_state_base::on_shot_event (0x30EBF0) fires nothing for a
# "shoot" mark that comes with the queue (+13Ch) spent; it asserts
# m_bullets_in_queue > 0 first (~25 ms of logging each). A semi-automatic fire
# state refilled by a quick second press restarts its clip at each input change,
# and the Colt Python's mark at frame 2 is then crossed again: 61 of them in
# 2.4 s in match 0x30ffba2c. The assert's own skip (taken when its counter
# 0xAE2DF4 runs out) jumps to the function's return 0x30ECB2: it is always
# taken. The shot, its queue, the animation and the sounds are the original's.
# No relocation is under the site.
EMPTY_SHOT_QUIET = (0x30EC1F, bytes.fromhex("0f848d000000"), bytes.fromhex("90e98d000000"))

# The controllers' sweep caches step to the next slot without a division (patch 409, README "The
# controllers' sweep caches without a division"). A character controller keeps nine caches of its
# sweeps (constructor 0x7B150, +210h to +26670h): rings of 257 slots, head +0, tail +4, the slots
# from +8, a key of floats and the sweep's result. Each find (0x85310 step down, 0x86E80 up,
# 0x87640 stand up, 0x87D50 and 0x88830 the jumps, 0x88F20 move and slide) runs STLport's find_if
# (0x854A0, 0x86FB0, 0x87770, 0x87DA0, 0x888F0, 0x88FF0) from the tail to the head and answers the
# first, oldest, slot whose key floats all compare equal (ucomiss). Every step to the next slot was
# (index + 1) % 257 by a div, and the next slot's address waited on it: a miss of a full ring was
# 256 divs in a row. Each step is now inc / cmp 101h / jne / xor, the same index for every index a
# ring holds (0..256: the constructor stores 0, insert and the clear 0x80420 only % 257 results);
# the div's other outputs (EAX, and ESI or ECX 101h) are overwritten before any read on every path.
# 0x88FF0's step from EDI (0x8924D) has no room for the branch: lea eax,[edi+1] / cmp eax,101h /
# sbb edx,edx / and edx,eax. The slots, the compares and their order are the original's, and so
# are the answer, the registers and the flags at find's return (check_sweep_cache_026g.py). No
# relocation is under the sites.
SWEEP_CACHE_DIV = bytes.fromhex("8d4201" "33d2" "be01010000" "f7f6")      # lea eax,[edx+1] / xor edx,edx / mov esi,101h / div esi
SWEEP_CACHE_DIV_ECX = bytes.fromhex("8d4201" "33d2" "b901010000" "f7f1")  # the same through ECX
SWEEP_CACHE_WRAP = bytes.fromhex("42" "81fa01010000" "7503" "33d2" "90")  # inc edx / cmp edx,101h / jne +3 / xor edx,edx / nop
SWEEP_CACHE_STEPS = tuple(
    (va, SWEEP_CACHE_DIV, SWEEP_CACHE_WRAP) for va in (
        0x85576, 0x855FB, 0x85680, 0x85701, 0x857F0, 0x85876,      # step down, find_if 0x854A0
        0x87077, 0x870ED, 0x87163, 0x871D5, 0x872B5, 0x8732C,      # up, 0x86FB0
        0x87819, 0x87871, 0x878C9, 0x8791D, 0x879D7, 0x87A30,      # stand up, 0x87770
        0x87E85, 0x87F19, 0x87FAD, 0x8803D, 0x8813B, 0x881D0,      # jump, 0x87DA0
        0x889A8, 0x88A0F, 0x88A76, 0x88AD9, 0x88BA6, 0x88C0E)      # vertical jump, 0x888F0
) + tuple((va, SWEEP_CACHE_DIV_ECX, SWEEP_CACHE_WRAP) for va in (0x890E4, 0x89187, 0x89226, 0x89369, 0x8940D)) + (
    (0x8924D, bytes.fromhex("33d2" "8d4701" "b901010000" "f7f1"),      # move and slide, 0x88FF0
     bytes.fromhex("8d4701" "3d01010000" "1bd2" "23d0")),
)

# A world's load without the items dictionary (patch 372, README "A world's load without the items
# dictionary"; client_patch.md 3.146). player_profile::deserialize_dynamic (0x2F7D40: every player of
# every world load) looked each item of the profile up in the dictionary (item_by_id 0x1F0090, a binary
# search over entries of 928 bytes) for its is_stack (+22Ah), and both arms of that test read the same
# dword: the compare at 0x2F7D65 has no jump after it. The push, the dictionary's load, the call and the
# compare are jumped over (item_by_id pops its own argument); the loop reads the same dwords into the
# same items. For an id the dictionary lacks item_by_id returned null and that compare's read of 22Ah
# stopped the game; serialize_dynamic's same lookup (0x2F7CE0, its compare a live one) still stops it at
# the world's next save. The loop's one branch target is 0x2F7D57. No relocation is under the site.
PROFILE_DYNAMIC_LOOKUP = (0x2F7D5B, bytes.fromhex("50" "8b442418" "e82b83efff" "80b82a02000000"),
                          bytes.fromhex("eb0f") + b"\x90" * 15)

# The Graphics rows' choices (patch 344, README "Graphics rows: Lighting and Shaders"; docs/notes/graphics-options.md).
# Lighting offers Low, Medium, High: nothing tells r_lighting_quality 3 from 2 (its readers compare `>= 2`,
# options::use_ssr 0x3CD460; render_cc_u32::fill_macro 0x3CD320 gives 1, 2 and 3 the one permutation 3).
# Shaders (r_shading_quality) offers Low and High: its readers tell only 0 from the rest (the shader LOD at
# 0x158D2C and 0x177417, the G-buffer culls 0x17757A and 0x177ADE, the pre-rain pass 0x17CB1B, the macro)
# but for the sun-shadow caster cull, whose factor of the cascade's screen threshold was 0.85, 0.75 and 0.5
# for 1, 2 and 3 (0x175224..0x175245): 1 and 2 jump to 3's 0.5 too (SHADING_SHADOW_CULL; the patch 19 hooks
# around it, 0x175212 and 0x17528E, are untouched). The lists are built with fewer choices (the counts
# pushed at 0x262A79 and 0x262AB7, options_tab 0x262300); the Shaders list's second label is "High" (its
# table 0xA74354 is its own; the entry is an address in the image, as before, under its relocation).
# The presets (0xA702B8, 28h a row, copied to 0x1F1B188 at 0x1FFA1A) give each row a choice it shows:
# Lighting Ultra 3 -> 2; Shaders High 2 -> 1, Ultra 3 -> 1 (Minimum and Low 0, Medium 1, the default
# row, stay). A user.cfg's old value stays the command's (the same picture: as above); the list shows it as
# its last choice: options_item_int::initialize takes the command's value as the index no further than the
# item's last (patch 348's option_initialize, ANISOTROPY_HOOKS). No relocation is under a code site.
GRAPHICS_CHOICE_COUNTS = ((0x262A79, bytes.fromhex("6a04"), bytes.fromhex("6a03")),   # Lighting: 3 choices
                          (0x262AB7, bytes.fromhex("6a04"), bytes.fromhex("6a02")))   # Shaders: 2 choices
SHADING_SHADOW_CULL = ((0x175239, bytes.fromhex("741e"), bytes.fromhex("740a")),     # 1: je to 3's 0.5
                       (0x17523E, bytes.fromhex("740f"), bytes.fromhex("7405")))     # 2: the same
GRAPHICS_DATA = ((0xA74358, struct.pack("<I", 0xA06268), struct.pack("<I", 0xA06258)),  # Shaders' 2nd: st_options_high
                 (0xA70364, struct.pack("<I", 3), struct.pack("<I", 2)),     # Ultra preset: Lighting High
                 (0xA70340, struct.pack("<I", 2), struct.pack("<I", 1)),     # High preset: Shaders High
                 (0xA70368, struct.pack("<I", 3), struct.pack("<I", 1)))     # Ultra preset: Shaders High



def weapon_camo_va(late_join):
    """Where `.srpw` is: the page after the death camera's, `.srpc`'s first."""
    return death_camera_va(late_join) + DEATH_CAMERA_SIZE


# Every function a patch installs: what the game calls of ours, and the shape
# it must have (client_patch.md section 0.4; README "Call shapes"). A
# function the game calls must pop off the stack what the game's own function
# in its place pops (its `ret n`), or the caller's stack is off by the
# difference: Research's rule slot 16 (#297) popped 4 bytes where the game's
# rules pop 8, and the game died at the first sync. build() fails on a call,
# jump or pointer into our code, at any offset of any write, that is not
# declared here (audit_installs). selftest_026g.py (test_call_shapes) reads
# what ours pops from the built bytes and its model's from the original exe
# and fails on a mismatch for every SLOT, ENTRY, CALLEE and ABI site (and
# every CALLBACK and INSTALLED_VTABLES slot); INLINE and JUMP sites are
# declared but not checked by it (each patch's Unicorn check covers them).
# The kinds, by what the site was in the original:
#   SLOT    a pointer the game calls through (a vtable slot, a delegate), at
#           the site: the model is the function the original's pointer names;
#   ENTRY   a function's first bytes jump to ours, or its body is ours in
#           place: the model is that function;
#   CALLEE  `[push ...] call F` calls ours: the model is F, less the bytes of
#           the pushes the site no longer makes;
#   INLINE  a call of ours where the site was other instructions: ours does
#           them and returns with their stack effect (a plain `ret` when they
#           push nothing);
#   ABI     a call of ours that pops what `pops` says, for the reason `why`
#           (the site's instructions have an effect no model gives);
#   JUMP    a jump into ours from the middle of the game's code: every way
#           back must be at the stack depth the site's instructions leave.
# {site VA: (kind, what, pops, why)}; pops and why for ABI only.
SLOT, ENTRY, CALLEE, INLINE, ABI, JUMP = "slot", "entry", "callee", "inline", "abi", "jump"
INSTALLS = {
    # the Rattle, patch 59 (in `.srpx`)
    0x25E72C: (CALLEE, "the artefact cook's construct, type 8's `call 0x25FA10` (Rattle's constructor, stdcall "
                       "(memory, scene)): rattle_construct, the Rattle's vtable and numbers after it", None, None),
    0x2A6470: (ENTRY, "player_equipment_sound_effect::on_player_sound_event (thiscall, the event; `ret 4`): "
                      "rattle_steps, run with the player's steps' quiet pending", None, None),
    0x1F3BB6: (CALLEE, "player::on_landing's step `call 0x23FBE0` (cl, edx, xmm0, four stack arguments; `ret "
                       "10h`): rattle_landing, run with the steps' quiet pending", None, None),
    0x065874: (CALLEE, "0x657C0's `call 0x64F80` (new_point_sound_instance_proxy, `ret 10h`): rattle_point, the "
                       "new proxy marked with the pending quiet", None, None),
    0x297F79: (CALLEE, "play_sound_callback's `call 0x65670` (emit_point_sound, `ret 8`): rattle_shot, a fire "
                       "state's proxy marked with its user's shot quiet", None, None),
    0x065803: (CALLEE, "0x657C0's `call 0x65100` (new_hud_sound_instance_proxy, eax the scene, `ret 10h`): "
                       "rattle_hud, the new hud proxy marked with the pending quiet", None, None),
    0x297F5E: (CALLEE, "play_sound_callback's `call 0x65100` (the user in first person, `ret 10h`): "
                       "rattle_shot_hud, a fire state's hud proxy marked with its user's shot quiet", None, None),
    0x05CA37: (JUMP, "calculate_hdr_audio_frame's `movss [esi+4Ch],xmm0` (a propagator's amplitude, sound "
                     "thread): rattle_amplitude, x the proxy's gain", None, None),
    0x05C8BA: (JUMP, "calculate_hdr_audio_frame's `movss [esi+40h],xmm0` (its HDR loudness): rattle_loudness, + "
                     "20 log10(gain)", None, None),
    0x23B207: (CALLEE, "update_ui's update_player_icons, then the units' markers: icons", None, None),
    # the weapon kit, patch 68 (the Rust patch weapon_kit's one code hook)
    0x2F1771: (JUMP, "item_config_cook::translate_query 0x2F1750, its `call 0x2F2060` (esi the query's holder, edi "
                     "ebp+38h): weapon_kit_query_room, which calls it, takes the kit's room below the frame and "
                     "goes on at 0x2F1776 (the lohook weapon_kit.query_records)", None, None),
    # patch 96 (the Rust patch sound_voices' three code hooks, sound_voices_026g.asm)
    0x5E5E7: (JUMP, "voice_factory::new_voice 0x5E5C0 before its walk: sound_voices_pick, one pass, 0x5E605 with "
                    "the free voice or its own `ret 8` with 0", None, None),
    0x631D9: (JUMP, "sound_voice's constructor 0x63140 after new_voice: sound_voices_picked stores the source "
                    "voice (+14h), back at 0x631DF, or with 0 pops edi and goes to the epilogue 0x631EF", None, None),
    0x59F8E: (JUMP, "create_sound_voice 0x59E70 after the constructor: sound_voices_built frees a voice with no "
                    "source and returns 0 by 0x59F9A, else replays push edi / add esi,2B0h and goes on at 0x59F95",
              None, None),
    # patch 134 (the Rust patch constant_upload's four code hooks, constant_upload_026g.asm)
    0x11B5A0: (ENTRY, "shader_constant_buffer::set_memory: constant_upload_set_memory, the whole function "
                      "(ret 4)", None, None),
    0x3DDFA1: (JUMP, "shader_constant_buffer's constructor before malloc_impl: constant_upload_alloc asks "
                     "2 x size + 16, back at the call 0x3DDFA7", None, None),
    0x3DDFAC: (JUMP, "the constructor before memset: constant_upload_zero zeros the whole block, back at "
                     "0x3DDFB2", None, None),
    0x3DDFD0: (ENTRY, "shader_constant_buffer::update: constant_upload_update, its `ret` when nothing is to "
                      "upload, else the original's body at 0x3DDFDD", None, None),
    # patch 237 (the Rust patch matrix_setup's two code hooks, matrix_setup_026g.asm)
    0x58B70: (ENTRY, "transpose(float4x4 const&): matrix_setup_transpose, the whole function (ret)", None, None),
    0x149D10: (ENTRY, "renderer_context::set_w: matrix_setup_set_w, the matrices, then the original's constant "
                      "sets and epilogue at 0x149E08 (ret 4)", None, None),
    # patch 254 (the Rust patch tank_place's code hook, tank_place_026g.asm)
    0x2FE82E: (JUMP, "quick_slot_to_inventory_slot never counts the back slot: the worn oxygen tank has no quick key", None, None),
    0x23B7B3: (JUMP, "update_local_player_state after its quick cells: tank_cell_pass draws the worn tank's hud cell 6 "
                     "through the loop's body (0x23B7A0) or clears it, replays mov cl,[esi+2DEh], back at 0x23B7B9",
               None, None),
    0x23A200: (JUMP, "update_quick_slot's entry: tank_cell_slot sends cell 6 to its copy with its own cache, the "
                     "others back at 0x23A206", None, None),
    0x23B5CC: (JUMP, "clear_player after clearing cells 0..5: tank_cell_reset clears cell 6 and its cache, back at "
                     "0x23B5D6", None, None),
    0x234AB2: (JUMP, "initialize_match at the cells' caches' memset: tank_cell_match forgets cell 6's, back at "
                     "0x234ABA", None, None),
    # patch 256 (the Rust patch quick_keys's code hook, quick_keys_026g.asm)
    0x23B79B: (JUMP, "update_local_player_state's test of the walk's end: quick_keys_walk_end goes on to the "
                     "cell hook at 0x23B7A0, which decides the loop's end", None, None),
    # the snapshot upload (every full build) and the default server's stub
    0x27AEA1: (JUMP, "on_match_ready: the snapshot upload (the late join's ready_hook first)", None, None),
    0x27A505: (JUMP, "the 0xF6 case: the snapshot upload", None, None),
    0x1EB25B: (JUMP, "the missing server's fatal: the default server's stub", None, None),
    # the late join (patch 11 and those it grew)
    0x2CBF9B: (CALLEE, "a player's animations: register_animations", None, None),
    0x2D3880: (CALLEE, "a slot's ids: bind_slot", None, None),
    0x2D3906: (JUMP, "twenty histories: history_capacity", None, None),
    0x27A23D: (JUMP, "0xD8's capability byte: connect_capability", None, None),
    0x27A378: (JUMP, "the 0xE4 case: prepare_hook", None, None),
    0x1F2013: (CALLEE, "the player's destructor: player_destroyed_hook", None, None),
    0x27B517: (JUMP, "on_match_disconnected: disconnect_hook", None, None),
    0x219E60: (ENTRY, "network_client's destructor: client_destroyed_hook", None, None),
    0x23572B: (JUMP, "the hud's lists made again: lists_hook", None, None),
    0x39E52: (JUMP, "a box that is no box: box_hook", None, None),
    0x316EA0: (INLINE, "a spawn's weapons' random state: weapon_random_hook", None, None),
    0x316E57: (INLINE, "a spawn's weapons' kept state: kit_state_hook", None, None),
    0x2D1050: (CALLEE, "a first world's inputs: first_load_input", None, None),
    0x2D1055: (CALLEE, "a first world's kit choices: first_load_kit", None, None),
    0x242900: (ENTRY, "the camera's projection: fov_projection", None, None),
    0x16F2A4: (INLINE, "select_lod's x0.5: fov_lod_scale", None, None),
    0x1590AF: (INLINE, "the screen factor's x100: fov_screen_scale", None, None),
    0x23537A: (ABI, "the scoreboard's row: tab_row", 0,
               "the site's `push eax / push ebx / push eax / call edx` is SetElement(data, place, row), thiscall, "
               "`ret 0Ch`: no stack effect, as tab_row's PushBack (vtable+3Ch) or SetElement"),
    0x23B421: (INLINE, "the scoreboard's refresh: tab_shown", None, None),
    # patch 26, 25, 31, 34, 32, 46 (patch 23 is the Rust use_scan, a lohook)
    0x1EE3A3: (JUMP, "the replay's seek: seek_clear", None, None),
    0x380889: (INLINE, "the version field's last writes: stale_dll", None, None),
    0x316820: (ENTRY, "the respawn rule's tick: kit_change", None, None),
    0x26794D: (CALLEE, "the view of a kit change: kit_view", None, None),
    0x23B7DA: (JUMP, "the local player alive: ui_alive", None, None),
    0x23B7FC: (INLINE, "the hud's update: ui_start", None, None),
    0x25D0E0: (ENTRY, "the game world's on_mouse_move: death_look, then warmup_look", None, None),
    0x24225E: (INLINE, "the warmup mode's pitch: warmup_limits", None, None),
    0x25CF60: (ENTRY, "the game world's on_mouse_key_action: warmup_keys", None, None),
    0x1F364B: (CALLEE, "update_camera's view update: death_view", None, None),
    0x242196: (CALLEE, "the input builder's last action call: suicide_key (Rust `call` hook)", None, None),
    0x265E73: (CALLEE, "start_item_upgrade's camera: the stash's start, then start_cam", None, None),
    0x265F44: (CALLEE, "exit_item_upgrade's camera: the stash's exit, then exit_cam", None, None),
    0x284B10: (ENTRY, "setup_profile: the stash's setup, then setup_hook", None, None),
    0x284081: (INLINE, "the lobby camera's wheel least: min_step", None, None),
    0x28428C: (INLINE, "the lobby camera's step least: min_step", None, None),
    0x284316: (INLINE, "the lobby camera's last clamp: min_final", None, None),
    0x284A33: (INLINE, "the lobby character's decal pose: player_mode", None, None),
    # patch 27/49, 28, 29, 30, 33
    0xE7E3E: (CALLEE, "query_db's query_mount_archive: mount_all", None, None),
    0x147E0: (ENTRY, "on_mounted_resources: on_mounted", None, None),
    0x1D90DC: (JUMP, "the forward compile's switch: use_uv_scrolling", None, None),
    0x1D94CB: (JUMP, "the forward compile's constants: uv_scrolling_parameters", None, None),
    0x14990F: (JUMP, "renderer_context: scene_slomo", None, None),
    0x28CDB6: (JUMP, "video_tutorial_link_clicked: replay_link", None, None),
    0x29AAD5: (CALLEE, "the upgrade window's drop: drop_upgrade", None, None),
    0x275756: (JUMP, "`83 46 02`: detach_answer", None, None),
    0x275589: (CALLEE, "`83 46 01`'s detach: detach_first", None, None),
    0x27534D: (CALLEE, "process_detach_upgrade's find_if: find_host", None, None),
    READ_ORDER_VA: (ENTRY, "hdd_manager_sorting_predicate, in place: read_order", None, None),
    # patch 38, 44, 45, 47, 48
    0x2D8A0F: (JUMP, "the spot's owner: spot", None, None),
    0x24B0D2: (INLINE, "the weapon's model ready: weapon_ready", None, None),
    0x284020: (INLINE, "the lobby camera's tick: tick", None, None),
    0x247576: (INLINE, "mt_draw's culled player: cull", None, None),
    0x24778F: (INLINE, "mt_draw's held item's transform: matrix", None, None),
    0x283D81: (INLINE, "the lobby camera's drag buttons: left", None, None),
    0x284309: (CALLEE, "the lobby camera's collision ray: ray", None, None),
    0x265999: (CALLEE, "the decal preview's pick: pick", None, None),
    0x2659B2: (CALLEE, "the decal preview's matrix: decode", None, None),
    0x2641A0: (ENTRY, "the decal editor's bake: bake", None, None),
    0x263938: (CALLEE, "the decal editor's start query: start", None, None),
    0x265C20: (ENTRY, "the lobby character's mouse keys: click", None, None),
    0x264F4D: (CALLEE, "the decal editor's host config callback, its textures' query: textures", None, None),
    0x29A9B2: (INLINE, "relocate_upgrade_item: relocate", None, None),
    0x29AACF: (INLINE, "drop_upgrade_item: drop", None, None),
    0x270313: (CALLEE, "the 0x87 reader's last call: account", None, None),
    0x284B89: (INLINE, "setup_profile past its early return: again", None, None),
    0x284F7F: (INLINE, "on_player_ready: made", None, None),
    0x284B7C: (INLINE, "setup_profile's early return: early", None, None),
    # the replay viewer (patch revision 11): a vtable slot, and the sound queue's cave
    REPLAY_REATTACH_SLOT[0]: (SLOT, "replay_network_client's \"is this place mine\" (vtable 0x9FF344 +54h): "
                              "the thunk to is_player_current", None, None),
    SOUND_QUEUE_HOOK_VA: (JUMP, "a weapon's delayed sound: the full queue's cave", None, None),
    # Research, patch 53 (in `.srpx`)
    0x1E9B4C: (INLINE, "the game's constructor, `mov eax,ebx / call 0x1EC170`: register (it does both, the call "
                       "as a tail jump with the return address moved past the nops)", None, None),
    0x23B3DE: (INLINE, "update_ui after the teams' points: hud", None, None),
    0x23B351: (JUMP, "update_ui's first message by mode: welcome", None, None),
    # the artefacts, patch 54 (in `.srpx`)
    0x33AE13: (JUMP, "Spring's loader 0x33ACF0, `mov dword [esi+48h],13h` (esi = the config, ebx = `data`): "
                     "loader", None, None),
    0x311BC0: (ENTRY, "add_active_modifiers, the link of Spring's active nodes (eax = the Spring): link_active, "
                      "then the function", None, None),
    0x311DA0: (ENTRY, "remove_active_modifiers, their unlink (stdcall, the Spring): unlink_active, then the "
                      "function", None, None),
    0x311AD0: (ENTRY, "add_passive_modifiers, the link of Spring's passive nodes (eax = the Spring): "
                      "link_passive (Spring II's reload node), then the function", None, None),
    0x311D10: (ENTRY, "remove_passive_modifiers, their unlink (stdcall, the Spring): unlink_passive, then the "
                      "function", None, None),
    0x3122AA: (JUMP, "Lifebone's enable_active after its remove_affects, `mov ecx,[edi+250h]`: "
                     "lifebone_active", None, None),
    0x313300: (ENTRY, "artefact_base::action (thiscall: pressed, time; inventory::action's vtable +2Ch call): "
                      "fire_kind, a key-up back in the function", None, None),
    0x2DBD89: (JUMP, "the player's stagger 0x2DBCD0, `movss xmm2,[esi+31Ch]` after the hits' sum: stagger",
               None, None),
    0x25F9DD: (JUMP, "Onyx's client update 0x25F640 (ebx = the Onyx +F20h, esi the game), `mov ecx,[ebx-0C30h] / "
                     "push 0BB8h` before set_parameterized_message: onyx_popup, back at 0x25F9E8 with the hint in "
                     "ecx and the time pushed, or at 0x25F9F8 (not shown)", None, None),
    0x312C03: (JUMP, "Onyx's hit callback 0x312BF0 (thiscall: the hit, &damage, &armour piercing; `ret 0Ch`), "
                     "`cmp dword [ecx+280h],3` after its hit type test: onyx_hit, back at 0x312C0A with the "
                     "flags of that test, or `ret 0Ch`", None, None),
    # the kit keys and the match chat option, patch 58 (in `.srpx`)
    0x25CD41: (JUMP, "the game world's on_keyboard_action 0x25CD00, `cmp dword [ebp+10h],1 / jnz near 0x25CF0D` "
                     "(edi = its input handler): keyboard", None, None),
    0x1F6845: (CALLEE, "the game world's constructor's call of the hud's (eax the game world, the hud): hud, "
                       "which calls it and registers the chat option's variable", None, None),
    0x26B916: (CALLEE, "process_incoming_text_message's add_message (stdcall: the handler, the channel, the "
                       "body, the name, the tag): chat, which drops the line or jumps to it", None, None),
    MATCH_KEYS_POLL_SLOT[0]: (SLOT, "the game world's input handler's slot +14h (vtable 0x9FC588; thiscall, the "
                                    "input world; the input world's tick calls it after the poll): poll", None, None),
    # the key that hides the interface, patch 62 (in `.srpx`)
    0x25CED1: (JUMP, "the game world's on_keyboard_action 0x25CD00, its case of action 19h (toggle_replay_ui), "
                     "`mov esi,[esp+10h] / cmp dword [esi+18h],0 / jz 0x25CF0D`: match, back at 0x25CEDB (the "
                     "replay's controls, esi the handler) or 0x25CF0D", None, None),
    0x234AE8: (CALLEE, "initialize_match's Invoke of root.reset (thiscall: the hud movie, the name, the result, "
                       "the arguments, the count; `ret 10h`): reset, which invokes it and shows the hud and the "
                       "icons", None, None),
    0x26CCD2: (CALLEE, "lobby_menu::on_keyboard_action's get_binded_action (eax the binder, edi 2, esi the key, "
                       "the toggle's place pushed; `ret 4`): lobby, which on toggle_replay_ui returns to 0x26CCAE "
                       "instead", None, None),
    # the kill feed's wall, ricochet and pain icons, patch 67 (in `.srpx`)
    0x2DA3D1: (INLINE, "generate_killed_event's `mov [eax+4],bl / mov edx,[esi+120h]` (eax the event, esi the "
                       "victim, ebp the bullet): event, which writes the cause icon, the flags and edx", None, None),
    0x23814F: (INLINE, "on_player_killed's `mov edx,[esp+30h] / mov ecx,[esp+2Ch]` before mastery_icon: row, "
                       "which sets penetration_icon, ricochet_icon and pain_icon and does the two moves", None, None),
}
# Original ambient/particle-light semantics for the five ported 0.21 day maps.
AMBIENT_021_HOOKS = (
    (0x290A3F, bytes.fromhex("8a836d010000"), "ambient_021_insert_hook", 0xE9),
    (0x14F305, bytes.fromhex("f30f104564"), "particle_021_intensity_hook", 0xE9),
)
INSTALLS[0x290A3F] = (JUMP, "0.21 day-map ambient intensity uses original multiplicative semantics; preserve machine and replay mov al,[ebx+16Dh]", None, None)
INSTALLS[0x14F305] = (JUMP, "load authored particle intensity; skip native x3 only in the actual render scene of a 0.21 day-map world", None, None)

# Explain weight in the lobby; presentation only, no simulation changes.
WEIGHT_UI_HOOKS = (
    (0x22110F, bytes.fromhex("8b8608010000"), "weight_ui_config", 0xE9),
    (0x2222EB, bytes.fromhex("e810f32e00"), "weight_ui_display", 0xE8),
)
INSTALLS[0x22110F] = (JUMP, "cache player stamina config for this lobby; preserve machine, replay mov eax,[esi+108h]", None, None)
INSTALLS[0x2222EB] = (CALLEE, "weight GFx Invoke: same current/capacity plus weight penalties and sprint state; ret 16", None, None)

# timing::initialize measures TSC MHz for its startup log against the performance counter.
STARTUP_CLOCK_HOOKS = (
    (0xE5828, bytes.fromhex("8b4808034c24188b400c1344241c"), "startup_clock_deadline", 0xE9),
)
INSTALLS[0xE5828] = (JUMP, "shorten the CPU MHz sampling interval; EAX:ECX is the QPC deadline, EDX:ESI the current TSC", None, None)

# Patch 371: bullet_physics_world::tick's loop over every pair of controllers skips a pair of one
# team, or over 2 m apart, before the original body builds its transforms (performance-026g.md).
OVERLAP_PAIRS_HOOKS = (
    (0x75744, bytes.fromhex("8b4df88b55cc"), "overlap_pairs_body", 0xE9),
)
INSTALLS[0x75744] = (JUMP, "the pair loop's body: a pair the original does nothing for goes to the loop's step "
                           "0x75854; any other replays mov ecx,[ebp-8] / mov edx,[ebp-34h] and returns to 0x7574A",
                     None, None)

# Bullet lifetime is bounded by the level, never by past transient bodies.
BULLET_BOUNDS_HOOKS = (
    (0x758E1, bytes.fromhex("f6450c0a0f844c010000"), "bullet_bounds_static", 0xE9),
)
INSTALLS[0x758E1] = (JUMP, "static level bounds after body insertion; transient bodies skip bounds growth, all bodies still update their AABB", None, None)

# The results screen of a game that has loaded no match: its NULL map name reads as "".
MATCH_STAT_MAP_HOOKS = (
    (0x29ABE1, bytes.fromhex("8b8e3c310000"), "match_stat_map", 0xE9),
)
INSTALLS[0x29ABE1] = (JUMP, "fill_match_statistic's map name (lobby_menu+313Ch, NULL until a match is loaded) as \"\"; "
                            "replay mov ecx,[esi+313Ch]", None, None)
# Patch 212 (README "Keys in texts"): expand_text (0x1FEF90) makes a text's
# {USE} the key bound to Use and any other {NAME} nothing. Its jne at
# 0x1FF037 (a name other than USE) becomes a jmp: every name goes to that
# path, 0x1FF0AB, where the Rust lohook `text_translator.expand_name`
# (key_prompts.rs) makes it the key bound to the action of that name, or
# st_srp_key_unbound. The stock USE path (0x1FF039..0x1FF0A9) is no longer
# run: its unbound {USE} translated NULL (0x1FF09D), which the build's
# EXPAND_TEXT_UNBOUND (0x1FF073) sent to the empty path before.
EXPAND_TEXT_NAMES = (0x1FF037, bytes.fromhex("7572"), bytes.fromhex("eb72"))   # jne 1FF0AB -> jmp 1FF0AB
# The battery's cook asks for its clips in room for 64 requests (patch 143,
# ../docs/notes/battery-hit.md "The cook's requests"). victory_item_core's
# cook (0x2FA050) gathers its resource requests in a buffer_vector on its
# stack with room for 20 (esp+8Ch..12Ch at 0x2FA05D, 0x2FA071; 8 bytes
# each): the user animations and the skeleton, then per states[] entry its
# 2 animations and 4 user animations. The stock config's three states fill
# it exactly; a fourth asserts "buffer overflow" (push_back 0x5FCB0, the
# break at 0x5FD0D) while the match loads. The frame grows by 200h and the
# buffer moves into that new top of it (esp+250h..450h after the three
# pushes): 64 requests, ten states. No instruction of the function reads
# its stack at or above the old frame's top (its highest local is +248h,
# its arguments go by ebp), and none of these holds an address.
BATTERY_COOK_REQUESTS = (
    (0x2FA056, bytes.fromhex("81ec44020000"), bytes.fromhex("81ec44040000")),      # sub esp,244h -> 444h
    (0x2FA05D, bytes.fromhex("8d84248c000000"), bytes.fromhex("8d842448020000")),  # the buffer's start: esp+8Ch -> 248h
    (0x2FA071, bytes.fromhex("8d942430010000"), bytes.fromhex("8d94244c040000")),  # its end of room: esp+130h -> 44Ch
)
# The game's sound follows the audio output device (patch 100, README;
# ../docs/notes/audio_device.md): audio_device_026g.c and
# audio_device_engine_026g.c in the arena's blocks audio_device.code and
# .state (ARENA below):
# - initialize_xaudio's two XAudio2Create calls (`call 0x5A640`, 0x59187 and
#   the retry without the debug flag 0x591C8; cdecl, the engine pointer
#   sound_world+0C0h and the flags): audio_device_create, which makes the
#   engine with it and gives the game our proxy of it (CALLEE);
# - sound_world::tick's process_orders (`push edi / call 0x59DD0`, 0x59AAC;
#   stdcall, the world): audio_device_orders, the sound thread's step (a
#   rebuild after a device event), then process_orders (CALLEE).
AUDIO_DEVICE_HOOKS = (
    (0x59187, bytes.fromhex("e8b4140000"), "audio_device_create", 0xE8),    # XAudio2Create
    (0x591C8, bytes.fromhex("e873140000"), "audio_device_create", 0xE8),    # its retry, flags 0
    (0x59AAC, bytes.fromhex("e81f030000"), "audio_device_orders", 0xE8),    # tick's process_orders
)
INSTALLS[0x59187] = (CALLEE, "initialize_xaudio's XAudio2Create 0x5A640 (cdecl: &sound_world+0C0h, the flags): "
                             "audio_device_create, which calls it and gives the game our proxy", None, None)
INSTALLS[0x591C8] = (CALLEE, "initialize_xaudio's XAudio2Create retry without the debug flag: audio_device_create",
                     None, None)
INSTALLS[0x59AAC] = (CALLEE, "sound_world::tick's process_orders 0x59DD0 (stdcall, the world; `ret 4`): "
                             "audio_device_orders, the device step, then the function", None, None)
# Patch 98 (client_patch.md section 3.66): game_state_history_item::construct
# (0x324510) ends `mov [esi+0C0BC8h],ebx` / `mov eax,esi` / `pop ebx` /
# `ret`; the hook takes the first (ESI the item, EBX 0) and gives the six
# world sections' buffers the global multithreaded allocator and a heap block
# of their inline capacity (world_sections_026g.asm), then goes on at 0x3246C6.
WORLD_SECTIONS_HOOKS = (
    (0x3246C0, bytes.fromhex("899ec80b0c00"), "world_sections_construct", 0xE9),
)
INSTALLS[0x3246C0] = (JUMP, "game_state_history_item::construct's last store: the six world sections' buffers "
                            "get the multithreaded allocator and a block each; back at 0x3246C6", None, None)

# Patch 136 (the Rust patch animation_math, client_patch.md section 3.80): the
# animation's sines, cosines and atan2 (calls of vostok::math's x87 functions
# whose results are stored as floats at once) and its knot search.
# Patch 299 (quaternion_angles' code hook, quaternion_angles_026g.asm): quaternion(float3 angles)'s
# six sines and cosines, patch 136's floats two angles at a time.
INSTALLS[0xED2E0] = (ENTRY, "quaternion::quaternion(float3 angles): quaternion_half_angles, the game's halves, "
                            "the six sines and cosines in one pass, the game's combination from 0xED364", None, None)
INSTALLS[0x742A5] = (CALLEE, "quaternion::quaternion(axis, angle)'s sin: animation_math (Rust `call` hook)", None, None)
INSTALLS[0x742B5] = (CALLEE, "quaternion::quaternion(axis, angle)'s cos: animation_math (Rust `call` hook)", None, None)
INSTALLS[0x743B2] = (CALLEE, "get_axis_and_angle's atan2: animation_math (Rust `call` hook)", None, None)
INSTALLS[0x298664] = (CALLEE, "correct_fingers' set_weapon_model 0x390620 (stdcall, the corrector, the instance, the "
                              "view; `ret 0Ch`) at a change of view: attachments (Rust `call` hook), the function, "
                              "then a grip's finger sets", None, None)
INSTALLS[0x32CB10] = (ENTRY, "bullet::compute_parabolic_position: packed XYZ, ret 8, or its stock vertical branch",
                      None, None)
INSTALLS[0x32C950] = (ENTRY, "bullet::compute_parabolic_velocity: packed XYZ, ret 8, or its stock vertical branch",
                      None, None)
INSTALLS[0x3B31A0] = (JUMP, "evaluate_frame: select interval zero for a two-knot channel, then its cubic at "
                            "0x3B31BE, otherwise the domain search at 0x3B31A6", None, None)
INSTALLS[0x3B3340] = (ENTRY, "time_channel::domain: animation_math_domain, the same search without a division "
                             "per step", None, None)

# Patch 360 (the Rust patch model_sort, README "renderer::sort_models in the same order"): the two calls of
# renderer::sort_models (stdcall, the list, the stage, the LOD flag; `ret 0Ch`)
INSTALLS[0x177B6F] = (CALLEE, "stage_gbuffer::execute's renderer::sort_models: model_sort (Rust `call` hook)", None, None)
INSTALLS[0x175503] = (CALLEE, "prepare_visibile_objects' renderer::sort_models: model_sort (Rust `call` hook)", None, None)

# Patch 296 (animation_layers_026g.asm and animation_tracks_026g.asm)
INSTALLS[0x3B3050] = (ENTRY, "time_channel::domains_count: size and prepare the same gaps four at a time", None, None)
INSTALLS[0x3B503A] = (JUMP, "cubic_spline_skeleton_animation: prepare a track using each channel's stored count, "
                           "then the next bone or event channels from 0x3B5075", None, None)
INSTALLS[0x3B23A0] = (ENTRY, "computed_local_bone_matrix: animation_layers_local_bone_matrix, each layer from the "
                             "animations that reach the bone, found once; the game's join from 0x3B2400", None, None)

# Patch 235 (the Rust patch box_transform's code hook, box_transform_026g.asm)
INSTALLS[0xF1FD0] = (ENTRY, "aabb::modify: box_transform_modify, the same floats without a branch per term",
                     None, None)
# Patch 405 (the Rust patch serialize_writers' code hooks, serialize_writers_026g.asm)
INSTALLS[0x1F48A0] = (ENTRY, "buffer_writer::w<unsigned int>: serialize_write_u32, the field appended without the "
                             "frame with the dump off and room in the buffer, else the stock function", None, None)
INSTALLS[0x804E0] = (ENTRY, "buffer_writer::w<float>: serialize_write_float, the field appended without the frame "
                            "with the dump off and room in the buffer, else the stock function", None, None)
INSTALLS[0x1F3DE0] = (ENTRY, "buffer_writer::w<unsigned char>: serialize_write_u8, the field appended without the "
                             "frame with the dump off and room in the buffer, else the stock function", None, None)
INSTALLS[0x80FA0] = (ENTRY, "buffer_writer::w<bool>: serialize_write_bool, the field appended without the frame "
                            "with the dump off and room in the buffer, else the stock function", None, None)
# Patch 415 (physics_holders_026g.asm)
INSTALLS[0x70B39] = (JUMP, "physics::loose_ptr_base requests three words for the holder, then allocates at 0x70B3E",
                     None, None)
INSTALLS[0x70B48] = (JUMP, "physics::loose_ptr_base stores the allocator in the holder before publishing at 0x70B4F",
                     None, None)
# Patch 358 (the Rust patch config_key_crc's code hooks, config_key_crc_026g.asm)
INSTALLS[0xF6B2B] = (JUMP, "binary_config_value::operator[]: the key's CRC seed 0xFFFFFFFF in EBX, then the "
                           "table's initializer at 0xF6B51", None, None)
INSTALLS[0xF6C20] = (JUMP, "binary_config_value::value_exists: the key's CRC seed 0xFFFFFFFF in EBX, then the "
                           "table's initializer at 0xF6C3D", None, None)
# Patch 298 (the Rust patch particle_bounds's code hook, particle_bounds_026g.asm)
INSTALLS[0x36015A] = (JUMP, "particle_emitter_instance::tick's box growth: particle_bounds, the same min and max in "
                            "SSE lanes, then the tick at 0x3606C5", None, None)
# Patch 406 (the Rust patch particle_actions's code hooks, particle_actions_026g.asm)
INSTALLS[0x35EEB6] = (JUMP, "particle_emitter_instance::tick's frame: room for two action batches", None, None)
INSTALLS[0x35F15B] = (JUMP, "particle_emitter_instance::tick before its particle loop: particle_actions_scan, "
                            "build both ordered batches, then the loop at 0x35F161", None, None)
INSTALLS[0x35F1BE] = (JUMP, "particle_emitter_instance::tick's first updates, position and rotation, "
                            "then the tick at 0x35F371", None, None)
INSTALLS[0x35FCC8] = (JUMP, "particle_emitter_instance::tick's previous render position, then 0x35FD87", None, None)
INSTALLS[0x35FED1] = (JUMP, "particle_emitter_instance::tick's current render position, then 0x35FF71", None, None)
INSTALLS[0x3606C5] = (JUMP, "particle_emitter_instance::tick's actions' second updates: particle_actions_ready, the "
                            "same updates in order, then the tick at 0x36070E", None, None)
# Patch 382 (the Rust patch vfs_path_crc's code hook, vfs_path_crc_026g.asm)
INSTALLS[0x41FB0] = (ENTRY, "fs_new::path_crc32: vfs_path_crc skips separators and hashes the other bytes in one pass",
                    None, None)
# Patch 410 (the Rust patch texture_apply's code hook, texture_apply_026g.asm)
INSTALLS[0x3D5C90] = (ENTRY, "textures_handler<1>::apply: texture_apply, the same views bound with one "
                             "PSSetShaderResources per run of slots, no memset", None, None)
# Patch 383 (ogg_page_crc's code hook, ogg_page_crc_026g.asm)
INSTALLS[0x3453F0] = (ENTRY, "ogg_page_checksum_set: eight bytes at a time, same page checksum", None, None)
# Patch 220 (the Rust patch frustum_test's code hook, frustum_test_026g.asm)
INSTALLS[0xF2BC0] = (ENTRY, "cuboid::test_inexact: frustum_test_inexact, four planes at a time, the same verdicts",
                     None, None)
# Patch 399 (the Rust patch render_repeats's code hooks, render_repeats_026g.asm)
INSTALLS[0x1753B6] = (CALLEE, "prepare_visibile_objects' remove_if of the surfaces the nearer cascade holds whole: "
                              "previous_cascade_remove_if, the predicate asked once a run of one model and "
                              "transform", None, None)
INSTALLS[0x1504FC] = (JUMP, "the frame's clear of the surfaces' in-frustum byte: scene_clear_static_in_frustum, a "
                            "static model's from its surface array, then the loop's step at 0x15053D", None, None)
# Patch 356 (the Rust patch static_mesh_uv's code hook, static_mesh_uv_026g.asm)
INSTALLS[0x16EC08] = (JUMP, "static_render_surface::load's XYZ/UV records: static_mesh_uv, two vertices at a time, "
                            "then the streaming factor at 0x16EC5F with the buffer in EAX", None, None)
# Patch 388, the shared Vorbis cursor before a sound buffer refill.
INSTALLS[0x660D8] = (JUMP, "ogg_utils::decompress: continue from a matching initialized cursor", None, None)
# Patch 226 (the Rust patch locator_names, client_patch.md section 3.118): the IK solver's locator names
INSTALLS[0x20B410] = (ENTRY, "fixed_string<32>::createf: locator_names_createf, \"%s\" and text without vsnprintf, "
                             "any other format the original's", None, None)
# Patch 408 (the Rust patch weapon_activate's code hooks, weapon_activate_026g.asm): a held weapon's activation
INSTALLS[0x392AE0] = (ENTRY, "hand_to_weapon_ik_solver::set_weapon_locators: weapon_activate_locators, one scan of "
                             "render_model's locators a hand, the same records; any other model the original's",
                      None, None)
INSTALLS[0x391E10] = (ENTRY, "the event channels' compact_callbacks: weapon_activate_compact, the same records from "
                             "one copy of the buffer; a cloned function or a cursor outside the buffer the original's",
                      None, None)
# Patch 387, the signed output loop in ov_read_filter.
INSTALLS[0x403BD2] = (JUMP, "ov_read_filter: pack signed 16-bit mono and stereo samples with SSE2", None, None)
# Compound ray traversal (patch 264). The expanded frame is restored by the game's EBP epilogue.
INSTALLS[0xA54A0] = (ENTRY, "btDbvt compound ray walk: reserve room for 128 pending node pointers", None, None)
INSTALLS[0xA55EE] = (JUMP, "compound ray: initialize the local pointer array, then stock root push", None, None)
INSTALLS[0xA5822] = (JUMP, "compound ray: release a replaced heap array after growth", None, None)
INSTALLS[0xA58D0] = (JUMP, "compound ray: release a heap array before the original epilogue", None, None)
INSTALLS[0xA58F0] = (ENTRY, "compound convex sweep: start with 64 pending nodes in the frame", None, None)
INSTALLS[0xA5A9A] = (JUMP, "compound convex sweep: release a replaced heap array after growth", None, None)
INSTALLS[0xA5AEA] = (JUMP, "compound convex sweep: release a final heap array", None, None)
INSTALLS[0x1FDF6] = (JUMP, "Scaleform command binding: retain the queued command before publication", None, None)
INSTALLS[0x51FE3B] = (JUMP, "MovieImpl::Advance: hold a drawing over its update", None, None)
INSTALLS[0x5126A8] = (JUMP, "MovieImpl::UpdateAllDrawingContexts: hold a drawing over its update", None, None)

# Stateless hi-Z stores in hiz_answers_026g.asm (patches 190, 213 and 431).
INSTALLS[0x1B7AB7] = (JUMP, "hi-Z: store the model answer, always visible in the foreground, then load the index", None, None)
INSTALLS[0x1B8043] = (JUMP, "hi-Z: store the ambient light as visible", None, None)
INSTALLS[0x1B81E3] = (JUMP, "hi-Z: store the environment probe as visible", None, None)
INSTALLS[0x1B8516] = (JUMP, "hi-Z: store the particle emitter as visible", None, None)

# Patch 436's test in kept_shadow_casters_026g.asm.
INSTALLS[0x190E6A] = (JUMP, "render_to_hw_shadowmap: a kept shadow face draws a caster the hi-Z answered occluded", None, None)

# Patch 385's pass test in first_person_emission_026g.asm.
INSTALLS[0x1AB685] = (JUMP, "render_opaque_models: a surface of the other pass to the next entry, every register "
                            "kept, else the span", None, None)
INSTALLS[0x1AB6C1] = (JUMP, "render_opaque_models: the emission test (cmp byte [esi],0 / je), with one-layer glass "
                      "drawn apart from the rest in a frame the resolve draws; every register kept", None, None)

# Patch 262 expands the triangle mesh node's two quantized bounds.
INSTALLS[0xC3510] = (JUMP, "btQuantizedBvh::walkStacklessQuantizedTreeAgainstRay: expand the accepted node with SSE2, "
                            "then the stock slab test at 0xC3676", None, None)
# Patch 401 (the Rust patch capsule_support's code hook, capsule_support_026g.asm)
INSTALLS[0x8D9BB] = (JUMP, "btConvexShape::localGetSupportVertexWithoutMarginNonVirtual's capsule: the radius by a "
                           "table, the unit direction in SSE, then the two ends at 0x8DAC1; a NaN, infinite or "
                           "tiny direction goes to the branch at 0x8D9C3", None, None)
# Patch 225 (the Rust patch dbvt_ray, client_patch.md section 3.117): the broadphase's ray walk
INSTALLS[0xB5CA0] = (ENTRY, "btDbvt::rayTestInternal: dbvt_ray_test_internal, the same walk with its stack on the "
                            "stack", None, None)
# Patch 403 (the Rust patch sweep_toi's code hook, sweep_toi_026g.asm)
INSTALLS[0xB876D] = (CALLEE, "btTriangleConvexcastCallback::processTriangle's calcTimeOfImpact: sweep_toi, the same "
                             "time of impact without the rotation math when all four bases are the identity's", None,
                     None)
# Patch 326 (the Rust patch shadow_caster_find's code hook, shadow_caster_kept_026g.asm)
INSTALLS[0x17556B] = (CALLEE, "prepare_visibile_objects' push_back of a caster into the cascade's list: "
                              "shadow_caster_kept_push, the caster's kept byte, then push_back itself", None, None)

# Distance detail: native bounded integer command owns Apply/Cancel/save.
# Maximum also selects LOD0. Of textures it touches only the requests of records that are not
# streamed (no mip cut for them); streaming itself stays on in the game (client_patch.md,
# "Textures in Maximum").
DETAIL_HOOKS = (
    (0x3CF3D5, bytes.fromhex("b94b000000"), "detail_commit", 0xE9),
    (0x3CE2BE, bytes.fromhex("6a018d8f5e020000"), "detail_register", 0xE9),
    (0x16F2AC, bytes.fromhex("f30f104808"), "detail_model_screen", 0xE9),
    (0x16F2EB, bytes.fromhex("f30f10442410"), "detail_model_distance", 0xE9),
    (0x1CC80F, bytes.fromhex("f30f104b08"), "detail_grass_screen", 0xE9),
    (0x1CC91C, bytes.fromhex("d9542410d903"), "detail_grass_metric", 0xE9),
    (0x158D5E, bytes.fromhex("8b4424040f2f4058"), "detail_shader_threshold", 0xE9),
    (0x1CC51B, bytes.fromhex("807f0100752c"), "detail_grass_model", 0xE9),
    (0x1605CA, bytes.fromhex("0f877d000000"), "detail_grass_distance", 0xE9),
    (0x261350, bytes.fromhex("0fb6c103c7"), "detail_preset_compare", 0xE9),
    (0x2620DA, bytes.fromhex("8d04808d3c41"), "detail_preset_address", 0xE9),
    (0x1FF5B6, bytes.fromhex("83c508836c241001"), "detail_default_next", 0xE9),
    (0x262C08, bytes.fromhex("8bc35f5e5b"), "detail_options", 0xE9),
    (0x262C17, bytes.fromhex("8bc35f5e5b"), "detail_options", 0xE9),
    (0x2009B9, bytes.fromhex("8d8658050000"), "detail_label", 0xE9),
    (0x16EEF7, bytes.fromhex("80790100750b"), "detail_model", 0xE9),
    (0x158D26, bytes.fromhex("8b81e8000000"), "detail_shader", 0xE9),
    (0x1605E0, bytes.fromhex("f30f105150"), "detail_grass", 0xE9),
    (0x3D9C43, bytes.fromhex("8b9194810800"), "detail_texture", 0xE9),
    # The sun's shadow cascades: per-cascade caster cull, grass shadow LOD and distance.
    (0x175212, bytes.fromhex("0f84f6000000"), "detail_shadow_cull", 0xE9),
    (0x17528E, bytes.fromhex("f30f11442410"), "detail_shadow_threshold", 0xE9),
    (0x1CCB4C, bytes.fromhex("83fe1a750140"), "detail_grass_shadow_lod", 0xE9),
    (0x175724, bytes.fromhex("8b5424586a01"), "detail_grass_shadow_distance", 0xE9),
    # The local lights' shadow faces: the caster cull by the camera's screen factor.
    (0x190E4E, bytes.fromhex("f30f108a68030000"), "detail_light_shadow_threshold", 0xE9),
)
DETAIL_PATCHES = (
    (0x261373, bytes.fromhex("80f90a"), bytes.fromhex("80f90b")),
    (0x2620CA, bytes.fromhex("c74424100a000000"), bytes.fromhex("c74424100b000000")),
    (0x1FF46C, bytes.fromhex("c74424100a000000"), bytes.fromhex("c74424100b000000")),
    (0x262753, bytes.fromhex("bf13000000c6430413"), bytes.fromhex("bf14000000c6430414")),
    (0x2007B6, bytes.fromhex("6a13"), bytes.fromhex("6a14")),
    (0x200B10, bytes.fromhex("b313"), bytes.fromhex("b314")),
)
for _va, _old, _symbol, _opcode in DETAIL_HOOKS:
    INSTALLS[_va] = (JUMP, "distance detail: " + _symbol + "; native stack and ownership retained", None, None)

# Patch 381, decode codebooks: _make_words' only caller (0x681FE) reverses each returned
# word again. Store its final left-aligned representation at the first visit.
# The complete-tree checks and their free-on-error still precede 0x67DB6.
VORBIS_WORD_HOOKS = (
    (0x67D18, bytes.fromhex("893b83c3048bd6"), "vorbis_store_decode_word", 0xE9),
)
INSTALLS[0x67D18] = (JUMP, "_make_words: store the decoder's left-aligned code and resume the marker update",
                     None, None)
VORBIS_WORD_EDITS = (
    (0x67DB6, bytes.fromhex("33d2"), bytes.fromhex("eb46")),        # return the completed array
    (0x68241, bytes.fromhex("8b45f88b08"), bytes.fromhex("8b4df8eb0a")),  # keep filling codep, skip reversal
)

# Texture filtering, 16x or 8x (patch 348, README "Texture filtering: 16x or 8x"; anisotropy_026g.asm;
# docs/notes/graphics-options.md). register_samplers (0x157730) made s_anisotropic, the world's sampler,
# with MaxAnisotropy 8 as a constant (0x1577BA); r_max_anisotropic (options+CCh, 0..16, the stock default
# 4, "16x" of the stock list) was read nowhere. The sampler now takes 16 from a value of 4 and above, 8
# below (anisotropy_sampler); register_samplers runs again at an options change whose reasons hold the
# command's 20h ("recreate samplers"; engine_world::end_render_options_changing 0x118185..0x11818E), so
# Apply takes it at once. The list (count pushed at 0x26289F, 5 -> 2) shows the stock table's last two
# labels, 8x and 16x (its push of 0xA742F4 at 0x2628A1 names 0xA742F4 + 0Ch, under its relocation as
# before); its index counts from 3: initialize gives 0..3 (Off, 2x, 4x, 8x: what every player drew,
# 8x) index 0 and 4 and above index 1 (option_initialize, in place of the whole body; for every other
# list the index as patch 344 had it, no further than its last choice), apply writes index + 3
# (option_apply_value). The presets and Default settings never set the row (ids 9..19). No relocation
# is under a hook site.
ANISOTROPY_LIST = ((0x26289F, bytes.fromhex("6a05"), bytes.fromhex("6a02")),
                   (0x2628A1, bytes.fromhex("68f442a700"), bytes.fromhex("680043a700")))
# Patch 357, the streaming factor's ratio by selection, not a full sort (README "The streaming factor's
# ratio found without sorting them all"; streaming_factor_rank_026g.asm and .c).
STREAMING_FACTOR_RANK_HOOKS = (
    (0x1C85AD, bytes.fromhex("8bc633ff83f801"), "streaming_factor_rank", 0xE9),
)
INSTALLS[0x1C85AD] = (JUMP, "calculate_streaming_texture_factor: select the ascending triangle ratio at floor(3*n/4)", None, None)

ANISOTROPY_HOOKS = (
    (0x1577BA, bytes.fromhex("c744243008000000"), "anisotropy_sampler", 0xE9),
    (0x261130, bytes.fromhex("8b410885c0740e8b40408a108ac288511e88411dc3" "c6411e008a511e88511dc3"),
     "option_initialize", 0xE9),
    (0x2612AA, bytes.fromhex("8a461d88461e"), "option_apply_value", 0xE9),
)
INSTALLS[0xE37BA] = (INLINE, "threading::spawn's `mov edx,800000h`: thread_stack_size, EDX 1 MiB for the task pool's "
                     "threads (spawn's return address 0xFC4F6), 2 MiB for the rest", None, None)
INSTALLS[0x1577BA] = (JUMP, "register_samplers: s_anisotropic's MaxAnisotropy 16 from r_max_anisotropic 4 and above, "
                      "8 below", None, None)
INSTALLS[0x261130] = (JUMP, "options_item_int::initialize: the index no further than the list's last; Texture "
                      "filtering's counted from 3", None, None)
INSTALLS[0x2612AA] = (JUMP, "options_item_int::apply: the value written is Texture filtering's index + 3; "
                      "the original's flags made again", None, None)
# patch 395 (delayed_catch_up_026g.asm)
INSTALLS[0x245904] = (JUMP, "delayed_callbacks_queue::process 0x245860 after a chain's head played: delayed_chain_shift "
                      "makes the shift 0 for a head played late and goes on at the chain's loop 0x245910", None, None)
# patch 418 (range_bench_026g.asm)
INSTALLS[0x265EFE] = (JUMP, "start_item_upgrade 0x265DE0, its `push edi / push esi / call 0x265F80` "
                      "(place_decal_markers(character, item), `ret 8`): range_bench_markers makes that call for "
                      "every item but the shooting range's sandbox one (0xFFFFFE00), for which it releases the "
                      "markers alone (0x2662E0), and goes on at 0x265F05", None, None)
# Patch 427 (srgb_albedo's two code hooks, srgb_albedo_026g.asm): the albedo target's two views.
INSTALLS[0x3D2464] = (JUMP, "render_target::create 0x3D1ED0 before CreateRenderTargetView: srgb_albedo_target_views "
                            "makes a typeless target's stored view, then gives the game's call the sRGB one's "
                            "description, back at 0x3D246A; refused, to the game's own report 0x3D2476", None, None)
INSTALLS[0x3D255E] = (JUMP, "render_target::create, three of its four `push 0` for set_hw_texture 0x3D0D70: "
                            "srgb_albedo_shader_view, the sRGB one 1 for a typeless target, back at the fourth "
                            "0x3D2564", None, None)
# patch 402 (cook_wake_026g.asm)
INSTALLS[0x103125] = (JUMP, "resources_manager::add_resource_to_create 0x1030C0, its push onto a thread's own "
                      "to_create_resource: cook_wake_queued pushes, wakes that thread (0xF84D0) and goes on at "
                      "0x10312E", None, None)

# The bodies a patch replaces in place, at a function's entry: {VA: size}.
BODIES = {READ_ORDER_VA: READ_ORDER_SIZE}
# A vtable our code builds and installs at run time (a rule's, a cook's):
# the game calls through its slots, so each slot of ours must pop what the
# game's own vtable pops in the same place (the self-test's generalisation of
# check 53, test_call_shapes: our slot's function read from the built bytes,
# up to the next symbol, the model's from the original exe; a slot that holds
# the game's own function is the model itself). (what, the .section.json of
# the arena's block whose code holds it, its symbol (the RTTI locator, the slots after it),
# the model vtable's first slot or None (every slot must be a game function),
# the slots, how many of them are ours). Research's rule slot 16
# (rn_deserialize) popped 4 where tdm's pops 8 in #297's first build and
# crashed the game at its first sync: this is the check that catches it, for
# every patch. Every `*_vtable` symbol of the arena's link must be here
# (audit_vtables).
#
# The last field: {slot: (check script, case)} for each slot of ours, the
# case of that patch's Unicorn check that reaches the slot through the
# game's own call site (the loop or dispatcher that calls it in the game,
# with what the game passes there), not by calling our function directly.
# A `ret` comparison cannot see the order of the arguments: Research's slot 7
# took (type, time, data) where the game passes (type, data, time) (#297's
# review). The self-test fails a slot of ours with no such case, or a case
# its script does not have (test_call_shapes).
RESEARCH_CHECK = "check_research_026g.py"
RATTLE_CHECK = "check_rattle_026g.py"
INSTALLED_VTABLES = (
    # The Rattle (patch 59): Rattle's artefact vtable with the active's seven
    # slots of ours, as Spring's has them.
    ("the Rattle's artefact", "rattle.code", "rt_vtable", 0xA06124, 36, 7, {
        18: (RATTLE_CHECK, "driven: slot 18, fill_ui_info(info), through the hud's quick slot 0x23A25B"),
        26: (RATTLE_CHECK, "driven: slot 26, serialize(writer, dumper), through generic_anomaly_core::serialize's "
                           "loop 0x31B074"),
        27: (RATTLE_CHECK, "driven: slot 27, deserialize(reader, a, b), through generic_anomaly_core::deserialize's "
                           "loop 0x31B1A0"),
        30: (RATTLE_CHECK, "driven: slot 30, tick_impl(dt, time), through artefact_base::tick 0x313200"),
        32: (RATTLE_CHECK, "driven: slot 32, enable_active(time), through artefact_base::action 0x313300"),
        34: (RATTLE_CHECK, "driven: slot 34, disable_active, through artefact_base::decrement_amount 0x313530"),
        35: (RATTLE_CHECK, "driven: slot 35, active_effect_ended, through artefact_base::tick 0x313200"),
    }),
    # The Coil (patch 59, docs/notes/coil.md): the Rattle's slots in a vtable of its own, its identity.
    ("the Coil's artefact", "rattle.code", "coil_vtable", 0xA06124, 36, 7, {
        18: (RATTLE_CHECK, "driven: the Coil's slot 18, fill_ui_info(info), through the hud's quick slot 0x23A25B"),
        26: (RATTLE_CHECK, "driven: the Coil's slot 26, serialize(writer, dumper), through "
                           "generic_anomaly_core::serialize's loop 0x31B074"),
        27: (RATTLE_CHECK, "driven: the Coil's slot 27, deserialize(reader, a, b), through "
                           "generic_anomaly_core::deserialize's loop 0x31B1A0"),
        30: (RATTLE_CHECK, "driven: the Coil's slot 30, tick_impl(dt, time), through artefact_base::tick 0x313200"),
        32: (RATTLE_CHECK, "driven: the Coil's slot 32, enable_active(time), through artefact_base::action 0x313300"),
        34: (RATTLE_CHECK, "driven: the Coil's slot 34, disable_active, through artefact_base::decrement_amount "
                           "0x313530"),
        35: (RATTLE_CHECK, "driven: the Coil's slot 35, active_effect_ended, through artefact_base::tick 0x313200"),
    }),
    ("Distance detail's command", "detail.code", "detail_command_vtable", 0xA28658, 7, 1, {
        1: ("check_detail_026g.py", "driven: command execute through native integer Apply at 0x2612ef"),
    }),
    ("Research's rule", "research.code", "rn_rule_vtable", 0xA15DA4, 20, 9, {
        7: (RESEARCH_CHECK, "driven: slot 7, on_event(type, data, time), through the dispatcher 0x2D1EA0"),
        8: (RESEARCH_CHECK, "driven: slot 8, entered(place, time), through the world's loop 0x2D2010"),
        9: (RESEARCH_CHECK, "driven: slot 9, left(place, time), through the world's loop 0x2D2130"),
        11: (RESEARCH_CHECK, "driven: slot 11, set_game_world_core, through the world's loop 0x2D3B40"),
        12: (RESEARCH_CHECK, "driven: slot 12, the blackboard, through the world's loop 0x2D5906"),
        15: (RESEARCH_CHECK, "the game's serialize loop (0x2D2661)"),
        16: (RESEARCH_CHECK, "the game's deserialize loop (0x2D2B42)"),
        17: (RESEARCH_CHECK, "driven: slot 17, fill_match_hud_state(hud, ?), through the hud's loop 0x2D36D0"),
        18: (RESEARCH_CHECK, "driven: slot 18, rule_completed(time), through the world's loop 0x2D2730"),
    }),
    ("Research's cook", "research.code", "rn_cook_vtable", 0x9FD8AC, 11, 2, {
        9: (RESEARCH_CHECK, "driven: the cook's create and size through translate 0x2F4290's calls"),
        10: (RESEARCH_CHECK, "driven: the cook's create and size through translate 0x2F4290's calls"),
    }),
    ("Research's rule's link resolver", "research.code", "rn_resolver_vtable", None, 1, 0, {}),

) + hooks_026g.installed_vtables()
# What our code hands the game at run time to call later (a callback, a
# boost::function, a tick delegate): no write of build() shows them, so each
# is declared with the instruction that hands it over and the game's own
# function it stands in for: (what, the code's name (its .section.bin, or an
# arena block), the bytes before the
# pointer in that instruction (the code holds them once), the model, why
# that model, (check script, the case that calls it through the game's own
# caller)) (the last as INSTALLED_VTABLES' slots).
CALLBACKS = (
    ("the late join's query: query_completed", "late_join", bytes.fromhex("6a00566a008d83"), 0x27AA20,
     "0x27D280 makes the network client's boost member callback of its resource queries; its one other "
     "call (0x27B04C) binds 0x27AA20, the client's own queries_completed (ecx = the client, [esp+4] the "
     "queries_result); the marker is the `push 0 / push esi / push 0 / lea eax,[ebx+query_completed]` "
     "before `push eax` (query_completed's VA follows the lea's `8D 83`)",
     ("check_late_join_026g.py", "driven: query_completed through the game's boost invoker 0x202300")),
    ("a weapon's camouflage bake: bake_done", "weapon_camo", b"\xC7\x40\x08", 0x126830,
     "BIND_MANAGER 0x9ED148 binds a `void (*)(A*, B*)`; the game binds 0x126830 with it at 0x126A2C "
     "(a bake query of query_resources 0xE5B60, as weapon_camo's); the marker is bind's "
     "`mov dword [eax+8], bake_done` (bake_done's VA follows `C7 40 08`)",
     ("check_weapon_camo_026g.py", "the callback deallocates P from the game's allocator")),
    ("Research's tick: rn_tick", "research.code", bytes.fromhex("c78114010000"), 0x317F10,
     "rn_set_core puts it in the world's second tick list as timelimit_rule_core's set_game_world_core "
     "(0x318050) puts its tick 0x317F10; the list's runner 0x2D1D20 calls it with ecx the object and "
     "(dt, time, step); the marker is `mov dword [ecx+114h], rn_tick` (the delegate's function)",
     (RESEARCH_CHECK, "driven: the tick's (dt, time) through the tick list's runner 0x2D1D20")),
)


def is_cave(old):
    """A write into the int3 padding between the game's functions: our code."""
    return len(old) >= 5 and set(old) == {0xCC}


def our_ranges(data, writes):
    """[(lo, hi)] of our code: the executable sections build() adds (`.srp`,
    `.srpc`, `.srpx`; not `.srpd` or `.srpxd`, data and state), the caves it
    wrote into the padding and the code over on_hash_mismatch."""
    headers = Headers(data)
    ours = [(IMAGE_BASE + rva, IMAGE_BASE + rva + vsize) for name, rva, vsize, _, _, flags in headers.sections(data)
            if name.startswith(b".srp") and flags & 0x20000000]
    return ours + [(va, va + len(new)) for va, old, new in writes if is_cave(old) or va == HASH_MISMATCH_VA]


def installs_of(data, writes):
    """{site VA: (how, our VA, the original's bytes from the site)} of every
    function build() made the game call, found at any offset of any write
    into the game's sections: a `call` (E8) or `jmp` (E9) rel32 to our code,
    any other 4 bytes that name our code ("pointer": a slot, a delegate, a
    `push imm32`, a `mov imm32`), and a body replaced in place ("body").
    An address in the arena's data and state that the game is given (a table
    it reads) is data, not an install: `.srpxd` is not executable, so not in
    our_ranges."""
    ours = our_ranges(data, writes)
    inside = lambda target: any(lo <= target < hi for lo, hi in ours)
    out = {}
    for va, old, new in writes:
        if is_cave(old) or va == HASH_MISMATCH_VA:
            continue
        if va in BODIES and len(new) == BODIES[va]:
            out[va] = ("body", va, old)
            continue
        taken = set()
        for at in range(len(new) - 4):
            if new[at] in (0xE8, 0xE9) and at + 5 <= len(new):
                target = (va + at + 5 + struct.unpack_from("<i", new, at + 1)[0]) & 0xFFFFFFFF
                if inside(target):
                    out[va + at] = ("call" if new[at] == 0xE8 else "jmp", target, old[at:])
                    taken.update(range(at, at + 5))
        for at in range(len(new) - 3):
            value = struct.unpack_from("<I", new, at)[0]
            if at not in taken and inside(value):
                out[va + at] = ("pointer", value, old[at:])
    return out


def audit_installs(data, writes, installs=None):
    """Every function build() made the game call is declared in INSTALLS
    (or `installs`), with a kind that fits the site; else the build stops."""
    installs = INSTALLS if installs is None else installs
    pushes = re.compile(rb"(?:[\x50-\x57]|\x6A.|\x68.{4})*", re.S)
    for va, (how, target, old) in sorted(installs_of(data, writes).items()):
        if va not in installs:
            sys.exit(f"{va:#x}: a {how} into our code ({target:#x}) with no call shape declared: give it a kind "
                     f"and its model in patch_026g.py's INSTALLS (client_patch.md section 0.4)")
        kind = installs[va][0]
        fits = {"call": (CALLEE, INLINE, ABI), "jmp": (ENTRY, JUMP), "pointer": (SLOT,), "body": (ENTRY,)}[how]
        if kind not in fits:
            sys.exit(f"{va:#x}: a {how} into our code declared {kind}; a {how} is {' or '.join(fits)}")
        if kind == CALLEE and not (len(old) >= 5 and old[-5] == 0xE8 and pushes.fullmatch(old[:-5])):
            sys.exit(f"{va:#x}: declared {CALLEE}, but the original's {old.hex()} is not `[push ...] call`")
        if kind == INLINE and old[0] == 0xE8:
            sys.exit(f"{va:#x}: declared {INLINE}, but the original is a call: {CALLEE}")
        if kind == ABI and not (type(installs[va][2]) is int and installs[va][3]):
            sys.exit(f"{va:#x}: declared {ABI} without the bytes it pops and why")


# Patch 125's watch (module_report, module_watch_026g.asm): the exe's TLS
# directory (0xA365A8) names a callback list of our own. The original's
# AddressOfCallBacks (+0Ch) is 0x884AA4, a list that is its terminator alone
# (the exe has no TLS callback); ours is module_watch_callbacks (the block
# module_watch.data): module_watch_tls, then 0. The loader calls it on the
# main thread before the entry point and on every later thread (stdcall, 3
# arguments: `ret 0Ch`), and it is where the patch starts and registers
# ntdll's DLL notification (module_watch_dll, the same shape). The field
# already has its base relocation (the exe is never rebased).
MODULE_WATCH_TLS_SLOT = (0xA365B4, struct.pack("<I", 0x884AA4), "module_watch_callbacks")


# The Rust lohooks (hooks_026g.py): each a jmp to its generated entry,
# which goes on past the span or replays it.
for _va, _owner, _what in hooks_026g.lohook_sites():
    INSTALLS[_va] = (JUMP, f"{_what}: {_owner} (Rust lohook)", None, None)


# `.srpx` and `.srpxd`, the arena of the later patches (client_patch.md
# section 0.3; README "The arena"). The exe's section table has room for
# twelve entries (it is at 210h and the headers end at 400h, where the first
# section's bytes begin); the game's seven, `.srp`, `.srpd` and `.srpc` (the
# death camera's page, then `.srpw`'s three) take ten. The arena takes the
# last two, from the page after `.srpc` (ARENA_VA): `.srpx`, its code blocks,
# read and execute, then from the next page `.srpxd`, its data and state
# blocks, read and write. No section of the exe is both writable and
# executable (refuse_writable_code; until 2026-12 the arena was one section,
# `.srpx`, code, data and state together, writable and executable). A patch
# that needs room declares its blocks in ARENA, each with its C or NASM
# sources, and the tooling links them (link_026g.py): every source an ELF32
# object, all of them linked by GNU ld at ARENA_VA, a block an output
# section, the code blocks in ARENA's order and then the others in ARENA's
# order, each at the next multiple of its alignment, its size what its
# sources hold. A patch calls another's functions (the engine library's) by
# their names, and a hook site takes its target from the link by symbol
# (arena_target), so no block keeps a VA of its own: the exe is made whole
# for every release and never rebased, and nothing outside it holds an
# address of the arena. The file holds the whole arena (a state block as
# zeros), and only the sections' sizes and SizeOfImage grow. With no block
# declared there would be neither section; with no data or state block, no
# `.srpxd`.
# What a patch writes at run time, and what the game writes into an object a
# patch hands it, is in a data or state block (a source's .data and .bss): a
# write into a code block (its .text and .rodata: a C `const` or string, a
# Rust `static` without interior mutability, a NASM label of `section .text`
# or `.rodata`) is an access violation in the game, and so is running
# anything in a data or state block (the exe is NX_COMPAT).
#   ArenaBlock(name, kind, align, sources): name "<patch>.<what>", unique;
#   kind "code" (the sources' .text and .rodata, int3 after them), "data"
#   (their .data) or "state" (their .bss: zeros); align a power of two from
#   16, 0x1000 for a page of its own; sources the .c and .asm files.
# A new patch adds its blocks (anywhere: the order is only the layout's) and
# its source files.
ARENA_NAME = b".srpx\0\0\0"
ARENA_CHARACTERISTICS = 0x60000020              # code, execute, read (as .srp)
ARENA_DATA_NAME = b".srpxd\0\0"
ARENA_DATA_CHARACTERISTICS = 0xC0000040         # initialized data, read, write
ARENA_VA = 0xA42D000                            # weapon_camo_va + .srpw's three pages (WEAPON_CAMO_SIZE)
# The most the arena may take: a block of a runaway size (a state array, a
# table) stops the link instead of growing the image. Raise it on purpose.
# It is our own number, for the code and the data together (the data follows
# the code, so either may take what is left): `.srpx` and `.srpxd` are the
# image's last sections, nothing follows them in the file's layout, and only
# their sizes and SizeOfImage grow with them.
# What a larger arena costs is its own bytes of the game's address space, at
# the image's end, where the engine's arenas and the video driver take theirs
# from what is free (memory-report.md).
# Earlier limits were 0x100000 through patch 120, 0x180000 through 160,
# 0x310000 through 269, then 0x320000, 0x340000 and 0x360000. The lobby
# stack in revision 88 took the limit to 0x370000, the December 10 merges
# to 0x380000, Sponge and Rattle to 0x390000, Vostok to 0x3a0000 and the Coil to 0x3b0000.
# Per-item reticles (patch 396) took the limit to 0x3c0000. The independent
# teammate model instances and bounded pickup history took it to 0x3d0000,
# the performance patches of December 17 (the geometry share's index, the
# bake starts' queue) to 0x3e0000, the parts guns wear (patch 161's look, the
# lobby's part sets) to 0x3f0000, the shooting range's bench (patch 418) to 0x400000,
# the shared shaders' table (patch 419: 64 KiB of state) to 0x410000,
# the range desk's display and asynchronous weapon preparation to 0x420000,
# the mechanism, flamethrower, 3D projectile and loop audio patches (420..423) to 0x440000,
# and the rendering drafts of release/next (the shader review's options, AO, reflections,
# upscaling, particles and smoke) to 0x450000, the glass layer's list of a frame's one-layer
# surfaces (patch 447: 80 KiB of state), the baked occlusion and the motion data
# (patches 446, 450) to 0x490000.
# (combined with upstream 0x490000 -> 0x510000 below)
# and the mechanism, flamethrower, 3D projectile and loop audio patches (420..423) to 0x440000.
# The missions' patches (600..614) took it to 0x450000.
# The missions' patches (600..628) took it to 0x480000; the night's (mist sheets,
# night vision, goggles, the slung weapon, give way; to 647) to 0x4a0000, and
# the calm holds of the sister long guns with the goggles' last places to 0x4b0000, and
# the carried long stocks with the arena room's 64 KiB kept free to 0x4c0000.
ARENA_LIMIT = 0x520000
ArenaBlock = linker.ArenaBlock

ARENA = (
    # the Rattle, patch 59: the asm's nine entries and stubs, then the C code
    ArenaBlock("rattle.code", "code", 0x1000, ("rattle_026g.asm", "rattle_026g.c")),
    ArenaBlock("rattle.state", "state", 0x10, ("rattle_026g.c",)),                  # rt_g: the steps' quiet
    ArenaBlock("bullet_bounds.code", "code", 0x1000, ("bullet_bounds_026g.asm",)),
    ArenaBlock("match_stat_map.code", "code", 0x10, ("match_stat_map_026g.asm",)),
    ArenaBlock("startup_clock.code", "code", 0x10, ("startup_clock_026g.asm",)),
    ArenaBlock("overlap_pairs.code", "code", 0x10, ("overlap_pairs_026g.asm",)),      # patch 371
    ArenaBlock("weight_ui.code", "code", 0x1000, ("weight_ui_026g.asm", "weight_ui_026g.c")),
    ArenaBlock("weight_ui.state", "state", 0x1000, ("weight_ui_026g.c",)),
    # Research, patch 53: four aligned asm entries and stubs, then Rust
    ArenaBlock("research.code", "code", 0x1000,
               ("research_026g.asm", "research_arena/Cargo.toml")),
    # the cook's RTTI type descriptor: the game's type_info::name writes its name cache
    ArenaBlock("research.data", "data", 0x10, ("research_arena/Cargo.toml",)),
    # its rule's cook and the hud's cache (research_arena's STATE)
    ArenaBlock("research.state", "state", 0x1000, ("research_arena/Cargo.toml",)),
    ArenaBlock("artefacts.code", "code", 0x1000, ("artefacts_026g.asm",)),       # patch 54
    ArenaBlock("arms_race_animations.code", "code", 0x10, ("arms_race_animations_026g.c",)),
    ArenaBlock("engine.code", "code", 0x1000, ("engine_026g.asm",)),             # the engine-function library
    ArenaBlock("match_keys.code", "code", 0x1000, ("match_keys_026g.asm",)),     # patch 58
    ArenaBlock("match_keys.state", "state", 0x1000, ("match_keys_026g.asm",)),   # its option's variable
    ArenaBlock("hide_ui.code", "code", 0x1000, ("hide_ui_026g.asm",)),           # patch 62
    ArenaBlock("hide_ui.data", "data", 0x1000, ("hide_ui_026g.asm",)),           # the options' 61 controls
    ArenaBlock("item_hotkeys.data", "data", 0x10, ("item_hotkeys_026g.asm",)),   # patch 149: the action table
    ArenaBlock("kill_feed.code", "code", 0x1000, ("kill_feed_026g.asm",)),       # patch 67
    ArenaBlock("audio_device.code", "code", 0x1000, ("audio_device_026g.c", "audio_device_engine_026g.c")),  # patch 100
    ArenaBlock("audio_device.state", "state", 0x10, ("audio_device_026g.c", "audio_device_engine_026g.c")),  # its engine
    # The Rust exe patches (the framework's example is patch 34, the
    # commit_suicide key): one crate, its generated hook entries, the arena's
    # block patches.code (docs/notes/rust_patches.md, hooks_026g.py).
    ArenaBlock("patches.code", "code", 0x1000, hooks_026g.arena_sources()),
    # the crate's statics: patch 76's corpses and pool, shots and trace
    # (rust/patches/src/ragdoll.rs; vostok's Lock and GameCell)
    ArenaBlock("patches.data", "data", 0x1000, ("rust/patches/Cargo.toml",)),
    ArenaBlock("patches.state", "state", 0x1000, ("rust/patches/Cargo.toml",)),
    # patch 254: the tank's hud cell's cache (tank_place_026g.asm)
    ArenaBlock("tank_place.state", "state", 0x10, ("tank_place_026g.asm",)),
    # patch 98: the history item's six world sections on the heap
    ArenaBlock("world_sections.code", "code", 0x1000, ("world_sections_026g.asm",)),
    # patch 125: the TLS callback and the DLL notification Windows calls, and the TLS directory's callback list
    ArenaBlock("module_watch.code", "code", 0x10, ("module_watch_026g.asm",)),
    ArenaBlock("module_watch.data", "data", 0x10, ("module_watch_026g.asm",)),
    ArenaBlock("detail.code", "code", 0x1000, ("detail_026g.asm", "detail_026g.c")),
    ArenaBlock("detail.data", "data", 0x10, ("detail_026g.asm",)),
    ArenaBlock("ambient_021.code", "code", 0x10, ("ambient_021_026g.asm", "ambient_021_026g.c")),
    ArenaBlock("streaming_factor_rank.code", "code", 0x10, ("streaming_factor_rank_026g.asm", "streaming_factor_rank_026g.c")),  # patch 357
    ArenaBlock("vorbis_words.code", "code", 0x10, ("vorbis_words_026g.asm",)),
    ArenaBlock("anisotropy.code", "code", 0x10, ("anisotropy_026g.asm",)),       # patch 348
    ArenaBlock("thread_stacks.code", "code", 0x10, ("thread_stacks_026g.asm",)), # patch 128, #3617
    # patch 29: the lobby's link starts the updater (a replay, the shooting range)
    ArenaBlock("replay_link.code", "code", 0x10, ("replay_link_026g.asm",)),
)


_GENERATED = []


def generate_sources(original=None):
    """Writes the arena's generated sources, never committed (srp-026g/.gitignore):
    engine_026g.py's library and `raw` layer, hooks_026g.py's entries and shims
    (a span hook's bytes from `original`, the exe built from, else the one
    SRP_026G_EXE names) and patch 79's language table (localization_026g.py).
    Once a process, before its first link; a file that already holds its bytes
    is left alone (cargo and rust-analyzer see no change), another renamed
    into place whole (tools/check runs builds of one tree at once)."""
    if _GENERATED:
        return
    import engine_026g
    import localization_026g
    try:
        files = {**engine_026g.outputs(),
                 **hooks_026g.outputs(exe=hooks_026g.original_reader(original) if original else None),
                 localization_026g.RUST_TABLE: localization_026g.rust_table().encode()}
    except (engine_026g.Refused, hooks_026g.Bad, ValueError) as error:
        sys.exit(f"the arena's generated sources: {error}")
    for path, content in files.items():
        if not path.is_file() or path.read_bytes() != content:
            part = path.with_name(f".{path.name}.{os.getpid()}")
            part.write_bytes(content)
            os.replace(part, path)
    _GENERATED.append(True)


def arena(blocks=None, tools=None):
    """The linked arena (link_026g.Linked) of `blocks` (ARENA when None, or
    the self-test's made-up arenas), its generated sources written first; the
    build stops when it cannot be linked."""
    generate_sources()
    default = blocks is None
    blocks = ARENA if default else tuple(blocks)
    if default:
        try:
            hooks_026g.check_layers()                 # raw/vostok/patches (rust_patches.md)
        except hooks_026g.Bad as error:
            sys.exit(f"the Rust patches: {error}")
    try:
        return linker.link(blocks, ARENA_VA, ARENA_LIMIT, tools)
    except linker.LinkError as error:
        sys.exit(f".srpx: {error}")


def arena_target(linked, symbol):
    """The VA of `symbol`, a global of a code block of the arena: what a hook
    calls or jumps to; else the build stops."""
    va = linked.symbols.get(symbol)
    home = next((b for b in linked.blocks.values() if va is not None and b.va <= va < b.va + b.size), None)
    if home is None or home.kind != "code":
        sys.exit(f".srpx: {symbol!r} is no global symbol of a code block of the arena (a hook's target is a "
                 f"`global` of its block's NASM, or a C function)")
    return va


def add_arena(data, linked):
    """Appends the linked arena after the last section: `.srpx`, its code
    blocks at ARENA_VA (read, execute), and `.srpxd`, its data and state
    blocks from linked.data_va (read, write); a part with no block adds no
    section. Returns the new file. No arena (None): `data` as it is."""
    if linked is None:
        return data
    headers = Headers(data)
    if IMAGE_BASE + struct.unpack_from("<I", data, headers.size_of_image_at)[0] != ARENA_VA or linked.va != ARENA_VA:
        sys.exit(f".srpx: the image does not end at {ARENA_VA:#x}, where the arena begins (has `.srpc` grown "
                 f"past its four pages?)")
    blocks = linked.blocks.values()
    code_end = max((b.va + b.size for b in blocks if b.kind == "code"), default=ARENA_VA)
    if code_end > linked.data_va or any(b.va < linked.data_va for b in blocks if b.kind != "code"):
        sys.exit(f".srpx: a code block past {linked.data_va:#x}, where the arena's data begins, or a data or state "
                 "block before it")
    if code_end > ARENA_VA:
        data = append_section(data, ARENA_NAME, ARENA_VA, linked.image[:code_end - ARENA_VA], ARENA_CHARACTERISTICS)
    if linked.va + linked.size > linked.data_va:
        data = append_section(data, ARENA_DATA_NAME, linked.data_va, linked.image[linked.data_va - ARENA_VA:],
                              ARENA_DATA_CHARACTERISTICS)
    return data


IMAGE_SCN_CNT_CODE, IMAGE_SCN_CNT_INITIALIZED_DATA = 0x20, 0x40
IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_WRITE = 0x20000000, 0x80000000


def refuse_writable_code(data):
    """Stops the build when a section of `data` is both writable and
    executable: a section is code (read, execute) or data (read, write),
    never both."""
    both = [name.rstrip(b"\0").decode(errors="replace") for name, *_, flags in Headers(data).sections(data)
            if flags & IMAGE_SCN_MEM_EXECUTE and flags & IMAGE_SCN_MEM_WRITE]
    if both:
        sys.exit(f"{', '.join(both)}: writable and executable; a section is code (read, execute) or data "
                 "(read, write), never both")


# Research, mode 5 (patch 53, README; client_patch.md section 3.50;
# docs/notes/research_mode.md): research_026g.asm's four aligned entries and stubs,
# then research_arena and research-rule's Rust code and constant data, in
# the arena's block research.code; the Rust code's state (the
# rule's cook, the hud's cache: rn_state) in research.state, zeroed.
# Four hooks, `call` or `jmp` to an entry:
# - the game's constructor, `mov eax,ebx / call 0x1EC170` at 0x1E9B4C (after
#   its own client rule cooks; ebx = the game): register, which registers the
#   rule's cook (class RESEARCH_CLASS) and does the two instructions;
# - game_world_ui::update_ui, `cmp dword [edi+20h],4 / jne 0x23B3FC` at
#   0x23B3DE (after the teams' points went to the movie): hud, the units on
#   the movie (root.research_update) and their messages, then the compare;
# - update_ui, `cmp eax,4 / jne 0x23B36A` at 0x23B351 (the match's first
#   message by mode): welcome, mode 5's st_start_match_welcome_message_5.
# - update_ui's update_player_icons call at 0x23B207: world markers, before
#   the HUD's 40 ms gate.
# No base relocation is under a site and no branch aims inside one.
RESEARCH_ASM_SIZE = 0x100                      # research_026g.asm, int3 to 0x100: the Rust code after it
RESEARCH_CLASS = 0x1E0                         # research_arena CLASS: the mode configs' rules[2]
RESEARCH_HOOKS = (
    (0x23B207, bytes.fromhex("e804f8ffff"), "research_icons", 0xE8),
    (0x1E9B4C, bytes.fromhex("8bc3e81d260000"), "research_register", 0xE8),  # the game's constructor
    (0x23B3DE, bytes.fromhex("837f20047518"), "research_hud", 0xE8),         # update_ui after the teams' points
    (0x23B351, bytes.fromhex("83f8047514"), "research_welcome", 0xE9),       # update_ui's first message
)
RESEARCH_EXITS = (0x23B35B,)          # update_ui's message (research_026g.asm WELCOME_SHOW)
# The engine-function library (engine_026g.py, client_patch.md section 0.5):
# a cdecl thunk per engine function our code calls, each the global symbol
# `engine_...` in the arena's block engine.code. One copy for every patch, so
# one ABI check (check_engine_026g.py) covers every caller.


def arena_symbols(linked):
    """{block: {symbol: VA}} of every symbol the link defined (locals too)."""
    out = {name: {} for name in linked.blocks}
    for name, va, block, _ in linked.every:
        out[block][name] = va
    return out


def audit_vtables(vtables=None, symbols=None):
    """Every `*_vtable` symbol of the arena's link is declared in
    INSTALLED_VTABLES; else the build stops (a vtable our code hands the game
    with no model would go unchecked)."""
    vtables = INSTALLED_VTABLES if vtables is None else vtables
    symbols = arena_symbols(arena()) if symbols is None else symbols
    declared = {(row[1], row[2]) for row in vtables}
    for block, table in sorted(symbols.items()):
        for symbol in sorted(table):
            if symbol.endswith("_vtable") and (block, symbol) not in declared:
                sys.exit(f"{block}: {symbol} is a vtable our code installs with no model: declare it in "
                         f"patch_026g.py's INSTALLED_VTABLES (client_patch.md section 0.4)")


def hook_bytes(base, va, expected, offset, opcode):
    """The bytes a hook site gets: the call or jump to base+offset and nops."""
    return bytes([opcode]) + struct.pack("<i", base + offset - va - 5) + b"\x90" * (len(expected) - 5)


def late_join_hook(va, expected, offset, opcode):
    return hook_bytes(LATE_JOIN_VA, va, expected, offset, opcode)

HOOKS = [
    # network_client::on_match_ready, ebx = network_client: mov ebx,[ebx+1F1C48h]
    (0x27AEA1, bytes.fromhex("8b9b481c1f00")),
    # on_match_packet_received, case 0xF6: cmp byte [g_debug_hash_mismatches],0
    (0x27A505, bytes.fromhex("803d2cd3f10100")),
]
HOOKS_EXITS = (0x27A5AB,)             # case 0xF6: skips the rest of the message (snapshot_upload REQUEST_DONE)


def parse_server(text):
    """The login client has a 64-byte host buffer; reserve its NUL byte."""
    match = re.fullmatch(r"([A-Za-z0-9](?:[A-Za-z0-9.-]{0,61}[A-Za-z0-9])?):([0-9]{1,5})", text)
    if not match or not 1 <= int(match.group(2)) <= 65535:
        sys.exit("server must be host:port (ASCII host up to 63 bytes, port 1..65535)")
    return f"{match.group(1)}:{int(match.group(2))}"


def file_offset(va):
    assert TEXT_VA <= va < TEXT_VA + TEXT_VSIZE
    return va - TEXT_VA + TEXT_FILE


def data_file_offset(va):
    assert DATA_VA <= va < DATA_VA + DATA_FILE_SIZE
    return va - DATA_VA + DATA_FILE


# Every write of build() into the original's sections: (VA, the original's
# bytes, the new ones), in order. audit_installs reads it.
WRITES = []
# The arena build() linked (None: a build without one).
BUILT_ARENA = [None]

# The one place build() writes (docs/notes/rust_patches.md, "The build"):
# every write into the original's bytes (an install, a data or constant
# patch, an in-place rewrite, a cave, a base relocation turned off) and every
# section it adds goes through apply() / record_section(), which records its
# owner (the named instance: the install table that holds its VA, a Rust
# patch, or a section) and its span (file offsets), and stops the build when
# two writes cover the same bytes. The PE header's counters (the number of
# sections, SizeOfImage, SizeOfCode, the certificate directory, the
# checksum) are the file's bookkeeping, updated by the section adders, not a
# patch's write. selftest_026g.py replays APPLIED onto the original and
# checks the image is exactly what build() made.
Applied = collections.namedtuple("Applied", "owner kind va at new")
APPLIED = []
# Install tables that hold other named tables' rows: a write in both is the
# aggregate's (one patch's whole install set) - GATHER is the gather events
# and the gather lock, the late join's hooks and patches its many parts.
INSTANCE_AGGREGATES = ("GATHER", "LATE_JOIN_HOOKS", "LATE_JOIN_PATCHES", "FOV_PATCHES", "FORWARD_SCROLL_HOOKS")
_INSTANCE_INDEX = {}
_BUILDING = [False]                # inside build(): apply() records


def _install_rows(value):
    """The install rows a module value holds: (VA, original bytes, ...) or a
    tuple or list of them."""
    is_row = lambda v: isinstance(v, tuple) and len(v) >= 2 and isinstance(v[0], int) \
        and isinstance(v[1], (bytes, bytearray))
    if is_row(value):
        return [value]
    if isinstance(value, (tuple, list)) and value and all(is_row(v) for v in value):
        return list(value)
    return []


def instance_of(va):
    """The named instance a write at `va` belongs to: the Rust patch whose
    hook it is, else the one install table of this module that holds the VA
    (an aggregate over its parts); the build stops on none or two."""
    if not _INSTANCE_INDEX:
        for name, value in globals().items():
            if name.isupper() and name not in ("WRITES", "APPLIED"):
                for row in _install_rows(value):
                    _INSTANCE_INDEX.setdefault(row[0], set()).add(name)
        for site, owner in hooks_026g.install_sites():
            _INSTANCE_INDEX[site] = {f"rust:{owner}"}
    names = _INSTANCE_INDEX.get(va, set())
    names = (names & set(INSTANCE_AGGREGATES)) or names
    if len(names) != 1:
        sys.exit(f"{va:#x}: a write {'in no named instance' if not names else 'of ' + ', '.join(sorted(names))}: "
                 "every write is one install table's (or a Rust patch's)")
    return next(iter(names))


def _claim(owner, kind, va, at, new):
    """Records a write's span; stops on an overlap with any earlier one. A
    write outside build() (a check patching its own copy) is not recorded."""
    if not _BUILDING[0]:
        return
    hi = at + len(new)
    for other in APPLIED:
        if other.at < hi and at < other.at + len(other.new):
            sys.exit(f"{kind} of {owner} at file {at:#x} ({va:#x}) overlaps {other.kind} of {other.owner} at file "
                     f"{other.at:#x} ({other.va:#x}): two writes over the same bytes")
    APPLIED.append(Applied(owner, kind, va, at, bytes(new)))


def apply(data, at, va, expected, new, owner=None):
    """Writes `new` over `expected` at file offset `at` (VA `va`): the build's
    one writer of the original's bytes."""
    found = bytes(data[at:at + len(expected)])
    if found != expected or len(new) != len(expected):
        sys.exit(f"{va:#x}: expected {expected.hex()}, found {found.hex()}")
    if _BUILDING[0]:
        _claim(owner or instance_of(va), "write", va, at, new)
    data[at:at + len(new)] = new
    WRITES.append((va, bytes(expected), bytes(new)))


def instances_text(applied=None):
    """Every named instance and what it wrote (`patch_026g.py <exe> --check
    --installs`): its installs (VA, bytes), relocations turned off and
    sections."""
    applied = APPLIED if applied is None else applied
    lines = []
    for owner in sorted({a.owner for a in applied}):
        mine = [a for a in applied if a.owner == owner]
        lines.append(f"{owner}: {len(mine)}")
        for a in mine:
            where = f"{a.va:#x}" if a.va is not None else "-"
            lines.append(f"    {a.kind:<15} {where:>10}  file {a.at:#x}  {len(a.new)} bytes")
    return "\n".join(lines)


def record_section(owner, at, size, slot):
    """A section build() adds: its header slot and its file bytes, owned."""
    _claim(owner, "section header", None, slot, bytes(40))
    _claim(owner, "section", None, at, bytes(size))


def patch_value(data, va, expected, new):
    """As `patch`, for a value in .data."""
    apply(data, data_file_offset(va), va, expected, new)


def patch_section_value(data, va, expected, new):
    """As `patch`, for a value in any section of the original's (the
    replay client's vtable is in .rdata)."""
    headers = Headers(data)
    for _, rva, vsize, raw, _, _ in headers.sections(data):
        if IMAGE_BASE + rva <= va < IMAGE_BASE + rva + vsize:
            at = va - IMAGE_BASE - rva + raw
            break
    else:
        sys.exit(f"{va:#x}: in no section")
    apply(data, at, va, expected, new)


def patch(data, va, expected, new, owner=None):
    apply(data, file_offset(va), va, expected, new, owner)


class Headers:
    """The few PE header fields the patch reads or changes (PE32 only)."""

    def __init__(self, data):
        self.pe = struct.unpack_from("<I", data, 0x3C)[0]
        if data[self.pe:self.pe + 4] != b"PE\0\0":
            sys.exit("not a PE file")
        self.count_at = self.pe + 6
        self.optional = self.pe + 24
        if struct.unpack_from("<H", data, self.optional)[0] != 0x10B:
            sys.exit("not a PE32 image")
        self.size_of_code_at = self.optional + 4
        self.size_of_initialized_data_at = self.optional + 8
        self.size_of_image_at = self.optional + 56
        self.checksum_at = self.optional + 64
        self.dll_characteristics_at = self.optional + 70
        self.security_at = self.optional + 96 + 8 * 4
        self.reloc_at = self.optional + 96 + 8 * 5
        self.debug_at = self.optional + 96 + 8 * 6
        self.table = self.optional + struct.unpack_from("<H", data, self.pe + 20)[0]
        self.section_alignment, self.file_alignment = struct.unpack_from("<II", data, self.optional + 32)
        self.size_of_headers = struct.unpack_from("<I", data, self.optional + 60)[0]

    def sections(self, data):
        """[(name, rva, virtual size, raw offset, raw size, characteristics)]"""
        out = []
        for i in range(struct.unpack_from("<H", data, self.count_at)[0]):
            o = self.table + 40 * i
            vsize, rva, rsize, raw = struct.unpack_from("<IIII", data, o + 8)
            out.append((bytes(data[o:o + 8]), rva, vsize, raw, rsize, struct.unpack_from("<I", data, o + 36)[0]))
        return out


IMAGE_DLLCHARACTERISTICS_NX_COMPAT = 0x0100


def pe_checksum(data, checksum_at):
    """The checksum of IMAGEHLP CheckSumMappedFile: a 16-bit one's-complement
    sum of the file with the checksum field as zero, plus the file size."""
    total = 0
    padded = bytes(data) + b"\0" * (len(data) % 2)
    for (word,) in struct.iter_unpack("<H", padded[:checksum_at] + b"\0\0\0\0" + padded[checksum_at + 4:]):
        total += word
    while total >> 16:
        total = (total & 0xFFFF) + (total >> 16)
    return total + len(data)


# The relocation table is read once, not once a call (hundreds a build): the
# HIGHLOW entries of the last tables read, by VA, and the table the last
# call left (the one read, with the entries this function turned to type 0).
_RELOC_READ = {}                # {table bytes: (array of VAs, array of offsets in the table)}, the last few
_RELOC_NOW = [None, None]       # [the table as the last call left it, its entry in _RELOC_READ]


def _reloc_entries(table):
    """(VAs, offsets in the table) of a base relocation table's HIGHLOW
    entries, sorted by VA; None for a table whose blocks do not end at its
    end (read entry by entry then)."""
    entries, o = [], 0
    while o < len(table):
        if o + 8 > len(table):
            return None
        page, block = struct.unpack_from("<II", table, o)
        if block < 8:
            break
        if o + block > len(table):
            return None
        for at in range(o + 8, o + block - 1, 2):
            e = struct.unpack_from("<H", table, at)[0]
            if e >> 12 == 3:
                entries.append((IMAGE_BASE + page + (e & 0xFFF), at))
        o += block
    entries.sort()
    return array.array("I", (va for va, _ in entries)), array.array("I", (at for _, at in entries))


def _reloc_candidates(data, start, end, ranges):
    """[(file offset, VA)] in the table's order of the entries that were
    HIGHLOW when the table was read and overlap a range; None when the table
    cannot be indexed."""
    table = data[start:end]
    if _RELOC_NOW[0] != table:
        key = bytes(table)
        if key not in _RELOC_READ:
            while len(_RELOC_READ) >= 4:
                del _RELOC_READ[next(iter(_RELOC_READ))]
            _RELOC_READ[key] = _reloc_entries(key)
        _RELOC_NOW[:] = bytearray(key), _RELOC_READ[key]
    if _RELOC_NOW[1] is None:
        return None
    vas, ats = _RELOC_NOW[1]
    # an entry's dword [va, va + 4) overlaps [lo, hi): lo - 4 < va < hi
    return sorted({(start + ats[i], vas[i]) for lo, hi in ranges
                   for i in range(bisect.bisect_right(vas, lo - 4), bisect.bisect_left(vas, hi))})


def neutralize_relocs(data, ranges):
    """Turn HIGHLOW base relocations that overlap a [lo, hi) VA range into
    type 0 (skip). Returns the VAs of the changed entries, in the table's
    order."""
    headers = Headers(data)
    rva, size = struct.unpack_from("<II", data, headers.reloc_at)
    base_off = None
    for _, srva, vsize, raw, rsize, _ in headers.sections(data):
        if srva <= rva < srva + max(vsize, rsize):
            base_off = rva - srva + raw
    if base_off is None:
        sys.exit("no .reloc section")
    ranges = list(ranges)
    candidates = _reloc_candidates(data, base_off, base_off + size, ranges)
    if candidates is None:
        candidates = _reloc_walk(data, base_off, base_off + size, ranges)
    changed = []
    for at, va in candidates:
        e = struct.unpack_from("<H", data, at)[0]
        if e >> 12 != 3:                                  # turned to type 0 by an earlier call
            continue
        # owned by the write the relocated dword is under
        if _BUILDING[0]:
            owner = next((w.owner for w in APPLIED if w.kind == "write" and w.va is not None
                          and w.va <= va < w.va + len(w.new)), None) or instance_of(va)
            _claim(owner, "relocation", va, at, struct.pack("<H", e & 0xFFF))
        struct.pack_into("<H", data, at, e & 0xFFF)
        if _RELOC_NOW[1] is not None:
            struct.pack_into("<H", _RELOC_NOW[0], at - base_off, e & 0xFFF)
        changed.append(va)
    return changed


def _reloc_walk(data, o, end, ranges):
    """[(file offset, VA)] of the HIGHLOW entries that overlap a range, the
    table read entry by entry (a table _reloc_entries does not take)."""
    found = []
    while o < end:
        page, block = struct.unpack_from("<II", data, o)
        if block < 8:
            break
        for i in range((block - 8) // 2):
            at = o + 8 + 2 * i
            e = struct.unpack_from("<H", data, at)[0]
            va = IMAGE_BASE + page + (e & 0xFFF)
            if e >> 12 == 3 and any(va + 4 > lo and va < hi for lo, hi in ranges):
                found.append((at, va))
        o += block
    return found


def split_code(code):
    sizes = [len(original) for _, original in HOOKS]
    return code[:-sum(sizes)], code[-sum(sizes):], sizes


def add_state_section(data, state_va):
    """Adds `.srpd`, the late join's zeroed, writable page at `state_va`,
    after `.srp`. It has no bytes in the file."""
    headers = Headers(data)
    sections = headers.sections(data)
    name, rva, vsize, _, _, _ = sections[-1]
    align = lambda value, to: (value + to - 1) // to * to
    slot = headers.table + 40 * len(sections)
    if slot + 40 > headers.size_of_headers or any(data[slot:slot + 40]):
        sys.exit("no free section table entry for the late join's state")
    state_rva = state_va - IMAGE_BASE
    if name != SECTION_NAME or state_rva != align(rva + vsize, headers.section_alignment):
        sys.exit("the late join's state does not follow the code")
    _claim(LATE_JOIN_STATE_NAME.rstrip(b"\0").decode(), "section header", None, slot, bytes(40))
    data[slot:slot + 40] = LATE_JOIN_STATE_NAME + struct.pack(
        "<IIIIIIHHI", LATE_JOIN_STATE_SIZE, state_rva, 0, 0, 0, 0, 0, 0, LATE_JOIN_STATE_CHARACTERISTICS)
    struct.pack_into("<H", data, headers.count_at, len(sections) + 1)
    struct.pack_into("<I", data, headers.size_of_image_at, state_rva + LATE_JOIN_STATE_SIZE)
    uninitialized_at = headers.optional + 12
    struct.pack_into("<I", data, uninitialized_at,
                     struct.unpack_from("<I", data, uninitialized_at)[0] + LATE_JOIN_STATE_SIZE)


def add_section(data, cave):
    """Appends the .srp section holding `cave` and moves the Authenticode
    blob behind it. Returns the new file contents."""
    headers = Headers(data)
    sections = headers.sections(data)
    _, last_rva, last_vsize, last_raw, last_rsize, _ = sections[-1]
    align = lambda value, to: (value + to - 1) // to * to
    slot = headers.table + 40 * len(sections)
    if slot + 40 > headers.size_of_headers or any(data[slot:slot + 40]):
        sys.exit("no free section table entry")
    if align(last_rva + last_vsize, headers.section_alignment) != SECTION_RVA \
            or struct.unpack_from("<I", data, headers.size_of_image_at)[0] != SECTION_RVA:
        sys.exit("the image does not end where the new section starts")
    raw = last_raw + last_rsize
    security_offset, security_size = struct.unpack_from("<II", data, headers.security_at)
    # The attribute certificate table is the only thing after the last
    # section, and its data directory holds a FILE offset: it must move with
    # the bytes, and stays the last thing in the file (8-byte aligned), as
    # the PE format asks. vostok::crypt::verify_sign reads it at every start.
    if security_offset != raw or security_offset + security_size != len(data) or raw % headers.file_alignment:
        sys.exit("unexpected layout after the last section")
    if struct.unpack_from("<I", data, security_offset)[0] > security_size:
        sys.exit("the certificate table entry is larger than the table")
    debug_rva, debug_size = struct.unpack_from("<II", data, headers.debug_at)
    # IMAGE_DEBUG_DIRECTORY.PointerToRawData is the other file offset in the
    # headers; it must point before the bytes that move.
    debug_at = next(debug_rva - rva + offset for _, rva, vsize, offset, rsize, _ in sections
                    if rva <= debug_rva < rva + rsize)
    for entry in range(debug_size // 28):
        if struct.unpack_from("<I", data, debug_at + 28 * entry + 24)[0] >= raw:
            sys.exit("debug data after the last section would move")
    raw_size = align(len(cave), headers.file_alignment)
    if (raw + raw_size) % 8:
        sys.exit("the certificate table would lose its 8-byte alignment")

    record_section(SECTION_NAME.rstrip(b"\0").decode(), raw, raw_size, slot)
    out = bytearray(data[:raw]) + cave + b"\xCC" * (raw_size - len(cave)) + data[raw:]
    out[slot:slot + 40] = SECTION_NAME + struct.pack(
        "<IIIIIIHHI", len(cave), SECTION_RVA, raw_size, raw, 0, 0, 0, 0, SECTION_CHARACTERISTICS)
    struct.pack_into("<H", out, headers.count_at, len(sections) + 1)
    struct.pack_into("<I", out, headers.size_of_image_at,
                     align(SECTION_RVA + len(cave), headers.section_alignment))
    struct.pack_into("<I", out, headers.size_of_code_at,
                     struct.unpack_from("<I", data, headers.size_of_code_at)[0] + raw_size)
    struct.pack_into("<I", out, headers.security_at, security_offset + raw_size)
    return out


def append_section(data, name, va, body, characteristics):
    """Appends a section of `body` at `va` (the next aligned RVA after the
    last section) whose file bytes follow the last file bytes, and moves the
    Authenticode blob behind them, as add_section does: a code section
    (IMAGE_SCN_CNT_CODE) padded with int3 and counted in SizeOfCode, a section
    of initialized data padded with zeros and counted in
    SizeOfInitializedData. Returns the new file contents."""
    headers = Headers(data)
    sections = headers.sections(data)
    _, last_rva, last_vsize, _, _, _ = sections[-1]
    align = lambda value, to: (value + to - 1) // to * to
    slot = headers.table + 40 * len(sections)
    if slot + 40 > headers.size_of_headers or any(data[slot:slot + 40]):
        sys.exit(f"no free section table entry for {name.rstrip(bytes(1)).decode()}")
    rva = va - IMAGE_BASE
    if rva != align(last_rva + last_vsize, headers.section_alignment) \
            or struct.unpack_from("<I", data, headers.size_of_image_at)[0] != rva:
        sys.exit(f"{name.rstrip(bytes(1)).decode()} does not follow the last section")
    raw = max(offset + size for _, _, _, offset, size, _ in sections)
    security_offset, security_size = struct.unpack_from("<II", data, headers.security_at)
    if security_offset != raw or security_offset + security_size != len(data) or raw % headers.file_alignment:
        sys.exit("unexpected layout after the last section's bytes")
    raw_size = align(len(body), headers.file_alignment)
    if (raw + raw_size) % 8:
        sys.exit("the certificate table would lose its 8-byte alignment")
    is_code = bool(characteristics & IMAGE_SCN_CNT_CODE)
    if is_code == bool(characteristics & IMAGE_SCN_CNT_INITIALIZED_DATA):
        sys.exit(f"{name.rstrip(bytes(1)).decode()}: a section is code or initialized data, one of the two")
    record_section(name.rstrip(b"\0").decode(), raw, raw_size, slot)
    out = bytearray(data[:raw]) + body + (b"\xCC" if is_code else b"\0") * (raw_size - len(body)) + data[raw:]
    out[slot:slot + 40] = name + struct.pack("<IIIIIIHHI", len(body), rva, raw_size, raw, 0, 0, 0, 0, characteristics)
    struct.pack_into("<H", out, headers.count_at, len(sections) + 1)
    struct.pack_into("<I", out, headers.size_of_image_at, align(rva + len(body), headers.section_alignment))
    counted_at = headers.size_of_code_at if is_code else headers.size_of_initialized_data_at
    struct.pack_into("<I", out, counted_at, struct.unpack_from("<I", data, counted_at)[0] + raw_size)
    struct.pack_into("<I", out, headers.security_at, security_offset + raw_size)
    return out


def build(*args, **kwargs):
    """build_image() with every write recorded by apply() (APPLIED, its
    owners and spans, overlaps refused); APPLIED, WRITES and BUILT_ARENA stay
    this build's after it returns."""
    WRITES.clear()
    APPLIED.clear()
    BUILT_ARENA[0] = None
    _BUILDING[0] = True
    try:
        return build_image(*args, **kwargs)
    finally:
        _BUILDING[0] = False


def build_image(original, mode, code=None, server=None, late_join=None, revision=None, required_patches=None,
                arena_blocks=None):
    """Returns (patched file, description). mode: "cert-only", "section" or
    "hash-mismatch"; code = the assembled .bin for that cave. An optional
    server embeds a default host:port in full builds only. late_join = the
    late-join code (late_join_026g.section.bin), in "section" builds only:
    with it the build is patch revision REVISION, without it
    REVISION_WITHOUT_LATE_JOIN; with it the game also checks no resources.db
    signature, mounts resources.db's patches (mount_patches_026g.section.bin),
    its sign-in says whether %TEMP%\\shell_32.dll exists
    (stale_dll_026g.section.bin), and its transparent effects scroll as in
    0.29 (forward_scroll_026g.section.bin), and the lobby's link starts the
    updater for a replay or a shooting range link alone (the arena's
    replay_link_026g.asm), and an
    upgrade taken off names the item it comes off
    (shared_upgrades_026g.section.bin).
    revision: what the build with the late join says instead of REVISION
    (a release's, REVISION to 255). It is the revision byte and nothing
    else: every patch above is chosen by the kind of build, never by its
    number.
    required_patches: the n of each resources.db.patch_<n> (1 to 255) the
    build with the late join requires at its start (patch 49; a release's
    offered patches); none when not given. It is the mount's bitmap and
    nothing else.
    arena_blocks: the blocks of `.srpx` instead of ARENA (the self-test's made-up
    arenas: ARENA's own reordered, or more blocks after them; ARENA's own hooks
    are made); () for none; the build with the late join only."""
    if hashlib.sha256(original).hexdigest() != EXE_SHA256:
        sys.exit("the source is not the original 0.26g survarium.exe (sha256 mismatch)")
    if server is not None:
        server = parse_server(server)
        if mode == "cert-only":
            sys.exit("embedding a server requires a full patch, not --cert-only")
    if late_join is not None:
        if mode != "section":
            sys.exit("the late join needs the default build: its code and its state are sections of their own")
        if len(late_join) <= LATE_JOIN_ASM_SIZE:
            sys.exit("the late-join code is the 4096 bytes of late_join_026g.asm and the C code after them")
    if revision is not None:
        if late_join is None:
            sys.exit(f"--revision is of the default build, with the late join (the others say "
                     f"{REVISION_WITHOUT_LATE_JOIN}, or nothing)")
        if type(revision) is not int or not REVISION <= revision <= 255:
            sys.exit(f"--revision={revision}: a revision from {REVISION} (REVISION, the last release's) to 255")
    if required_patches is not None:
        if late_join is None:
            sys.exit("--required-patches is of the default build, with the late join (the patches' mount)")
        required_patches = sorted(required_patches)
        if any(type(n) is not int or not 1 <= n <= MOUNT_MAX_PATCHES for n in required_patches) \
                or len(set(required_patches)) != len(required_patches):
            sys.exit(f"--required-patches: each patch once, a number from 1 to {MOUNT_MAX_PATCHES}: {required_patches}")
    if late_join is None:
        revision = REVISION_WITHOUT_LATE_JOIN
    elif revision is None:
        revision = REVISION
    if late_join is not None:
        stale_dll = open(stale_dll_bin(), "rb").read()
        mount_patches = open(mount_patches_bin(), "rb").read()
        state = late_join_state_va(late_join) + MOUNT_STATE_OFFSET
        if mount_patches[-4:] != struct.pack("<I", state):
            sys.exit(f"mount_patches_026g.section.bin keeps its state elsewhere: assemble it with -DSTATE={state:#x}")
        if mount_patches[MOUNTED_OFFSET:MOUNTED_OFFSET + 5] != bytes.fromhex("e800000000") \
                or mount_patches[MOUNT_ALL_OFFSET] != 0x60:
            sys.exit("mount_patches_026g.section.bin: its entries are not where patch_026g.py calls them")
        needed = len(mount_patches) - 4 - MOUNT_REQUIRED_SIZE
        if mount_patches[needed - len(MOUNT_UNREADABLE):needed] != MOUNT_UNREADABLE \
                or any(mount_patches[needed:needed + MOUNT_REQUIRED_SIZE]):
            sys.exit("mount_patches_026g.section.bin: no zeroed bitmap of the required patches after its "
                     "\"Cannot open\" text (patch 49)")
        mount_patches = mount_patches[:needed] + required_bitmap(required_patches or ()) + mount_patches[-4:]
        forward_scroll = open(forward_scroll_bin(), "rb").read()
        if forward_scroll[-4:] != struct.pack("<I", FORWARD_SCROLL_VA):
            sys.exit(f"forward_scroll_026g.section.bin was assembled for another address: -DCAVE={FORWARD_SCROLL_VA:#x}")
        # The first instruction of each entry: `test byte [esp+54h],10h`,
        # `test byte [esp+5Ch],40h`, `pushad`.
        if forward_scroll[FORWARD_SWITCH_OFFSET:FORWARD_SWITCH_OFFSET + 5] != bytes.fromhex("f644245410") \
                or forward_scroll[FORWARD_CONSTANTS_OFFSET:FORWARD_CONSTANTS_OFFSET + 5] != bytes.fromhex("f644245c40") \
                or forward_scroll[SCENE_SLOMO_OFFSET] != 0x60:
            sys.exit("forward_scroll_026g.section.bin: its entries are not where patch_026g.py jumps to them")
    data = bytearray(original)
    linked = None
    WRITES.clear()
    patch(data, *CERT)
    if mode == "cert-only":
        return data, "certificate check only"

    cave_va = CAVES[mode]
    cave, hooks, sizes = split_code(code)
    patch(data, *MUTEX)
    patch(data, *MEMORY_CHECK)
    patch(data, *HASH_INTERVAL)
    rewritten = [(HASH_INTERVAL_BYTE_VA, HASH_INTERVAL_BYTE_VA + 1),
                 (MEMORY_CHECK[0], MEMORY_CHECK[0] + 1)]
    for site in WORLD_BUFFER + WORLD_UNPACK:
        patch(data, *site)
        rewritten.append((site[0], site[0] + len(site[1])))
    patch(data, *revision_site(revision))
    rewritten.append((REVISION_VA, REVISION_VA + len(REVISION_ORIGINAL)))
    upload_size = len(cave)
    if server is not None:
        if upload_size != DEFAULT_SERVER_OFFSET:
            sys.exit("embedding a server requires the standard 420-byte snapshot cave")
        stub = open(default_server_bin(mode), "rb").read()
        # The checked-in stub ends with the relative jump to the original
        # server-option read; reject a stub assembled for the other placement.
        if len(stub) < 5 or stub[-5] != 0xE9 or \
                cave_va + upload_size + len(stub) + struct.unpack_from("<i", stub, len(stub) - 4)[0] != DEFAULT_SERVER_RETURN:
            sys.exit("the default-server stub has the wrong return target")
        target = cave_va + upload_size
        va, expected = DEFAULT_SERVER_HOOK
        hook = b"\xE9" + struct.pack("<i", target - va - 5) + b"\x90" * (len(expected) - 5)
        patch(data, va, expected, hook)
        rewritten.append((va, va + len(expected)))
        cave += stub + server.encode("ascii") + b"\0"
    for site in GATHER:
        patch(data, *site)
        rewritten.append((site[0], site[0] + len(site[1])))
    patch(data, *MOUNT_NO_ROOT)
    rewritten.append((MOUNT_NO_ROOT[0], MOUNT_NO_ROOT[0] + len(MOUNT_NO_ROOT[1])))
    # Not in `rewritten`: the relocation of this address must stay active.
    patch(data, *JOURNAL_DEFAULT)
    # Every build: the hud gets its player's name, which patch 14's default
    # had withheld (patch 43; no relocation under the two bytes).
    patch(data, *TAB_SELF)
    rewritten.append((TAB_SELF[0], TAB_SELF[0] + len(TAB_SELF[1])))
    # Every build: a weapon shown while aimed adds its body (patch 91).
    patch(data, *WEAPON_SHOW)
    rewritten.append((WEAPON_SHOW[0], WEAPON_SHOW[0] + len(WEAPON_SHOW[1])))
    # Every build: `stage.focus` reads null for a focused object without its
    # ActionScript object (patch 52; no relocation under the 46 bytes).
    patch(data, *STAGE_FOCUS)
    for va, expected, new in KNOWLEDGE_BASE:
        patch_section_value(data, va, expected, new)
    rewritten.extend((va, va + len(expected)) for va, expected, _ in KNOWLEDGE_BASE[1:])
    rewritten.append((STAGE_FOCUS[0], STAGE_FOCUS[0] + len(STAGE_FOCUS[1])))
    if mode == "hash-mismatch":
        if len(cave) > HASH_MISMATCH_SIZE:
            sys.exit(f"the cave code is {len(cave)} bytes; {HASH_MISMATCH_SIZE} fit")
        at = file_offset(HASH_MISMATCH_VA)
        if hashlib.sha256(data[at:at + HASH_MISMATCH_REGION]).hexdigest() != HASH_MISMATCH_SHA256:
            sys.exit(f"{HASH_MISMATCH_VA:#x}: on_hash_mismatch is not the original")
        apply(data, at, HASH_MISMATCH_VA, bytes(data[at:at + HASH_MISMATCH_REGION]),
              cave + b"\xCC" * (HASH_MISMATCH_REGION - len(cave)), owner="HASH_MISMATCH")
        rewritten.append((HASH_MISMATCH_VA, HASH_MISMATCH_VA + HASH_MISMATCH_REGION))
        where = "over on_hash_mismatch"
    else:
        if len(cave) > LATE_JOIN_OFFSET:
            sys.exit(f"the cave code is {len(cave)} bytes; one page fits")
        where = f"in the new section .srp at {SECTION_VA:#x}"

    pos = 0
    for (va, original_bytes), size in zip(HOOKS, sizes):
        hook = hooks[pos:pos + size]
        pos += size
        if hook[0] != 0xE9 or set(hook[5:]) != {0x90}:
            sys.exit(f"{va:#x}: the hook is not jmp + nops: {hook.hex()}")
        target_va = va + 5 + struct.unpack_from("<i", hook, 1)[0]
        if not cave_va <= target_va < cave_va + len(cave):
            sys.exit(f"{va:#x}: the hook jumps to {target_va:#x}, outside the cave "
                     f"(was the .bin assembled with -DCAVE={cave_va:#x}?)")
        if late_join is not None and va == LATE_JOIN_READY_VA:
            # The late join's ready_hook first; it jumps on to `target_va`.
            if target_va != SECTION_VA:
                sys.exit(f"{va:#x}: the late join expects the upload's ready hook at the cave's start")
            hook = late_join_hook(va, original_bytes, LATE_JOIN_READY_OFFSET, 0xE9)
        patch(data, va, original_bytes, hook)
        rewritten.append((va, va + size))
    rewritten += [(CERT[0], CERT[0] + len(CERT[1])), (MUTEX[0], MUTEX[0] + len(MUTEX[1]))]
    relocs = neutralize_relocs(data, rewritten)
    if late_join is not None:
        sites = []
        for va, expected, new in LATE_JOIN_PATCHES:
            patch(data, va, expected, new)
            sites.append((va, va + len(expected)))
        for va, expected, offset, opcode in LATE_JOIN_HOOKS:
            patch(data, va, expected, late_join_hook(va, expected, offset, opcode))
            sites.append((va, va + len(expected)))
        patch(data, *RUN_UNFOCUSED)
        sites.append((RUN_UNFOCUSED_VA, RUN_UNFOCUSED_VA + len(RUN_UNFOCUSED[1])))
        patch(data, *PREGAME_PROGRESS)
        sites.append((PREGAME_PROGRESS_VA, PREGAME_PROGRESS_VA + len(PREGAME_PROGRESS[1])))
        patch(data, *TDM_DEATHS)
        sites.append((TDM_DEATHS[0], TDM_DEATHS[0] + len(TDM_DEATHS[1])))
        patch(data, *BAKED_TEXTURE_MISSING)
        sites.append((BAKED_TEXTURE_MISSING[0], BAKED_TEXTURE_MISSING[0] + len(BAKED_TEXTURE_MISSING[1])))
        patch(data, *AI_ARENA)
        sites.append((AI_ARENA_VA, AI_ARENA_VA + len(AI_ARENA[1])))
        patch(data, *ENGINE_ARENA)
        sites.append((ENGINE_ARENA[0], ENGINE_ARENA[0] + len(ENGINE_ARENA[1])))
        for site in MEMORY_DEFAULTS + ARENA_DEFAULTS + MT_ARENA:
            patch(data, *site)
            sites.append((site[0], site[0] + len(site[1])))
        for site in SOUND_POOLS + ITEM_CONFIG_ARENAS + VERTEX_POOL + UPLOAD_LIMIT_LOG + NEW_PROPAGATOR_ELAPSED \
                + LOG_CAUSES:
            patch(data, *site)
            sites.append((site[0], site[0] + len(site[1])))
        for end in LOG_LINE_ENDS:
            patch_section_value(data, *end)
        patch(data, *SPOT_COOLDOWN)
        sites.append((SPOT_COOLDOWN[0], SPOT_COOLDOWN[0] + len(SPOT_COOLDOWN[1])))
        for site in FALL_GRAVITY:
            patch(data, *site)
            sites.append((site[0], site[0] + len(site[1])))
        patch(data, *STEP_PARTS)
        sites.append((STEP_PARTS[0], STEP_PARTS[0] + len(STEP_PARTS[1])))
        patch(data, *PIERCE_DISTANCE)
        sites.append((PIERCE_DISTANCE[0], PIERCE_DISTANCE[0] + len(PIERCE_DISTANCE[1])))
        patch(data, *PIERCE_WALLS)
        sites.append((PIERCE_WALLS[0], PIERCE_WALLS[0] + len(PIERCE_WALLS[1])))
        # An address of .rdata for another: its relocation stays.
        patch(data, *GRENADE_CCD)
        for site in MOUSE_BUTTONS:
            patch(data, *site)
            sites.append((site[0], site[0] + len(site[1])))
        # A jump table's address for another: its relocation stays.
        patch(data, *KICK_TO_LOBBY)
        for site in ARTEFACTS_SIZES + RATTLE_SIZES:
            patch(data, *site)
            sites.append((site[0], site[0] + len(site[1])))
        patch(data, *REPLAY_REATTACH_THUNK)
        sites.append((REPLAY_REATTACH_THUNK[0], REPLAY_REATTACH_THUNK[0] + len(REPLAY_REATTACH_THUNK[1])))
        # An address: its relocation stays.
        patch_section_value(data, *REPLAY_REATTACH_SLOT)
        for site in (SOUND_QUEUE_CAVE_SITE, SOUND_QUEUE_HOOK):
            patch(data, *site)
            sites.append((site[0], site[0] + len(site[1])))
        patch(data, *REMOVE_MODEL)
        # The one address in what is replaced: the loader must not add to it.
        if neutralize_relocs(data, [(REMOVE_MODEL_VA, REMOVE_MODEL_VA + len(REMOVE_MODEL[1]))]) != [REMOVE_MODEL_VA + 2]:
            sys.exit("the base relocation of scene::remove_model's branch is not where it was read")
        # None of these instructions holds an address: a relocation under
        # one would mean another exe than the one they were read in.
        if neutralize_relocs(data, sites):
            sys.exit("a base relocation under a late-join site")
        patch_value(data, *CLOCK_FACTOR_PATCH)
        # A number, not an address.
        if neutralize_relocs(data, [(CLOCK_FACTOR_VA, CLOCK_FACTOR_VA + 4)]):
            sys.exit("a base relocation under time_floating_factor's value")
        for va, expected, new in FOV_PATCHES:
            patch(data, va, expected, new)
        # The least's one replaced address must not be added to.
        va, expected, _ = FOV_MINIMUM
        if neutralize_relocs(data, [(va, va + len(expected))]) != [FOV_MINIMUM_RELOC]:
            sys.exit(f"{va:#x}: the base relocation under uro_fov's least is not where it was read")
        if FOV_LOD_STATE_OFFSET < TAB_LIST_STATE_OFFSET + TAB_LIST_STATE_SIZE \
                or FOV_LOD_STATE_OFFSET + FOV_LOD_STATE_SIZE > LATE_JOIN_STATE_SIZE:
            sys.exit("the FOV LOD scale does not fit after the scoreboard's state")
        k_address = struct.pack("<I", late_join_state_va(late_join) + FOV_LOD_STATE_OFFSET)
        patch(data, *SCREEN_EXTENT)
        va, expected, _ = SCREEN_FACTOR_PHASES
        patch(data, *SCREEN_FACTOR_PHASES)
        if neutralize_relocs(data, [(va, va + len(expected))]):
            sys.exit("a base relocation under calculate_screen_factors' loop")
        for va, expected, offset, opcode in FOV_LOD_HOOKS:
            stub = late_join[offset:offset + 32]
            if stub[:len(expected)] != expected or stub.count(k_address) != 2:
                sys.exit(f"the late join's code at {offset} is not patch 40's scale "
                         f"(its k at {late_join_state_va(late_join) + FOV_LOD_STATE_OFFSET:#x})")
            patch(data, va, expected, late_join_hook(va, expected, offset, opcode))
        if sorted(neutralize_relocs(data, [(va, va + len(expected)) for va, expected, _, _ in FOV_LOD_HOOKS])) \
                != FOV_LOD_RELOCS:
            sys.exit("the base relocations under the FOV LOD sites are not where they were read")
        seek_clear = open(seek_clear_bin(), "rb").read()
        if SEEK_CLEAR_OFFSET + len(seek_clear) > LATE_JOIN_OFFSET:
            sys.exit("the seek code does not fit before the late join")
        va, expected, offset, opcode = SEEK_CLEAR_HOOK
        patch(data, va, expected, hook_bytes(SEEK_CLEAR_VA, va, expected, offset, opcode))
        if neutralize_relocs(data, [(va, va + len(expected))]):
            sys.exit("a base relocation under the seek's hook")
        patch(data, *DB_SIGNATURE)
        if neutralize_relocs(data, [(DB_SIGNATURE_VA, DB_SIGNATURE_VA + len(DB_SIGNATURE[1]))]):
            sys.exit("a base relocation under verify_sign's call")
        patch(data, *STALE_DLL)
        if neutralize_relocs(data, [(STALE_DLL_VA, STALE_DLL_VA + len(STALE_DLL[1]))]):
            sys.exit("a base relocation under the version field's last two writes")
        kit_change = open(kit_change_bin(), "rb").read()
        if STALE_DLL_OFFSET + len(stale_dll) > KIT_CHANGE_OFFSET \
                or KIT_CHANGE_OFFSET + len(kit_change) > LATE_JOIN_OFFSET:
            sys.exit("the shell_32.dll check and the kit change do not fit before the late join")
        # The first instruction of each entry: `pushad`, `cmp dword
        # [esi+1F1C60h],3`, `call 0x23A1A0`, `cmp byte [ebp+33Ch],0`.
        view, alive, update = (offset for _, _, offset, _ in KIT_CHANGE_HOOKS[1:])
        to_ui = b"\xE8" + struct.pack("<i", 0x23A1A0 - (KIT_CHANGE_VA + alive) - 5)
        if kit_change[0] != 0x60 \
                or kit_change[view:view + 7] != bytes.fromhex("83be601c1f0003") \
                or kit_change[alive:alive + 5] != to_ui \
                or kit_change[update:update + 7] != bytes.fromhex("80bd3c03000000"):
            sys.exit(f"kit_change_026g.section.bin: its entries are not where patch_026g.py jumps to them "
                     f"(assembled with -DCAVE={KIT_CHANGE_VA:#x}?)")
        for va, expected, offset, opcode in KIT_CHANGE_HOOKS:
            patch(data, va, expected, hook_bytes(KIT_CHANGE_VA, va, expected, offset, opcode))
            if neutralize_relocs(data, [(va, va + len(expected))]):
                sys.exit(f"{va:#x}: a base relocation under a hook of the kit change")
        patch(data, *KIT_PICK)
        if neutralize_relocs(data, [(KIT_PICK[0], KIT_PICK[0] + len(KIT_PICK[1]))]):
            sys.exit("a base relocation under the hiding of the kits after a pick")
        warmup_look = open(warmup_look_bin(), "rb").read()
        warmup_limits = open(warmup_limits_bin(), "rb").read()
        # warmup_look begins `cmp byte [ecx+2E3h],0` and keeps its state where
        # the late join's page has room for it; it calls warmup_limits'
        # drag_end, which begins `mov ecx,[ebx]`; warmup_limits begins
        # `movd eax,xmm0`.
        if warmup_look[:7] != bytes.fromhex("80b9e302000000") \
                or warmup_look_state(warmup_look) != late_join_state_va(late_join) + WARMUP_LOOK_STATE_OFFSET \
                or warmup_look_calls(warmup_look) != [WARMUP_LIMITS_VA + WARMUP_DRAG_END_OFFSET] \
                or warmup_limits[WARMUP_DRAG_END_OFFSET:WARMUP_DRAG_END_OFFSET + 2] != bytes.fromhex("8b0b") \
                or warmup_limits[WARMUP_LIMITS_ENTRY_OFFSET:WARMUP_LIMITS_ENTRY_OFFSET + 4] != bytes.fromhex("660f7ec0"):
            sys.exit(f"warmup_look_026g.section.bin or warmup_limits_026g.section.bin: their entries or the state "
                     f"are not where patch_026g.py puts them (assembled with -DCAVE={WARMUP_LOOK_VA:#x} "
                     f"-DSTATE={late_join_state_va(late_join) + WARMUP_LOOK_STATE_OFFSET:#x} "
                     f"-DLIMITS={WARMUP_LIMITS_VA:#x} and -DCAVE={WARMUP_LIMITS_VA:#x}?)")
        if WEAPON_PREVIEW_STATE_OFFSET + WEAPON_PREVIEW_STATE_SIZE > WARMUP_LOOK_STATE_OFFSET \
                or WARMUP_LOOK_STATE_OFFSET + WARMUP_LOOK_STATE_SIZE > LATE_JOIN_STATE_SIZE:
            sys.exit("the warmup look's state is not between the weapon preview's and the page's end")
        warmup_keys = open(warmup_keys_bin(), "rb").read()
        # warmup_keys begins `mov eax,[esp+8]` and ends with the ten bytes it
        # replaced and the jump back.
        tail = WARMUP_KEYS_HOOK[1] + b"\xE9" + struct.pack(
            "<i", WARMUP_KEYS_HOOK[0] + len(WARMUP_KEYS_HOOK[1]) - (WARMUP_KEYS_VA + len(warmup_keys)))
        if warmup_keys[:4] != bytes.fromhex("8b442408") or not warmup_keys.endswith(tail) \
                or warmup_keys_state(warmup_keys) != late_join_state_va(late_join) + WARMUP_KEYS_STATE_OFFSET:
            sys.exit(f"warmup_keys_026g.section.bin: its entry, its end or its state are not where patch_026g.py "
                     f"puts them (assembled with -DCAVE={WARMUP_KEYS_VA:#x} "
                     f"-DSTATE={late_join_state_va(late_join) + WARMUP_KEYS_STATE_OFFSET:#x}?)")
        if WARMUP_LOOK_STATE_OFFSET + WARMUP_LOOK_STATE_SIZE > WARMUP_KEYS_STATE_OFFSET \
                or WARMUP_KEYS_STATE_OFFSET + WARMUP_KEYS_STATE_SIZE > LATE_JOIN_STATE_SIZE:
            sys.exit("the warmup keys' state is not between the warmup look's and the page's end")
        # Patch 46: the mouse move's jump goes to death_look, which goes on
        # to warmup_look; update_camera's call of the view's update calls
        # death_view.
        death_camera = open(death_camera_bin(), "rb").read()
        death_va = death_camera_va(late_join)
        death_state = late_join_state_va(late_join) + DEATH_CAMERA_STATE_OFFSET
        look_state = late_join_state_va(late_join) + WARMUP_LOOK_STATE_OFFSET
        if death_camera[DEATH_LOOK_OFFSET:DEATH_LOOK_OFFSET + 7] != bytes.fromhex("80b9e302000000") \
                or death_camera[DEATH_VIEW_OFFSET:DEATH_VIEW_OFFSET + 4] != bytes.fromhex("8b442404") \
                or death_camera_exits(death_camera, death_va, DEATH_CAMERA_EXITS) != DEATH_CAMERA_EXITS_EXPECTED \
                or death_camera.count(b"\xBB" + struct.pack("<I", look_state)) != 1 \
                or not death_camera.count(struct.pack("<I", death_state)) \
                or not death_camera.count(struct.pack("<I", death_state + 4)):
            sys.exit(f"death_camera_026g.section.bin: its entries, its exits or its states are not where "
                     f"patch_026g.py puts them (assembled with -DCAVE={death_va:#x} -DSTATE={death_state:#x} "
                     f"-DLOOK={WARMUP_LOOK_VA:#x} -DLOOK_STATE={look_state:#x} "
                     f"-DDRAG_END={WARMUP_LIMITS_VA + WARMUP_DRAG_END_OFFSET:#x}?)")
        look_original = warmup_look[WARMUP_LOOK_ORIGINAL:WARMUP_LOOK_ORIGINAL + 15]
        back = WARMUP_LOOK_HOOK[0] + len(WARMUP_LOOK_HOOK[1])
        # push ebx / push esi / mov esi,ecx (NASM's 89 CE for the hook's 8B F1) / mov ecx,[esi+4B70h]
        if look_original[:10] != bytes.fromhex("535689ce8b8e704b0000") or look_original[10] != 0xE9 \
                or (WARMUP_LOOK_VA + WARMUP_LOOK_ORIGINAL + 15 + struct.unpack_from("<i", look_original, 11)[0]) & 0xFFFFFFFF != back \
                or death_camera.count(b"\x0f\x85" + struct.pack(
                    "<i", WARMUP_LOOK_VA + WARMUP_LOOK_ORIGINAL - (death_va + death_camera.index(b"\x0f\x85") + 6))) != 1:
            sys.exit("death_camera_026g.section.bin: its way to the original while the main menu is shown is not "
                     f"warmup_look's .original (+{WARMUP_LOOK_ORIGINAL:#x}: the original's start, then {back:#x})")
        if FOV_LOD_STATE_OFFSET + FOV_LOD_STATE_SIZE > DEATH_CAMERA_STATE_OFFSET \
                or DEATH_CAMERA_STATE_OFFSET + DEATH_CAMERA_STATE_SIZE > LATE_JOIN_STATE_SIZE:
            sys.exit("the death camera's state is not between the FOV LOD scale's and the page's end")
        for (va, expected, offset, opcode), base in ((WARMUP_LOOK_HOOK, death_va + DEATH_LOOK_OFFSET),
                                                     (WARMUP_LIMITS_HOOK, WARMUP_LIMITS_VA),
                                                     (WARMUP_KEYS_HOOK, WARMUP_KEYS_VA),
                                                     (DEATH_VIEW_HOOK, death_va)):
            patch(data, va, expected, hook_bytes(base, va, expected, offset, opcode))
            if neutralize_relocs(data, [(va, va + len(expected))]):
                sys.exit(f"{va:#x}: a base relocation under a hook of the warmup or the death camera")
        read_order = open(read_order_bin(), "rb").read()
        at = file_offset(READ_ORDER_VA)
        if len(read_order) != READ_ORDER_SIZE:
            sys.exit(f"read_order_026g.bin is {len(read_order)} bytes, not {READ_ORDER_SIZE:#x}")
        if hashlib.sha256(data[at:at + READ_ORDER_SIZE]).hexdigest() != READ_ORDER_SHA256:
            sys.exit(f"{READ_ORDER_VA:#x}: hdd_manager_sorting_predicate is not the original")
        apply(data, at, READ_ORDER_VA, bytes(data[at:at + READ_ORDER_SIZE]), read_order, owner="READ_ORDER")
        if neutralize_relocs(data, [(READ_ORDER_VA, READ_ORDER_VA + READ_ORDER_SIZE)]):
            sys.exit("a base relocation under hdd_manager_sorting_predicate")
        weapon_preview = open(weapon_preview_bin(), "rb").read()
        if LATE_JOIN_OFFSET + len(late_join) > WEAPON_PREVIEW_OFFSET \
                or WEAPON_PREVIEW_VA + len(weapon_preview) > late_join_state_va(late_join):
            sys.exit("the late join and the weapon preview do not fit before the late join's state page")
        if MOUNT_STATE_OFFSET + MOUNT_STATE_SIZE > WEAPON_PREVIEW_STATE_OFFSET \
                or WEAPON_PREVIEW_STATE_OFFSET + WEAPON_PREVIEW_STATE_SIZE > LATE_JOIN_STATE_SIZE:
            sys.exit("the weapon preview's state is not between the patches' mount's and the page's end")
        if weapon_preview_state(weapon_preview) != late_join_state_va(late_join) + WEAPON_PREVIEW_STATE_OFFSET \
                or any(weapon_preview[offset] != first for (_, _, offset, _), first
                       in zip(WEAPON_PREVIEW_HOOKS, (0x60, 0x60, 0x50, 0x50, 0x50, 0x50))):
            sys.exit(f"weapon_preview_026g.section.bin: its entries or its state are not where patch_026g.py "
                     f"puts them (assembled with -DCAVE={WEAPON_PREVIEW_VA:#x} "
                     f"-DSTATE={late_join_state_va(late_join) + WEAPON_PREVIEW_STATE_OFFSET:#x}?)")
        stash_va = weapon_camo_va(late_join) + WEAPON_STASH_OFFSET
        upgrade_preview_va = weapon_camo_va(late_join) + UPGRADE_PREVIEW_OFFSET
        if any(weapon_preview[at] != 0xE8
               or WEAPON_PREVIEW_VA + at + 5 + struct.unpack_from("<i", weapon_preview, at + 1)[0]
               != upgrade_preview_va + UPGRADE_PREVIEW_FIND for at in WEAPON_PREVIEW_FIND_CALLS):
            sys.exit(f"weapon_preview_026g.section.bin does not call upgrade_preview_026g.asm "
                     f"(-DFIND={upgrade_preview_va + UPGRADE_PREVIEW_FIND:#x}?)")
        for va, expected, offset, opcode in WEAPON_PREVIEW_HOOKS:
            if va in WEAPON_STASH_ENTRIES:              # through the stash's entry, which goes on to patch 32's
                patch(data, va, expected, hook_bytes(stash_va, va, expected, WEAPON_STASH_ENTRIES[va][0], opcode))
            else:
                patch(data, va, expected, hook_bytes(WEAPON_PREVIEW_VA, va, expected, offset, opcode))
        if sorted(neutralize_relocs(data, [(va, va + len(expected)) for va, expected, _, _ in WEAPON_PREVIEW_HOOKS])) \
                != WEAPON_PREVIEW_RELOCS:
            sys.exit("the base relocations under the weapon preview's sites are not where they were read")
        weapon_draw = open(weapon_draw_bin(), "rb").read()
        if FORWARD_SCROLL_OFFSET + len(forward_scroll) > WEAPON_DRAW_OFFSET \
                or WEAPON_DRAW_OFFSET + len(weapon_draw) > WARMUP_LOOK_OFFSET \
                or WARMUP_LOOK_OFFSET + len(warmup_look) > STALE_DLL_OFFSET:
            sys.exit("the weapon preview's draw and the warmup look do not fit between the forward effect's "
                     "scrolling and the shell_32.dll check")
        if weapon_draw_state(weapon_draw) != late_join_state_va(late_join) + WEAPON_PREVIEW_STATE_OFFSET \
                or weapon_draw[0] != 0x50:
            sys.exit(f"weapon_draw_026g.section.bin: its entry or its state is not where patch_026g.py puts "
                     f"them (assembled with -DCAVE={WEAPON_DRAW_VA:#x} "
                     f"-DSTATE={late_join_state_va(late_join) + WEAPON_PREVIEW_STATE_OFFSET:#x}?)")
        va, expected, offset, opcode = WEAPON_DRAW_HOOK
        patch(data, va, expected, hook_bytes(WEAPON_DRAW_VA, va, expected, offset, opcode))
        if neutralize_relocs(data, [(va, va + len(expected))]):
            sys.exit("a base relocation under the weapon preview's draw site")
        if WARMUP_KEYS_OFFSET + len(warmup_keys) > SEEK_CLEAR_OFFSET:
            sys.exit("the warmup keys and the seek code do not fit")
        if late_join[TAB_ROW_OFFSET:TAB_ROW_OFFSET + len(TAB_ROW_START)] != TAB_ROW_START \
                or late_join[TAB_SHOWN_OFFSET:TAB_SHOWN_OFFSET + len(TAB_SHOWN_START)] != TAB_SHOWN_START:
            sys.exit("late_join_026g.section.bin: the scoreboard's entries (tab_row, tab_shown) or its state are "
                     "not where patch_026g.py puts them")
        if WARMUP_KEYS_STATE_OFFSET + WARMUP_KEYS_STATE_SIZE > TAB_LIST_STATE_OFFSET \
                or TAB_LIST_STATE_OFFSET + TAB_LIST_STATE_SIZE > LATE_JOIN_STATE_SIZE:
            sys.exit("the scoreboard's state is not between the warmup keys' and the page's end")
        sites = []
        for va, expected, offset, opcode in TAB_LIST_HOOKS:
            patch(data, va, expected, late_join_hook(va, expected, offset, opcode))
            sites.append((va, va + len(expected)))
        patch(data, *TAB_LIST_LOOP)
        sites.append((TAB_LIST_LOOP_VA, TAB_LIST_LOOP_VA + len(TAB_LIST_LOOP[1])))
        if neutralize_relocs(data, sites):
            sys.exit("a base relocation under a site of the scoreboard's rows")
        for site in (MOUNT_QUERY, MOUNTED):
            patch(data, *site)
            if neutralize_relocs(data, [(site[0], site[0] + len(site[1]))]):
                sys.exit(f"{site[0]:#x}: a base relocation under a hook of the patches' mount")
        for va, expected, offset, opcode in FORWARD_SCROLL_HOOKS:
            patch(data, va, expected, hook_bytes(FORWARD_SCROLL_VA, va, expected, offset, opcode))
            if neutralize_relocs(data, [(va, va + len(expected))]):
                sys.exit(f"{va:#x}: a base relocation under a hook of the forward effect's scrolling")
        if SEEK_CLEAR_OFFSET + len(seek_clear) > WARMUP_LIMITS_OFFSET \
                or WARMUP_LIMITS_OFFSET + len(warmup_limits) > FORWARD_SCROLL_OFFSET \
                or FORWARD_SCROLL_OFFSET + len(forward_scroll) > STALE_DLL_OFFSET \
                or STALE_DLL_OFFSET + len(stale_dll) > LATE_JOIN_OFFSET:
            sys.exit("the seek code, the warmup camera's limits, the forward effect's scrolling and the "
                     "shell_32.dll check do not fit before the late join")
        if len(cave) > MOUNT_PATCHES_OFFSET or MOUNT_PATCHES_OFFSET + len(mount_patches) > SHARED_UPGRADES_OFFSET:
            sys.exit("the upload code (and the default server) and the patches' mount do not fit before the "
                     "shared upgrades' code")
        if MOUNT_STATE_OFFSET + MOUNT_STATE_SIZE > LATE_JOIN_STATE_SIZE:
            sys.exit("the patches' mount keeps more state than the late join's page has")
        shared_upgrades = open(shared_upgrades_bin(), "rb").read()
        if MOUNT_PATCHES_OFFSET + len(mount_patches) > SHARED_UPGRADES_OFFSET \
                or SHARED_UPGRADES_OFFSET + len(shared_upgrades) > SPOT_OFFSET:
            sys.exit("the patches' mount, the shared upgrades' code and the spot code do not fit")
        if any(shared_upgrades[at:at + len(first)] != first for at, first in SHARED_UPGRADES_ENTRIES.items()):
            sys.exit("shared_upgrades_026g.section.bin: its entries are not where patch_026g.py calls them")
        for va, expected, offset, opcode in SHARED_UPGRADES_HOOKS:
            patch(data, va, expected, hook_bytes(SHARED_UPGRADES_VA, va, expected, offset, opcode))
            if neutralize_relocs(data, [(va, va + len(expected))]):
                sys.exit(f"{va:#x}: a base relocation under a hook of the shared upgrades")
        weapon_camo = open(weapon_camo_bin(), "rb").read()
        camo_va = weapon_camo_va(late_join)
        bake_name_at = len(weapon_camo) - 4
        if not weapon_camo.startswith(WEAPON_CAMO_ENTRY) or weapon_camo[bake_name_at:] != bytes(4) \
                or b"\xFF\x15" + struct.pack("<I", camo_va + bake_name_at) not in weapon_camo:
            sys.exit(f"weapon_camo_026g.section.bin: its entry is not where patch_026g.py calls it, its last dword "
                     f"is not the bake_name its code calls through, or it was assembled for another address "
                     f"(-DCAVE={camo_va:#x})")
        weapon_stash = open(weapon_stash_bin(), "rb").read()
        if len(weapon_camo) > WEAPON_STASH_OFFSET or WEAPON_STASH_OFFSET + len(weapon_stash) > 0x1000:
            sys.exit("the weapon camouflage's code and the weapon stash's do not fit in .srpw's page")
        if weapon_preview_state(weapon_stash, camo_va + WEAPON_STASH_OFFSET) \
                != late_join_state_va(late_join) + WEAPON_PREVIEW_STATE_OFFSET:
            sys.exit(f"weapon_stash_026g.section.bin: assembled for another state "
                     f"(-DSTATE={late_join_state_va(late_join) + WEAPON_PREVIEW_STATE_OFFSET:#x}?)")
        stash_va = camo_va + WEAPON_STASH_OFFSET
        entries = {va: (entry, preview) for va, (entry, preview) in WEAPON_STASH_ENTRIES.items()}
        jumps = [WEAPON_PREVIEW_VA + preview for _, preview in sorted(entries.values())]
        tails = sorted({stash_va + at + 5 + struct.unpack_from("<i", weapon_stash, at + 1)[0]
                        for at in range(len(weapon_stash) - 4) if weapon_stash[at] == 0xE9}
                       & {WEAPON_PREVIEW_VA + preview for _, preview in entries.values()})
        if any(weapon_stash[entry] != 0xE9 for entry, _ in entries.values()) or tails != sorted(jumps) \
                or weapon_stash[WEAPON_STASH_FIND] != 0xE8:
            sys.exit(f"weapon_stash_026g.section.bin: its entries are not where patch_026g.py puts them, or it "
                     f"does not go on to patch 32's (-DPREVIEW={WEAPON_PREVIEW_VA:#x}?)")
        weapon_table = open(weapon_table_bin(), "rb").read()
        table_va = camo_va + WEAPON_TABLE_OFFSET
        table_state = late_join_state_va(late_join) + WEAPON_TABLE_STATE_OFFSET
        preview_state = late_join_state_va(late_join) + WEAPON_PREVIEW_STATE_OFFSET
        if WEAPON_STASH_OFFSET + len(weapon_stash) > WEAPON_TABLE_OFFSET \
                or WEAPON_TABLE_OFFSET + len(weapon_table) > WEAPON_DECALS_OFFSET:
            sys.exit("the weapon stash's code and the weapon table's do not fit before the weapon decals'")
        if DEATH_CAMERA_STATE_OFFSET + DEATH_CAMERA_STATE_SIZE > WEAPON_TABLE_STATE_OFFSET \
                or WEAPON_TABLE_STATE_OFFSET + WEAPON_TABLE_STATE_SIZE > LATE_JOIN_STATE_SIZE:
            sys.exit("the weapon table's state is not between the others' and the page's end")
        # Its state routine as patch 32's; its one read of patch 32's mode is
        # `cmp byte [edi+PREVIEW-STATE],0` (edi = its state).
        if weapon_preview_state(weapon_table, table_va) != table_state \
                or weapon_table.count(b"\x80\xBF" + struct.pack("<i", preview_state - table_state) + b"\x00") != 1 \
                or any(weapon_table[at] != 0xE9 for at in WEAPON_TABLE_ENTRIES):
            sys.exit(f"weapon_table_026g.section.bin: its entries or its state are not where patch_026g.py puts "
                     f"them (assembled with -DCAVE={table_va:#x} -DSTATE={table_state:#x} "
                     f"-DPREVIEW={preview_state:#x}?)")
        if any(weapon_preview[at] != 0xE9
               or WEAPON_PREVIEW_VA + at + 5 + struct.unpack_from("<i", weapon_preview, at + 1)[0] != table_va
               for at in WEAPON_PREVIEW_CAMERA_JUMPS):
            sys.exit(f"weapon_preview_026g.section.bin does not jump to weapon_table_026g.asm (-DCAMERA={table_va:#x}?)")
        weapon_decals = open(weapon_decals_bin(), "rb").read()
        decals_va = camo_va + WEAPON_DECALS_OFFSET
        decals_calls = {decals_va + entry: 0 for entry in WEAPON_CAMO_DECALS_CALLS}
        for at in range(len(weapon_camo) - 4):
            target = camo_va + at + 5 + struct.unpack_from("<i", weapon_camo, at + 1)[0]
            if weapon_camo[at] == 0xE8 and target in decals_calls:
                decals_calls[target] += 1
        if WEAPON_TABLE_OFFSET + len(weapon_table) > WEAPON_DECALS_OFFSET \
                or WEAPON_DECALS_OFFSET + len(weapon_decals) > 0x2000:
            sys.exit("the weapon table's code and the weapon decals' do not fit before the upgrade preview's page")
        press_state = late_join_state_va(late_join) + WEAPON_DECALS_STATE_OFFSET
        if WEAPON_TABLE_STATE_OFFSET + WEAPON_TABLE_STATE_SIZE > WEAPON_DECALS_STATE_OFFSET \
                or WEAPON_DECALS_STATE_OFFSET + WEAPON_DECALS_STATE_SIZE > LATE_JOIN_STATE_SIZE:
            sys.exit("the weapon decals' state is not between the weapon table's and the page's end")
        # its reads of patch 45's `on`, its transform and patch 32's mode; its press
        if any(weapon_decals[at] != 0xE9 for at in WEAPON_DECALS_ENTRIES) \
                or weapon_decals.count(b"\x8D\x15" + struct.pack("<I", table_state + WEAPON_TABLE_MATRIX_OFFSET)) != 1 \
                or weapon_decals.count(b"\xC7\x05" + struct.pack("<II", press_state, 1)) != 1 \
                or list(decals_calls.values()) != [1] * len(WEAPON_CAMO_DECALS_CALLS) \
                or weapon_decals.count(b"\x83\x3D" + struct.pack("<I", table_state) + b"\x00") != 1 \
                or weapon_decals.count(b"\x80\x3D" + struct.pack("<I", preview_state) + b"\x00") != 1:
            sys.exit(f"weapon_decals_026g.section.bin: its entries are not where patch_026g.py and patch 44 call "
                     f"them, or it was assembled for other states (-DCAVE={decals_va:#x} "
                     f"-DPREVIEW={preview_state:#x} -DTABLE={table_state:#x} -DPRESS={press_state:#x}; "
                     f"patch 44 with -DDECALS={decals_va:#x}?)")
        weapon_camo = weapon_camo + b"\xCC" * (WEAPON_STASH_OFFSET - len(weapon_camo)) + weapon_stash
        weapon_camo = weapon_camo + b"\xCC" * (WEAPON_TABLE_OFFSET - len(weapon_camo)) + weapon_table
        weapon_camo = weapon_camo + b"\xCC" * (WEAPON_DECALS_OFFSET - len(weapon_camo)) + weapon_decals
        for va, expected, offset, opcode in WEAPON_DECALS_HOOKS:
            patch(data, va, expected, hook_bytes(decals_va, va, expected, offset, opcode))
            if neutralize_relocs(data, [(va, va + len(expected))]):
                sys.exit(f"{va:#x}: a base relocation under a hook of the weapon decals")
        upgrade_preview = open(upgrade_preview_bin(), "rb").read()
        # `.srpx`, the arena, linked here: patch 48's kit_apply takes patch
        # 68's weapon_kit_preview_apply (UPGRADE_PREVIEW_KIT_APPLY; 0 without it).
        generate_sources(original)
        linked = arena(arena_blocks) if arena_blocks != () else None
        BUILT_ARENA[0] = linked
        upgrade_preview = with_kit_apply(upgrade_preview, linked)
        weapon_camo = with_bake_name(weapon_camo, bake_name_at, linked)
        upgrade_preview_state = late_join_state_va(late_join) + UPGRADE_PREVIEW_STATE_OFFSET
        if WEAPON_DECALS_OFFSET + len(weapon_decals) > UPGRADE_PREVIEW_OFFSET \
                or len(upgrade_preview) > 0x1000:
            sys.exit("the weapon decals' code and the upgrade preview's do not fit in .srpw")
        if MOUNT_STATE_OFFSET + MOUNT_STATE_SIZE > UPGRADE_PREVIEW_STATE_OFFSET \
                or UPGRADE_PREVIEW_STATE_OFFSET + UPGRADE_PREVIEW_STATE_SIZE > WEAPON_PREVIEW_STATE_OFFSET:
            sys.exit("the upgrade preview's state is not between the patches' mount's and the weapon preview's")
        if upgrade_preview_targets(upgrade_preview, upgrade_preview_va) \
                != (stash_va + WEAPON_STASH_FIND, upgrade_preview_state, preview_state):
            sys.exit(f"upgrade_preview_026g.section.bin: its entries, its state or its find are not where "
                     f"patch_026g.py puts them (assembled with -DCAVE={upgrade_preview_va:#x} "
                     f"-DSTATE={upgrade_preview_state:#x} -DPREVIEW={preview_state:#x} "
                     f"-DFIND={stash_va + WEAPON_STASH_FIND:#x}?)")
        weapon_camo = weapon_camo + b"\xCC" * (UPGRADE_PREVIEW_OFFSET - len(weapon_camo)) + upgrade_preview
        for va, expected, offset, opcode in UPGRADE_PREVIEW_HOOKS:
            patch(data, va, expected, hook_bytes(upgrade_preview_va, va, expected, offset, opcode))
            if neutralize_relocs(data, [(va, va + len(expected))]):
                sys.exit(f"{va:#x}: a base relocation under a hook of the upgrade preview")
        for va, expected, offset, opcode in WEAPON_TABLE_HOOKS:
            patch(data, va, expected, hook_bytes(table_va, va, expected, offset, opcode))
            if neutralize_relocs(data, [(va, va + len(expected))]):
                sys.exit(f"{va:#x}: a base relocation under a hook of the weapon table")
        va, expected, offset, opcode = WEAPON_CAMO_HOOK
        patch(data, va, expected, hook_bytes(camo_va, va, expected, offset, opcode))
        if neutralize_relocs(data, [(va, va + len(expected))]):
            sys.exit("a base relocation under the weapon camouflage's hook")
        spot = open(spot_bin(), "rb").read()
        if SHARED_UPGRADES_OFFSET + len(shared_upgrades) > SPOT_OFFSET or SPOT_OFFSET + len(spot) > WARMUP_KEYS_OFFSET:
            sys.exit("the shared upgrades' code, the spot code and the warmup keys do not fit")
        # It begins `mov ecx,[esi]; mov ecx,[ecx+0Ch]` (the five bytes it
        # replaces) and leaves by its three jumps.
        exits = [SPOT_VA + at + 5 + struct.unpack_from("<i", spot, at + 1)[0]
                 for at in range(len(spot) - 4) if spot[at] == 0xE9]
        if spot[:5] != SPOT_HOOK[1] or exits != list(SPOT_EXITS):
            sys.exit(f"spot_026g.section.bin was assembled for another address: -DCAVE={SPOT_VA:#x}")
        va, expected, offset, opcode = SPOT_HOOK
        patch(data, va, expected, hook_bytes(SPOT_VA, va, expected, offset, opcode))
        if neutralize_relocs(data, [(va, va + len(expected))]):
            sys.exit("a base relocation under the spot's hook")

    if mode == "section":
        if late_join is not None:
            cave = cave + b"\xCC" * (MOUNT_PATCHES_OFFSET - len(cave)) + mount_patches
            cave = cave + b"\xCC" * (SHARED_UPGRADES_OFFSET - len(cave)) + shared_upgrades
            cave = cave + b"\xCC" * (SPOT_OFFSET - len(cave)) + spot
            cave = cave + b"\xCC" * (WARMUP_KEYS_OFFSET - len(cave)) + warmup_keys
            cave = cave + b"\xCC" * (SEEK_CLEAR_OFFSET - len(cave)) + seek_clear
            cave = cave + b"\xCC" * (WARMUP_LIMITS_OFFSET - len(cave)) + warmup_limits
            cave = cave + b"\xCC" * (FORWARD_SCROLL_OFFSET - len(cave)) + forward_scroll
            cave = cave + b"\xCC" * (WEAPON_DRAW_OFFSET - len(cave)) + weapon_draw
            cave = cave + b"\xCC" * (WARMUP_LOOK_OFFSET - len(cave)) + warmup_look
            cave = cave + b"\xCC" * (STALE_DLL_OFFSET - len(cave)) + stale_dll
            cave = cave + b"\xCC" * (KIT_CHANGE_OFFSET - len(cave)) + kit_change
            cave = cave + b"\xCC" * (LATE_JOIN_OFFSET - len(cave)) + late_join
            cave = cave + b"\xCC" * (WEAPON_PREVIEW_OFFSET - len(cave)) + weapon_preview
        data = add_section(data, cave)
        if late_join is not None:
            add_state_section(data, late_join_state_va(late_join))
            # `.srpc`: the death camera's page, then the weapon camouflage's
            # three (`.srpw`, a section of its own until the arena's data
            # took its entry of the section table), one code section, every
            # byte where it was.
            death_camera = with_death_pitch(death_camera, linked)
            if len(death_camera) > DEATH_CAMERA_SIZE or len(weapon_camo) > WEAPON_CAMO_SIZE:
                sys.exit(f"the death camera's code ({len(death_camera):#x} bytes) is past its page, or the weapon "
                         f"camouflage's ({len(weapon_camo):#x}) past its three")
            data = append_section(data, DEATH_CAMERA_NAME, death_camera_va(late_join),
                                  death_camera + b"\xCC" * (DEATH_CAMERA_SIZE - len(death_camera)) + weapon_camo,
                                  DEATH_CAMERA_CHARACTERISTICS)
            # `.srpx`, the arena (linked above, with patch 48's code): each
            # hook's target taken from the link by its symbol.
            if linked is not None:
                patch(data, *REPLAY_OPEN_RESULT)
                for va, expected, symbol, opcode in RESEARCH_HOOKS + ARTEFACTS_HOOKS + RATTLE_HOOKS + MATCH_KEYS_HOOKS + HIDE_UI_HOOKS \
                        + KILL_FEED_HOOKS + WEIGHT_UI_HOOKS + AMBIENT_021_HOOKS + BULLET_BOUNDS_HOOKS \
                        + STARTUP_CLOCK_HOOKS + OVERLAP_PAIRS_HOOKS + MATCH_STAT_MAP_HOOKS + AUDIO_DEVICE_HOOKS + WORLD_SECTIONS_HOOKS + DETAIL_HOOKS \
                        + ANISOTROPY_HOOKS + THREAD_STACK_HOOKS + STREAMING_FACTOR_RANK_HOOKS + VORBIS_WORD_HOOKS \
                        + REPLAY_LINK_HOOKS + rust_hooks(original):
                    patch(data, va, expected, hook_bytes(arena_target(linked, symbol), va, expected, 0, opcode))
                    # Both compound walks' final heap frees displace inc [gNumAlignedFree].
                    # Its four-byte operand is now a jump displacement / padding.
                    expected_relocations = [va + 2] if va in (0xA58D0, 0xA5AEA) else []
                    if neutralize_relocs(data, [(va, va + len(expected))]) != expected_relocations:
                        sys.exit(f"{va:#x}: unexpected base relocations under the hook to {symbol}")
                slot, old, symbol = MATCH_KEYS_POLL_SLOT
                patch_section_value(data, slot, old, struct.pack("<I", arena_target(linked, symbol)))
                slot, old, symbol = MODULE_WATCH_TLS_SLOT
                callbacks = linked.symbols.get(symbol)
                if callbacks is None or not any(b.kind == "data" and b.va <= callbacks < b.va + b.size
                                                for b in linked.blocks.values()):
                    sys.exit(f".srpx: {symbol!r} is no symbol of a data block of the arena")
                patch_section_value(data, slot, old, struct.pack("<I", callbacks))
                for va, old, new in hide_ui_table_writes(linked):
                    patch(data, va, old, new)
                for va, old, new in item_hotkeys_table_writes(linked) + item_hotkeys_binder_writes():
                    patch(data, va, old, new)
                for change in DETAIL_PATCHES:
                    patch(data, *change)
                patch(data, *KILL_FEED_ARGUMENT)
                patch(data, *BAKE_CACHE_KEEP)
                patch_section_value(data, *LOBBY_SEEDING_DEFAULT)
                patch(data, *MATCH_SEEDING_KEEP)
                patch(data, *GRASS_SORT_ORDER)
                for change in POSITION_PRECISION:
                    patch(data, *change)
                for change in LAMP_SHADOW_DEPTH:
                    patch(data, *change)
                for change in SRGB_ALBEDO:
                    patch(data, *change)
                for change in HIZ_DEPTH_RANGE:
                    patch(data, *change)
                patch(data, *SUN_MASK_DRAWN_ONLY)
                patch(data, *LENSES_AFTER_WATER)
                patch(data, *SIGNED_OBJECT_MOTION)
                patch(data, *TAA_HISTORY_RGBA)
                patch(data, *STREAMING_MIP_AHEAD)
                for change in CHARGER_SCENES:
                    patch(data, *change)
                for change in AMP_SERVER_NOT_MADE:
                    patch(data, *change)
                for change in MAP_ID_READERS:
                    patch(data, *change)
                if neutralize_relocs(data, [(va, va + len(old)) for va, old, _ in MAP_ID_READERS]):
                    sys.exit("a base relocation under a reader of the options' map")
                patch(data, *EMPTY_SHOT_QUIET)
                patch(data, *PROFILE_DYNAMIC_LOOKUP)
                if neutralize_relocs(data, [(va, va + len(old)) for va, old, _ in (PROFILE_DYNAMIC_LOOKUP,)]):
                    sys.exit("a base relocation under the profile's dictionary lookup")
                for change in VORBIS_WORD_EDITS:
                    patch(data, *change)
                for change in GRAPHICS_CHOICE_COUNTS + SHADING_SHADOW_CULL + ANISOTROPY_LIST:
                    patch(data, *change)
                for change in GRAPHICS_DATA:
                    patch_section_value(data, *change)
                patch(data, *EXPAND_TEXT_NAMES)
                for change in SWEEP_CACHE_STEPS:
                    patch(data, *change)
                if neutralize_relocs(data, [(va, va + len(old)) for va, old, _ in SWEEP_CACHE_STEPS]):
                    sys.exit("a base relocation under a sweep cache's step")
                for change in BATTERY_COOK_REQUESTS:
                    patch(data, *change)
                if neutralize_relocs(data, [(va, va + len(old)) for va, old, _ in BATTERY_COOK_REQUESTS]):
                    sys.exit("a base relocation under the battery cook's request buffer")
                if artefacts_backs(linked) != list(ARTEFACTS_BACKS):
                    sys.exit("artefacts_026g.asm: its entries do not go on where patch_026g.py's ARTEFACTS_BACKS "
                             "says")
            data = add_arena(data, linked)
    refuse_writable_code(data)
    if arena_blocks is not None and late_join is None:
        sys.exit("the arena (`.srpx`) is of the build with the late join")
    if mode != "cert-only":
        audit_installs(data, WRITES)
    if late_join is not None and linked is not None:
        audit_vtables(symbols=arena_symbols(linked))
    headers = Headers(data)
    # NX_COMPAT: the game opts in to DEP. Without it Wine maps a 32-bit
    # process's memory executable, and Metal on macOS 26+ crawls on such
    # buffers: DXMT and DXVK sit minutes before the first frame (DXMT #161).
    if mode != "cert-only":
        dll = struct.unpack_from("<H", data, headers.dll_characteristics_at)[0]
        struct.pack_into("<H", data, headers.dll_characteristics_at, dll | IMAGE_DLLCHARACTERISTICS_NX_COMPAT)
    struct.pack_into("<I", data, headers.checksum_at, pe_checksum(data, headers.checksum_at))
    return data, (f"certificate check, mutex, minimum VRAM check, hash interval {HASH_INTERVAL_MS} ms, "
                  f"a world of {WORLD_BUFFER_SIZE:#x} bytes hashed and unpacked, "
                  f"patch revision {revision}, battery rule, mount without a root, no journal by default, "
                  "stage.focus null for a focused object without its ActionScript object, "
                  f"{upload_size} bytes of upload code {where} "
                  f"({len(relocs)} relocations disabled), {len(HOOKS)} snapshot hooks"
                  + (f", late join ({len(late_join)} bytes of code at {LATE_JOIN_VA:#x}, "
                     f"{len(LATE_JOIN_PATCHES)} sites rewritten, {len(LATE_JOIN_HOOKS) + 1} hooks), "
                     "goes on without the focus, a model not in the scene stays out of it, "
                     f"the clock is brought up at {CLOCK_FACTOR:g} (time_floating_factor), "
                     "the countdown shows the match's team points, "
                     "a spawn gives its weapons a random state of the match's own, "
                     "and the state a new weapon has where a game could not know the kit's last life, "
                     "a first world's kit choices are the world's and in time order, "
                     "a Team Deathmatch rule counts a death after its own end, "
                     f"a field-of-view setting (uro_fov, {FOV_MIN:g} to 100) the camera follows, a scope's view the original's, "
                     "a battery under the floor one stands on taken (within 1 m across), "
                     "a replay's camera follows its player into another kit, "
                     "a weapon with a full sound queue drops the new sound, "
                     "a replay's seek empties the weapons' sound queues, "
                     "no resources.db signature check, "
                     f"each resources.db.patch_1 to _{MOUNT_MAX_PATCHES} there mounted over resources.db, "
                     "the sign-in says whether %TEMP%\\shell_32.dll exists, "
                     "the transparent effects scroll their textures as in 0.29 (scene_slomo bound to 1.0), "
                     "the lobby's link starts the updater for a replay link and opens nothing else, "
                     "an upgrade taken off names the item it comes off (46 02, 83 46 02, detach_first), "
                     "a kit chosen before the match starts is played at once where the player stands, "
                     "a drag turns the warmup camera and the wheel moves it while the kits are shown, "
                     "the archive reads' order is a strict weak ordering, "
                     f"the ai arena is {AI_ARENA_SIZE >> 20} MiB, "
                     f"the engine arena {ENGINE_ARENA_SIZE >> 10} KiB, "
                     f"the resources helper and render arenas {ARENA_HELPER_MIB} and {ARENA_RENDER_MIB} MiB by default, "
                     f"an engine thread's stack is {THREAD_STACK_MIB} MiB, a task thread's {TASK_STACK_MIB} MiB, "
                     f"the multithreaded arena at least {MT_ARENA_MIB} MiB, "
                     f"the game world's sound scene has {SOUND_INSTANCES} sound instances and propagators, "
                     f"an upgraded item's config is rebuilt in {ITEM_CONFIG_ARENA >> 10} KiB, "
                     "a history item's six world sections grow on the heap, "
                     "a weapon's upgrade window shows the weapon, "
                     "the commit_suicide key (K) kills one's own player, "
                     "a killed player falls as a ragdoll (drawn only) that bullets push and bloody, the death screen's camera on its head, "
                     "the scoreboard shows the places in the match and none whose player left, "
                     "a spot has no cooldown and a battery's body spots it, "
                     "a fall gains speed for the time it fell, not for the steps of a split tick, "
                     "a model's LOD and screen factor at a wider field of view are the original's, "
                     "a drag turns the camera on the death screen and the wheel does nothing there, "
                     "a weapon wears the camouflage its item holds, "
                     "a weapon's upgrade window shows it in the air above the lobby's workbench, "
                     "a weapon wears the decals its item holds, placed on it above the workbench, "
                     "an upgrade dropped on a weapon in its window is shown at once, "
                     f"Research (mode 5: rule class {RESEARCH_CLASS:#x}, its hud and messages), "
                     "a Spring's passive and active take aim time from its config and its active takes the bullets' slow away, a Lifebone's active fills "
                     "every body part's pool, and one press fires every artefact of its kind and starts its cooling ones' cooldown again, "
                     "Onyx fired together each 1 s longer per other one and reducing a hit once, "
                     "their activation hint shown once a press for their active time, "
                     "the keys 1, 2 and 3 pick a kit while the kits are shown (none for a key pressed before "
                     "they came or in their first 300 ms), "
                     "an option hides the other players' chat lines in a match, "
                     "F9 (hide_interface) hides the interface in a match and in the lobby, "
                     "F11 and F12 save a screenshot, with the interface and without it, "
                     "a map id over a byte loaded whole (srp's block's tag 4), "
                     "the kill feed tells a kill through a wall, by a ricochet and by pain, "
                     "baked camouflage textures kept from game to game and made once while asked for again, "
                     "a Blackout match has no interface but its Tab view and the players' markers on Tab, "
                     "a weapon's upgrades (two decals, camouflage, scope) in at most three records (the weapon kit), "
                     + (f"it stops at its start without resources.db.patch_{', _'.join(map(str, required_patches))}"
                        if required_patches else "it requires no resources.db patch")
                     if late_join is not None else "")
                  + (f", default login server {server}" if server is not None else ""))


def required_bitmap(numbers):
    """The mount's bitmap of the required patches: bit n of byte n/8."""
    bitmap = bytearray(MOUNT_REQUIRED_SIZE)
    for n in numbers:
        bitmap[n >> 3] |= 1 << (n & 7)
    return bytes(bitmap)


def required_patches_of(exe):
    """The n of every resources.db.patch_<n> a built exe requires (patch
    49): the bitmap right after the mount's "Cannot open" text, which is in
    the exe once; None when it is not (not a build with the patches' mount)."""
    at = exe.find(MOUNT_UNREADABLE)
    if at < 0 or exe.find(MOUNT_UNREADABLE, at + 1) >= 0:
        return None
    bitmap = exe[at + len(MOUNT_UNREADABLE):at + len(MOUNT_UNREADABLE) + MOUNT_REQUIRED_SIZE]
    return [n for n in range(8 * MOUNT_REQUIRED_SIZE) if bitmap[n >> 3] >> (n & 7) & 1]


def parse_required_patches(text):
    """--required-patches=<n>,<n>,...: the numbers, each a whole number
    without a sign or a leading zero, increasing (a list in revision order,
    as release/patches.tsv); build() checks their range. Empty: none (a base
    of the release's own revision, with no patch over it)."""
    if text == "":
        return []
    numbers = text.split(",")
    if not all(re.fullmatch(r"[1-9][0-9]{0,2}", n) for n in numbers) \
            or [int(n) for n in numbers] != sorted(set(int(n) for n in numbers)):
        sys.exit(f"--required-patches={text}: patch numbers from 1 to {MOUNT_MAX_PATCHES}, increasing, commas between")
    return [int(n) for n in numbers]


def parse_revision(text):
    """--revision=<n>: n, a whole number without a sign or a leading zero
    (build() checks its range)."""
    if not re.fullmatch(r"[1-9][0-9]{0,2}", text):
        sys.exit(f"--revision={text}: a whole number from {REVISION} to 255")
    return int(text)


def default_bin(mode):
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), f"snapshot_upload_026g.{mode}.bin")


def default_server_bin(mode):
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), f"default_server_026g.{mode}.bin")


def shared_upgrades_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "shared_upgrades_026g.section.bin")


def stale_dll_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "stale_dll_026g.section.bin")


def mount_patches_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "mount_patches_026g.section.bin")


def weapon_camo_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "weapon_camo_026g.section.bin")


def spot_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "spot_026g.section.bin")


def forward_scroll_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "forward_scroll_026g.section.bin")


def seek_clear_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "replay_seek_026g.section.bin")


def read_order_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "read_order_026g.bin")


def kit_change_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "kit_change_026g.section.bin")


def warmup_look_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "warmup_look_026g.section.bin")


def warmup_limits_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "warmup_limits_026g.section.bin")


def warmup_keys_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "warmup_keys_026g.section.bin")


def warmup_keys_state(code):
    """The state address warmup_keys_026g.asm was assembled for: its one
    `call $+5` / `pop edx` / `add edx,imm32`; 0 when it is not there once."""
    find = bytes.fromhex("e800000000" "5a" "81c2")
    at = code.find(find)
    if at < 0 or code.find(find, at + 1) >= 0:
        return 0
    return (WARMUP_KEYS_VA + at + 5 + struct.unpack_from("<i", code, at + 8)[0]) & 0xFFFFFFFF


def warmup_look_state(code):
    """The state address warmup_look_026g.asm was assembled for: its one
    `call $+5` / `pop ebx` / `add ebx,imm32`; 0 when it is not there once."""
    find = bytes.fromhex("e800000000" "5b" "81c3")
    at = code.find(find)
    if at < 0 or code.find(find, at + 1) >= 0:
        return 0
    return (WARMUP_LOOK_VA + at + 5 + struct.unpack_from("<i", code, at + 8)[0]) & 0xFFFFFFFF


def warmup_look_calls(code):
    """The target of warmup_look_026g.asm's call at the end of a drag:
    `call rel32` / `xor eax,eax` / `cmp [edi+0Ch],eax`, once; [] when not."""
    find = bytes.fromhex("31c039470c")
    at = code.find(find)
    if at < 5 or code.find(find, at + 1) >= 0 or code[at - 5] != 0xE8:
        return []
    return [(WARMUP_LOOK_VA + at + struct.unpack_from("<i", code, at - 4)[0]) & 0xFFFFFFFF]


def death_camera_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "death_camera_026g.section.bin")


def death_camera_exits(code, va, targets):
    """[(opcode, target)] of each `jmp rel32` (E9) or `call rel32` (E8) in
    death_camera_026g.section.bin, assembled for `va`, whose target is one of
    `targets`: what the code leaves to (a .bin assembled for another place,
    or with other addresses, has none of them)."""
    out = []
    for at in range(len(code) - 4):
        if code[at] in (0xE8, 0xE9):
            target = (va + at + 5 + struct.unpack_from("<i", code, at + 1)[0]) & 0xFFFFFFFF
            if target in targets:
                out.append((code[at], target))
    return sorted(out)


def weapon_stash_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "weapon_stash_026g.section.bin")


def weapon_table_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "weapon_table_026g.section.bin")


def weapon_decals_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "weapon_decals_026g.section.bin")


def upgrade_preview_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "upgrade_preview_026g.section.bin")


def with_death_pitch(code, linked):
    """death_camera_026g.section.bin (`code`) with its pitch_entry dword
    (DEATH_CAMERA_PITCH, zeros in the file) holding patch 112's entry of the
    arena `linked`; as it is without one."""
    if code[DEATH_CAMERA_PITCH:DEATH_CAMERA_PITCH + 4] != bytes(4):
        sys.exit("death_camera_026g.section.bin: its pitch_entry dword is not the zeros the build fills")
    if linked is None or DEATH_PITCH_ENTRY not in linked.symbols:
        return code
    target = struct.pack("<I", arena_target(linked, DEATH_PITCH_ENTRY))
    return code[:DEATH_CAMERA_PITCH] + target + code[DEATH_CAMERA_PITCH + 4:]


def with_bake_name(code, at, linked):
    """`.srpw`'s code (`code`, patch 44's first; `.srpc`'s last three pages)
    with patch 44's bake_name dword (`at`, zeros in the file) holding the Rust
    patch weapon_camo's entry of the arena `linked`; as it is without one (no
    weapon is baked)."""
    if linked is None or WEAPON_CAMO_BAKE_NAME not in linked.symbols:
        return code
    return code[:at] + struct.pack("<I", arena_target(linked, WEAPON_CAMO_BAKE_NAME)) + code[at + 4:]


def with_kit_apply(code, linked):
    """upgrade_preview_026g.section.bin (`code`) with its kit_apply dword
    (UPGRADE_PREVIEW_KIT_APPLY, zeros in the file) holding patch 68's
    weapon_kit_preview_apply of the arena `linked`, and its bench_find dword
    (UPGRADE_PREVIEW_BENCH_FIND, zeros in the file) patch 418's
    range_bench_on_find; each as it is without its entry."""
    for at, what in ((UPGRADE_PREVIEW_KIT_APPLY, "kit_apply"), (UPGRADE_PREVIEW_BENCH_FIND, "bench_find")):
        if code[at:at + 4] != bytes(4):
            sys.exit(f"upgrade_preview_026g.section.bin: its {what} dword (+{at:X}h) is not the zeros the build fills")
    for at, symbol in ((UPGRADE_PREVIEW_KIT_APPLY, WEAPON_KIT_PREVIEW_APPLY), (UPGRADE_PREVIEW_BENCH_FIND, RANGE_BENCH_FIND)):
        if linked is not None and symbol in linked.symbols:
            code = code[:at] + struct.pack("<I", arena_target(linked, symbol)) + code[at + 4:]
    return code


def artefacts_backs(linked):
    """Where each of the artefacts' ten entries (ARTEFACTS_HOOKS' symbols)
    goes on: the target of the first `jmp near` back into .text after the
    entry's own code, when the entry is a `jmp near`; else None."""
    block = linked.blocks["artefacts.code"]
    code, va = linker.block_bytes(linked, "artefacts.code"), block.va
    entries = [linked.symbols.get(symbol, 0) - va for _, _, symbol, _ in ARTEFACTS_HOOKS]
    if any(not 0 <= at < len(code) - 4 or code[at] != 0xE9 for at in entries):
        return None
    backs = []
    for at in entries:
        start = at + 5 + struct.unpack_from("<i", code, at + 1)[0]
        # In the game's image: an E9h among another instruction's bytes (a
        # call's displacement into another block) is no jump back.
        target = next((va + i + 5 + struct.unpack_from("<i", code, i + 1)[0] for i in range(start, len(code) - 4)
                       if code[i] == 0xE9
                       and IMAGE_BASE <= va + i + 5 + struct.unpack_from("<i", code, i + 1)[0] < SECTION_VA),
                      None)
        backs.append(target)
    return backs


def upgrade_preview_targets(code, va):
    """upgrade_preview_026g.section.bin assembled at `va`: (the find's
    `call`, its state, patch 32's state) when its seven entries are `jmp
    near`, find (+0Fh's) begins `push eax / call <find>` and the state is
    the immediate of pop_op's `mov esi,<state>` (the one after account's
    `call`), patch 32's that of preview's first `mov esi,<state>`; else None."""
    if any(code[at] != 0xE9 for at in UPGRADE_PREVIEW_ENTRIES):
        return None
    target = lambda at: va + at + 5 + struct.unpack_from("<i", code, at + 1)[0] - va
    find = target(UPGRADE_PREVIEW_FIND)
    account = target(UPGRADE_PREVIEW_ENTRIES[2])
    preview = target(UPGRADE_PREVIEW_ENTRIES[0])
    if code[find] != 0x50 or code[find + 1] != 0xE8 or code[account] != 0xE8:
        return None
    pop_op = target(account)
    # relocate: pushad / movzx edx,cl / mov eax,[esp+34h] / call preview
    call_at = code.find(b"\xE8", preview)
    if code[pop_op] != 0x60 or code[pop_op + 1] != 0xBE or call_at < 0:
        return None
    body = target(call_at)
    if code[body] != 0xBE:
        return None
    return ((va + find + 1 + 5 + struct.unpack_from("<i", code, find + 2)[0]) & 0xFFFFFFFF,
            struct.unpack_from("<I", code, pop_op + 2)[0], struct.unpack_from("<I", code, body + 1)[0])


def weapon_preview_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "weapon_preview_026g.section.bin")


def weapon_draw_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "weapon_draw_026g.section.bin")


def weapon_draw_state(code):
    """The state address weapon_draw_026g.asm was assembled for: `push eax` /
    `call $+5` / `pop eax` / `cmp byte [eax+disp32],0`; 0 when it is not so."""
    if code[:9] != bytes.fromhex("50e80000000058" "80b8") or code[13:14] != b"\x00":
        return 0
    return WEAPON_DRAW_VA + 6 + struct.unpack_from("<i", code, 9)[0]


def weapon_preview_state(code, base=WEAPON_PREVIEW_VA):
    """The state address weapon_preview_026g.asm (at `base`; or another code
    with the same routine, weapon_stash_026g.asm) was assembled for: its
    `state` routine is `call $+5` / `pop eax` / `lea eax,[eax+disp32]` /
    `ret`; 0 when it is not there exactly once."""
    head = bytes.fromhex("e80000000058" "8d80")
    at = code.find(head)
    if at < 0 or code.find(head, at + 1) >= 0 or code[at + 12:at + 13] != b"\xC3":
        return 0
    return base + at + 5 + struct.unpack_from("<i", code, at + 8)[0]


def late_join_bin():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "late_join_026g.section.bin")


# vostok::trace's switch (rust/patches/src/vostok/trace.rs): "OFF\0" in
# every build, 1 in a diagnostics build.
DIAGNOSTICS_OFF = struct.pack("<I", int.from_bytes(b"OFF\0", "big"))


def with_diagnostics(data):
    """The build with the Rust patches' opt-in diagnostics on (patch 76's
    srp_ragdoll.csv): the crate's SRP_DIAGNOSTICS, DIAGNOSTICS_OFF in every
    build, made 1. A local build only: release/build-zip never passes
    --ragdoll-trace."""
    va = arena().symbols["SRP_DIAGNOSTICS"]
    data = bytearray(data)
    at = next((raw + va - IMAGE_BASE - rva for _, rva, vsize, raw, rsize, _ in Headers(data).sections(data)
               if IMAGE_BASE + rva <= va < IMAGE_BASE + rva + min(vsize, rsize)), None)
    if at is None:
        raise SystemExit(f"SRP_DIAGNOSTICS at {va:#x} is in no section of the build")
    if bytes(data[at:at + 4]) != DIAGNOSTICS_OFF:
        raise SystemExit(f"SRP_DIAGNOSTICS at {va:#x} is not the build's off value")
    data[at:at + 4] = struct.pack("<I", 1)
    headers = Headers(data)
    struct.pack_into("<I", data, headers.checksum_at, pe_checksum(data, headers.checksum_at))
    return bytes(data)


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--") or a == "--check"]
    options = [a for a in sys.argv[1:] if a.startswith("--") and a != "--check"]
    mode, bin_path, server, list_installs = "section", None, None, False
    late_join, late_join_path, revision, required = True, None, None, None
    diagnostics = False
    for option in options:
        if option == "--installs":
            list_installs = True
        elif option == "--cert-only":
            mode = "cert-only"
        elif option == "--no-late-join":
            late_join = False
        elif option.startswith("--late-join-bin="):
            late_join_path = option[16:]
        elif option.startswith("--cave=") and option[7:] in CAVES:
            mode = option[7:]
        elif option.startswith("--bin="):
            bin_path = option[6:]
        elif option.startswith("--server="):
            server = parse_server(option[9:])
        elif option.startswith("--revision="):
            revision = parse_revision(option[11:])
        elif option.startswith("--required-patches="):
            required = parse_required_patches(option[len("--required-patches="):])
        elif option == "--ragdoll-trace":
            diagnostics = True
        else:
            sys.exit(f"unknown option {option}\n\n{__doc__}")
    if len(args) == 3:                                    # the draft's form: <exe> <out> <bin>
        bin_path = args.pop()
    if len(args) != 2:
        sys.exit(__doc__)
    source, target = args
    if target != "--check" and os.path.exists(target) and os.path.samefile(source, target):
        sys.exit("the output must not be the original exe")
    code = None
    if mode != "cert-only":
        code = open(bin_path or default_bin(mode), "rb").read()
    late_join_code = None
    if mode == "section" and late_join:
        late_join_code = open(late_join_path or late_join_bin(), "rb").read()
    elif late_join_path:
        sys.exit("--late-join-bin goes with the default build only")
    if (revision is not None or required is not None) and late_join_code is None:
        sys.exit("--revision and --required-patches go with the default build only "
                 "(not --no-late-join, --cave=hash-mismatch or --cert-only)")
    data, description = build(open(source, "rb").read(), mode, code, server, late_join_code, revision=revision,
                              required_patches=required)
    if diagnostics:
        if late_join_code is None:
            sys.exit("--ragdoll-trace goes with the default build only (patch 76 is in the late join's arena)")
        data = with_diagnostics(data)
        description += ", the ragdoll's diagnostics on (srp_ragdoll.csv; a local build, never a release)"
    if target != "--check":
        with open(target, "wb") as out:
            out.write(data)
    print(f"{target}: {description}")
    if list_installs:
        print(instances_text())


if __name__ == "__main__":
    main()
