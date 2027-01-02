# Rust exe patches: the framework

How to write a patch of the 0.26g client exe in Rust, hook the game from it,
and prove a port of an asm or C patch. The code is `client-patches/rust/`
(the `patches` crate), `client-patches/engine_026g.py` and `hooks_026g.py`
(the generators), `client-patches/link_026g.py` (the arena link) and one
worked example, patch 34, the commit_suicide key.

The owner's shape (2026-10-25/26): one arena crate, not one per patch; three
layers `raw` -> `vostok` -> `patches`; the hook system modelled on NH3API /
patcher_x86 but applied when the build writes the exe; equivalence is
port-only tooling.

## 0. The design principle

Each thing is written once, in the layer that owns it, and everything else is
generated and checked:

- **Hand-written is only what was found out or decided.** A fact about the
  exe -- a function's VA and convention, its argument locations, a field's
  offset, a named site's VA and kind -- is written once, in a raw table
  (`engine_026g.tsv`, `fields_026g.tsv`, `sites_026g.tsv`), with its evidence
  in the re-kit (`tools/re-kit/v026g`). A patch's decisions are names only:
  which site, which handler, the chain order. What a value *means* -- the
  Vostok types (`Action`, `Out<u32>`), what is safe -- is written once in
  `vostok`.
- **Everything that follows is generated at build time:** the entries, the
  shims, the `Original` types, the expected bytes, the trampolines, the
  install writes, the overlap audit, the sizes.
- **Everything that can drift is checked against the original exe at every
  build:** a site's bytes, a call really going to the named function, a
  prologue's shape. A mismatch fails the build. Nothing is looked up at run
  time -- there is one exe and it is never rebased, so no pattern scanning.

Two consequences:

- **(a) The hook kind follows from the site.** A call-instruction site is a
  `call` hook; a function start is a `splice`; and so on, from
  `sites_026g.tsv`. A patch names a kind only where there is a real choice at
  that place (wrapping a `call` vs splicing its callee), never to repeat what
  the site already says.
- **(b) The raw tables do not duplicate the re-kit.** `engine_026g.tsv`
  selects which functions are exposed and gives their Rust types; the VA and
  convention come from the re-kit rows (`functions.tsv` / `abi.tsv`), checked,
  so no fact is stored twice. The same holds for a site: its VA and kind come
  from, or are checked against, the exe and the re-kit.

So a patch's whole declaration is, for the example:

```toml
# rust/patches/src/suicide_key.toml
name = "suicide_key"
patch = 34

[[hook]]
site = "input_builder.spot_query"   # sites_026g.tsv: VA 0x242196, kind call, callee engine_action_present
handler = "on_spot"                 # patches::suicide_key::on_spot
```

No address, no bytes, no signature, no `Original` name -- all derived from
the site and its callee (section 3), and checked against the exe.

## 1. The three layers

A patch never touches a raw address or an `unsafe` block. Everything is in
one crate, `client-patches/rust/patches`, in three layers:

- **`raw`** (generated, unsafe, no logic): the only layer that knows the
  game's memory. engine_026g.py writes it (`raw_026g.rs`) from
  `engine_026g.tsv` (the functions), `fields_026g.tsv` (the kinds and their
  fields) and `sites_026g.tsv`'s `holds` (what a site's registers hold):
  - a handle per kind, a `#[repr(transparent)]` pointer that is never 0
    (`Player`, `MovieHolder`, `GfxMovie`, ...), with an unsafe accessor
    per field of its own. A field's `type` says what it is: a plain value
    (`u8` .. `f32`: its place), `ptr<kind>` (read: `Option<Kind>`),
    `ptr<u8>`/`ptr<f32>` (plain data: a C string, matrices), `obj<kind>`
    (one inside it, at the offset) or `size` (the kind's size: `at(i)`
    and `index_from` over an array of them, and `<Kind>Storage`, room of
    ours for one);
  - every game function, its prototype's `struct <kind> *` that kind's
    handle (`Option`, as C may pass or return 0). A function Rust can call
    directly (stdcall, cdecl, thiscall) is declared in that convention at its
    VA; one the game takes in registers keeps its cdecl thunk (block
    `engine.code`). kernel32's imports are declarations over their IAT slots;
  - `raw::site::<site>::<name>(machine)`: the handle a site's register (or
    its frame, by ESP or EBP) holds, as the site's `holds` declares it.

  A handle is made there alone: from a typed field, a function's typed
  result or a site's typed register; there is no constructor from a number.
  Only `vostok` names `raw`. (`engine_026g.rs` is the same functions with
  C's types, for research_arena.)
- **`vostok`** (the engine, safe and typed): what the handles mean -- its
  own handles borrowing the hook's thread (`InputHandler`, `Player`,
  `Movie`), enums and newtypes (`Action`, `ActionState`, `ActionMask`),
  and the hook system. It is the only place with `unsafe`: calls of
  `raw`'s accessors, each saying why the object is alive on that thread,
  never an address or an offset.
  The runtime lives here too (the log, the panic handler, `memcpy`/`memset`,
  `c_u32`), in `vostok::rt`/`vostok::log`.
- **The patches** (`patches::<patch>`, one module each): safe logic over
  `vostok`, `#![forbid(unsafe_code)]`. The example is `suicide_key.rs`.

link_026g.py enforces the layering on every build (and the self-test
repeats it): in the crate's own sources no game address, no hand-made
binding (`GameFn`, `Import`, `transmute`, an `extern` block), and a patch
module forbids `unsafe` and never names `raw`. A new game function is a new
row of `engine_026g.tsv`, never a binding written by hand.

## 2. One crate, i686 everywhere

`rust/patches` is a `staticlib`, the arena's one block `patches.code` (with
its generated hook entries). One copy of the core, one `memcpy`/`memset`, no
per-patch page.

Two builds, both i686 (`i686-unknown-linux-gnu`), so no `#[cfg(target_arch)]`
appears anywhere:

- the game's: link_026g.py builds the crate with the dev-shell nightly rustc
  alone (no cargo, offline), `opt-level=s`, `panic=abort`, fat LTO,
  `core` and `alloc`; a release records the arena's SHA-256.
- the host's: `cargo test` and `cargo clippy --all-targets` in `rust/`, the
  logic and the views, built for i686 too (`rust/.cargo/config.toml` sets the
  target; the dev shell has the 32-bit std and linker). State a patch keeps
  lives in `static`s (`vostok::GameCell`, below), or in a box the
  game holds for it (patch 476's world). `alloc`'s boxes and vectors come from the
  process's heap (`vostok/rt.rs`), 8-byte aligned at most.

Logic shared beyond the client (with srp, the match server) is a library
crate of its own -- pure Rust, no game bindings, so it needs no `cfg` -- that
`patches` depends on. The first is patch 76's solver, `srp-026g/crates/ragdoll`
(a path dependency; tested with `cargo test -p ragdoll` in srp-026g).

## 3. The hook system

A hook is declared in a patch's `rust/patches/src/<patch>.toml` as a
`[[hook]]` naming a `site` (a row of `sites_026g.tsv`) and a `handler` (and,
for a `code` hook, the author's `source`/`symbol`/`limit`). The kind, the VA,
the callee and the typed signature come from the site and its callee row;
hooks_026g.py generates the NASM entry (`hook_entries_026g.asm`, block
`patches.code`), the `extern "C"` shim and `Original` (`hooks_026g.rs`, inside
`vostok`), and the install, and audits the overlap. The kinds, modelled on
NH3API's HiHook/LoHook applied at build time:

| Kind | What | The handler gets |
|---|---|---|
| `call` | a game `call F` (and any pushes before it) | F's typed arguments and `Original<F>`; it decides whether and when to `orig.call(..)`, and returns F's result or a named `Exit` |
| `splice` | a function's start, through a trampoline | the same, the original a trampoline; none when ours is the whole function (`replaces = true`) |
| `pointer` | a function pointer in the image | the same; `Original` is the old pointer |
| `lohook` | a detour anywhere (>= 5 bytes) | `&mut Context`, returning a `Flow` |
| `vtable` | a run-time copy of a vtable with slots ours | each slot in its convention |
| `callback` | a function the game is handed | its typed arguments |
| `write` | a `byte`, `word`, `dword`, `float`, `bytes` or pointer, with its expected original | nothing |
| `code` | hand-written NASM with a byte limit, where nothing above fits | -- |
| `entry` | a Rust handler our own NASM calls (cdecl; a site row with VA `-`, its arguments the frame at ESP in `holds`), installed nowhere: the build writes its address where our code calls it | `&mut Context`, returning `Flow::Continue` |

**`Context` (`lohook`)**: the registers (`reg`/`set_reg`, `set_reg8` for
`al`/`bl`/..), the flags (`set_flag` for a following `jcc`), xmm0..7
(`xmm_f32`/`set_xmm_f32`, f64), the stack and typed frame locals (no x87
accessor yet). **`Flow`**: `Continue` (apply the context's writes, then replay
the overwritten bytes), `Skip`, or `Exit(E)` -- a generated enum of the
hook's named exits, so a continuation is never return-address arithmetic in
Rust. An exit is a jump inside the host function or a `host_return { pop,
value }`.

Every `lohook` entry keeps the registers, the flags and the floating-point
state across its handler (what is saved, and how, is below: "What a lohook
entry keeps"); the result register the row declares is
written into the saved state (or `st0` loaded) on the way out. A `call`/
`pointer` entry wraps a call boundary, where the host already treats
`eax`/`ecx`/`edx`/xmm as clobbered, so it only aligns the stack, passes the
arguments and cleans up as the function did; it adds no `fxsave`.

**`entry`**: the way from our own NASM into Rust (patch 48's preview apply calls patch 68's). Its generated entry saves the machine and aligns the stack as a lohook's does, so the Context's site ESP is the caller's (the return address, then the arguments), and returns with `ret`; the caller pops its arguments. Never a hand-written `#[no_mangle]` export called from NASM: rustc's i686 code keeps 16-byte locals with movaps and assumes 16 at every call, and the game's stack (our NASM's too) is aligned to 4 only, a #GP on a real CPU that Unicorn does not raise (#893's review). `check_hooks_026g.py` runs the entry from each of the four skews.

**Gated** (`gate = "Draw"` on a lohook). Use this only
when every gated handler returns Continue without side effects while
inactive. The patch's `Draw` type implements
`vostok::GateState`. The generator makes one `<patch>_gate_Draw` for all
sites with this gate. Its first byte says whether the state is active.
`transition` and in-place table edits both publish through `update`
under one lock. No other code sets the byte.
The entry saves flags, tests the byte and restores flags on both paths.
When inactive it replays the displaced instructions without a register or
FPU save. A gate and an `only` filter are mutually exclusive.

At a shared site the entry always saves the machine. The generated Rust
chain tests each gated member in its own turn, including the first one.
An inactive member contributes Continue. Other members keep their order
and the first non-Continue result still ends the chain.

Normally an ungated site activates the group. For a setting read on demand
set `GateState::FIRST_CALL` to `Some(initial)`. Patch 210 uses `Some(Unread)`
so any of its six sites can read the environment and handle the first event.
Publishing Off skips subsequent calls to the log alone.

For a group shared by threads the x86 byte load can observe the last
published inactive state while another thread starts work. The next tick
must be sufficient. An active check always takes the ordinary lock in Rust
before using the current state. Patch 180 uses this for Dense Smoke. Play
adds a hold, expiry and destruction remove it, and the final removal closes
the gate. The particle tick and destructor write the pause byte under the
same lock so a late tick cannot undo the reset.

Patch 203 starts a tier at the ungated probe head. Only tiered probes need
the technique and loop-end handlers. The final pass changes the state back
to Native. The probe-tiers check counts the linked entries' machine saves in a
tiered scene and again in a native scene using the same state.

**Filtered** (`only = { <held> = "<CONST>" }` on a lohook of its own site): the entry calls its handler only while the site's register `<held>` (a `name=REGISTER:u32` of the site's `holds`) is one of the values of the patch's constant `CONST` (a `[u32; N]`, each below 256). The shim file makes their bit set (`vostok::hook::Only`, exported as `<entry>_only`); the entry tests the register against it (`pushfd`, `cmp`, `bt`, `popfd`) before it saves anything, and for any other value jumps straight to the site's replayed bytes. For a site of a hot function whose handler acts on a few values only, where the machine save of every call would be most of its cost. The handler still does nothing for the other values (it is the definition; the filter only spares the call). The self-test's test_rust_hooks checks the test comes first.

**Installed on demand** (`install = "on_demand"` on a `code` hook or a lohook
of its own site): the hook is generated and linked as any other, but the build
does not write its site, so the exe keeps the game's bytes there. The generated
`<patch>_on_demand()` lists the patch's such sites (the VA, the game's bytes
read from the exe, the entry's address). Only `vostok` writes them, in two
steps (`hook::unlock_on_demand`: every site's bytes checked and every page made
writable, all or none; then `Unlocked::write`: the jumps, the protections back
(the last site first: a page two sites share ends as the game's
read-and-execute), the instruction cache flushed; dropped unwritten, the pages
are restored), from
a safe function of its own that checks when no other thread can run those
sites' code. Patch 127 (the memory profiler) installs its allocator gates this
way through `vostok::memory_profile::start`, which checks it runs in
allocate_region's frame at the start, once, and only when the profile is on, so
an off game runs the original allocator.
**Lohook chains**: handlers sharing an exact named site declare distinct
integer `order`s. A single entry saves/restores the machine; handlers observe
earlier Context writes and the first non-`Continue` ends the chain. A partial
overlap, mismatched site/span/exits, absent order or duplicate order fails the
build. Lamps and ragdolls share their frame/ray sites this way. `call`/`splice`
chains remain unsupported.
**Cross-patch**: a patch names another in `uses` and calls its `pub fn`s.
State shared between hooks is a `vostok::GameCell<T>`, reachable only inside
a hook (a `Thread` token), so patch code stays safe and single-threaded.
State the game reaches from several of its threads (mt_draw's tasks, the
bullet manager's) is a `vostok::Lock<T>` instead: a spin lock, its value
`&mut` inside `with`, a lock taken again on its own thread a panic. State a
thread may hold for long (patch 127's profiler) is a `vostok::YieldingLock<T>`:
the same, its waiters giving their time slice away after a few spins. A
static that is not all zeros goes to `patches.data`, a zero one to
`patches.state` (ARENA), both in `.srpxd` (read and write); a constant (a
`static` without interior mutability, a literal, a vtable, a table) goes with
the code in `.srpx`, which is read and execute only. So anything the game may
write (an object it constructs in place, links, counts or caches into) is
interior-mutable (an `UnsafeCell`: `GameCell`, `Lock`, an atomic, a
`<Kind>Storage` in one), never a plain `static` or a literal: a write there
is an access violation in the game, which no Unicorn check shows unless it
runs under `section_guard_026g.py` (section 5).
The crash report's breadcrumbs are `vostok::breadcrumbs::record(thread,
Crumb::...)`: a hook at a notable event (never a frame) records one into a
ring of 1024 in `patches.state`, which the crash reporter reads after a
crash (`client/bugtrap/src/breadcrumbs.rs`, README "Crash details").

The declaration is names only; the facts are in the tables:

```toml
# rust/patches/src/suicide_key.toml   -- the whole thing
name = "suicide_key"
patch = 34

[[hook]]
site = "input_builder.spot_query"
handler = "on_spot"
```

```
# sites_026g.tsv   -- site, va, kind, callee (`bare` for a lohook with a bare entry), span, exits, what
input_builder.spot_query   0x242196   call   engine_action_present   -   -   the input builder's last action query (spot)

# engine_026g.tsv   -- the callee's row carries the typed signature
engine_action_present   0x242460   ...   stdcall   handler: InputHandler, action: Action, state: Out<u32> -> bool
```

From these the generator derives the replaced bytes (a `call` to the callee,
checked against the exe), the shim's typed arguments and result, and the
`Original` type's name (`OrigActionPresent`, from the function). A `code`
hook's `[[hook]]` also carries the author's `source`, `symbol` and `limit`
(its own NASM); a `lohook`'s exits are the site's. The Vostok types
(`InputHandler`, `Action`, `Out<u32>`, the `bool` from `AL`) are `vostok`'s,
named once in the callee's `vostok` column so every patch hooking it gets the
same typed signature.

Direct hooks of the same function share one generated `Original` type. A
splice has its own `Orig<Function>For<Patch><Handler>` type because its
`call` must enter that hook's trampoline. Replayable spans are decoded into
complete instructions with ndisasm; relative branches and truncated
instructions are refused, while opcode-looking bytes in operands are safe.

Generated and tested (check_hooks_026g.py runs each kind's entry template
beside the original exe and checks it is transparent -- the arguments and
ECX delivered in order, the result passed back, the callee-saved registers
kept, the right bytes cleaned):
- `call` (the example): `RUST_CALL`;
- `pointer`, `vtable`, `callback` (the convention entries): `RUST_THISCALL`
  / `RUST_CDECL`, the handler's `Original` the function the slot or callback
  used to name;
- `splice`: the function's convention entry plus a trampoline (the relocated
  prologue, checked branch-free, then a jump past the start our jump
  replaced), which the handler's `Original` calls;
- `replaces = true` on a `splice`'s or a `lohook`'s `[[hook]]`: ours stands in
  place of the game's own code. Nothing is relocated or replayed, so the first
  instructions may be anything (addresses too: their base relocations go). A
  splice is the whole function, and its handler gets the arguments alone. A
  lohook is everything from its site to the site's one exit, and its handler
  takes the `Context` and returns nothing: so a function whose arguments are in
  registers no convention names is replaced whole, its exit a `ret` of it.
  What it replaces, and whatever only that code called, is gone: run
  `gone_026g.py <original> --write` after such a hook, and the build writes
  `int3` over what `gone_026g.tsv` lists;
- a call of ours to a function that is ours: a function that a lohook with
  `replaces = true` stands at the start of, to its `ret`, is our own code, and
  a call of it by the game's address would go the game's way in (the jump at
  the address, the entry's save of the whole machine, the shim, and back). So
  for each row of `engine_026g.tsv` that can lead to such a function the build
  makes a function of the row's own name (`vostok::direct`, in the generated
  glue; `raw` hands it on in the place of the game's, which it has as
  `<name>_native`): it lays out the registers and the stack's words that the
  row's arguments are to the game, as the entry would have saved them, and
  calls the handler. A row of an address goes there always; a virtual row asks
  the method in the object's table first, and a `pointer` row the function it
  is given, and both call the game's own for any that is not ours. Each call
  first looks whether the address still holds the jump to the hook's entry
  that the build wrote (five bytes read): anything written over a hooked
  function at run time, such as a check's stand-in for a neighbour of the
  part it checks, is still what runs. Nothing of
  a patch changes for it, and no patch need know which of its neighbours is
  Rust. A hook that replaces shares its site with nobody (the generator refuses
  an `order` on one), so the handler is all that hangs on the address. Left to
  the game's address: a function whose exit is no `ret` of the row's cleanup, a
  site that holds a register the row does not give or the word of its return
  address, an answer in ST0;
- a bare entry: a lohook's site whose `callee` column says `bare` is a
  function's start that stands in place of the whole function and that no code
  which still runs calls or jumps to directly (the generator refuses any other:
  `bare_refused`). Whoever calls through a table or a pointer keeps the plain
  convention, in which the xmm registers and the x87 stack are the callee's, so
  the entry keeps the general registers and the flags, as every lohook's, and
  nothing of the floating-point machine: 18 instructions around the shim where
  the full entry has 56. Its handler has no xmm registers (`Context`'s
  accessors stop the game). A direct caller may keep a value in an xmm register
  across a call, or take an answer back in one: the game was compiled whole,
  and of its about 143,000 direct calls some 270 are followed by a read of one
  of xmm1..7 before any write of it (counted 2027-01-02), while of its 34,742
  calls through a register, a table or an import's slot none is followed by a
  read of any xmm register before a write of it.
  What else a bare entry leaves otherwise: the stack below the site. Its
  handler runs 512 bytes higher than under a full entry, so the words our code
  leaves behind lie elsewhere. They are nobody's; but code of the game that
  reads a word of its stack which it never wrote (a local that a constructor
  leaves out: three objects of 0x2FAB70 have two such words each) reads what
  the last call left, and that differs between the two entries, as it differs
  between any function of ours and the game's own that it stands for. The
  rule: in a check such a word is left out of the comparison only with the
  proof of who reads it (the reader's address, or that there is none), never
  by a mask over what differs; and a leftover that a world's save writes, or
  that anything computes with, gets a value of its own in the port, the same
  in every game;
- `code`: a hand-written cave the site jumps to, linked into `patches.code`
  with a byte limit (the escape hatch for what no typed kind fits);
- `lohook`: a detour jumped to from a span (>= 5 bytes, branch-free so
  Continue can replay it). The entry saves the flags, the registers and the
  floating-point state ("What a lohook entry keeps"), hands the handler a
  `Context` over them, and takes its `Flow`: Continue (replay the span, go
  on), Skip, or a named `Exit` (a generated `enum`), each a direct jump. It
  loads everything back, so what the handler wrote is what the game's
  code gets. check_hooks_026g.py checks Continue replays and is transparent,
  a Context register write applies, Skip does not replay, and Exit jumps to
  the named address; the generated shim compiles against the `Context`/`Flow`
  types.

`write` is the design above; a register-ABI `call` still needs its reverse
thunk. `call`, `lohook`, runtime `vtable` copies and runtime `callback`s ship.
Other pointer installs remain refused. The convention entries themselves are
exercised by `check_hooks_026g.py`.

A **runtime callback** is a `callback` site whose callee is a game function of
the convention the game calls it in (`resources.query_done`: 0x14730, the cdecl
`f(queries_result&, value)` a boost function of 0x176D0 calls). No site is
rewritten: the generator writes the entry (`RUST_CDECL`/`RUST_THISCALL`), a
marker type for the convention (no `Original`: the callee only names it, so the
handler gets the typed arguments alone, each a binding, never a fallible one),
and `<patch>_<handler>_entry() -> CallbackEntry<Marker>`, which vostok hands the
game (`vostok::resources::query_track`). Patch 88's query callback is the first.

A `[[windows_callback]]` row names a `handler` in the patch's `vostok`
module and a Windows `signature` (`ThreadProc` or `LowLevelHookProc`).
The generator emits a stdcall `RUST_CALL` entry and its private Rust binding.
Windows may call it on a worker thread, so its shim provides the OS arguments
alone. The input report uses this for its message-pump thread and its two
hook procedures. Only the match thread holds the connection.

A runtime vtable declaration names its source in `fields_026g.tsv`:

```toml
[[vtable]]
name = "visual"
source = "visual_methods"
check = "check_lamps_026g.py"
```

The source is an image `obj<methods>` row. Its kind supplies the size and RTTI
field at -4. Individual `[[hook]]` rows name vtable sites whose callees carry
the native and Vostok signatures; their `proof` labels identify native dispatch
checks. Generation copies RTTI and untouched slots from the original exe,
checks every replaced slot's native callee, and returns an opaque
`NativeVtable<T>` handle. Only the project registry installs it on resolved
objects. The same declarations generate `INSTALLED_VTABLES` audit rows.
A missing, ambiguous, unproved or incorrectly typed copy fails the build. A span
hook's bytes come from the original exe: patch_026g.py's `rust_hooks()`
reads them from the exe it builds from (hooks_026g.py and the checks take
`SRP_026G_EXE`), and INSTALLS declares every lohook a JUMP from its site row.
Which kind a site's register or frame holds is said once, in the site row's
`holds` (`player=EBX:survarium::player frame=EBP:survarium::mt_draw_frame`;
ESP is the site's own), from which `raw::site` is generated; vostok's view
of the site (`vostok::draw`, `vostok::bullet`, ...) says what it means. A
frame is a kind of `fields_026g.tsv` whose rows are its locals (a negative
offset by EBP); a data VA the code compares with (a vtable) is a row of the
kind `<...>::image`, generated as a constant (an object there, `obj<kind>`,
as its handle). A slot whose kind is not known stays a plain `u32`.

**The machine kept on a `lohook`, not on a `call`/`pointer`/`callback` (the
owner's rule, kept).** A `lohook` is a true detour: the game does not
expect any register or FPU/SSE state to change across it, so its entry
keeps all of it. A `call`, `pointer`, `vtable` or `callback`
entry wraps a call boundary, where the host already treats EAX/ECX/EDX and
the XMM registers as clobbered and the callee-saved ones as kept; its entry
only aligns the stack, passes the arguments and cleans up as the function
did, so it saves nothing more.

**What a lohook entry keeps** (hooks_026g.py, `MACHINE_AREA`; since
2026-12-17). The flags and the eight registers (`pushfd`, `pushad`: the
Context's `Regs`), and the floating-point state one of two ways, by one save
routine and one restore that every entry calls (`machine_save`,
`machine_restore`):
- the light save, where the x87 stack is empty: xmm0..7, MXCSR (loaded back
  whole, its sticky flags too), the x87 control word, and the x87 status
  word, compared after the handler and, where the handler changed it (an
  engine function's float result, a conversion), loaded back with `fldenv`
  and every register empty, as it was. 60 TSC ticks an entry around an empty
  handler where `fxsave`/`fxrstor` took 288 (16 against 78 ns on a Ryzen 9
  5900X; `performance-026g.md`);
- the full save (`fxsave`/`fxrstor`, everything, as every entry did before):
  where the x87 stack's TOP is not 0 at the entry (the save's own test), at a
  site `x87_room` cannot clear, and for an `entry` (our own code's call).
The light save keeps no x87 register, so it needs an empty stack. TOP 0 is
an empty stack or a full one (eight values); `x87_room` rules out the full
one for each site when the entry is generated, from the original's code on
from the site: a push there bounds the stack's values by seven (compiled code
never overflows it), a call makes it empty (the ABI), a ret leaves at most a
float; a way on that reaches none of them, or calls a function that reads the
x87 stack first (a compiler helper, or one the walk cannot follow), leaves
the site with the full save. Not kept by the light save, and read by no
instruction of the game: the contents of the empty x87 registers (reading one
is a stack fault) and the x87 last-instruction and operand pointers (an x87
exception handler's; the game masks every x87 exception).
`check_hook_entry_026g.py` runs every generated entry against the entry as
generated before, in Unicorn, over random machines (x87 stacks of 0 to 8
values, both MXCSR settings), every Flow and a stub handler that writes
through the Context and works the SSE and x87 state: equal in everything
else; the stacks of eight values at a light save's site differ, as they
must, where the handler works the x87 stack.

## 4. Writing a patch, by the example

Patch 34: the input builder never asks the handler for commit_suicide, so
the input's suicide bit, which the simulation still reads, is never set. The
patch wraps the builder's last action query (spot) and, before it, sets the
bit when the key went down.

1. **The facts, once in the tables.** The site is a row of `sites_026g.tsv`
   (`input_builder.spot_query`, VA and kind and callee); the callee is a row
   of `engine_026g.tsv` with a `vostok` typed-signature column; any new field
   is a row of `fields_026g.tsv`. The **`vostok` types** the signature names
   are added to `vostok` once: `InputHandler` (a handle), `Action` (a newtype,
   so the game's unmodelled actions pass through), `ActionState` (an enum; an
   unknown value is a typed refusal, not a panic), `ActionMask::SUICIDE`.
2. **The module**, `rust/patches/src/suicide_key.rs`, `#![forbid(unsafe_code)]`:

   ```rust
   pub fn on_spot(spot: &OrigActionPresent, handler: &mut InputHandler,
                  action: Action, state: &mut Out<u32>) -> bool {
       if handler.action_state(Action::COMMIT_SUICIDE) == Some(ActionState::Down) {
           handler.add_actions(ActionMask::SUICIDE);
       }
       spot.call(handler, action, state)
   }
   ```

   No `Regs`, no pointer, no address, no `cfg`: it reads the handler, sets a
   bit, and asks the game's own function for the spot the site wanted.
3. **The declaration** (names only): `rust/patches/src/suicide_key.toml` with
   `[[hook]] site = "input_builder.spot_query"`, `handler = "on_spot"`;
   `pub mod suicide_key` in `lib.rs`.
4. **Build**: any build of the exe (it writes the generated files first;
   `python link_026g.py --generate` writes only them, for cargo in `rust/`).
5. **Check** (section 5).

## 5. The build and the checks

- **Generators** (run by every link, patch_026g.py's generate_sources; their
  files are not committed): engine_026g.py writes the `raw` layer
  (`raw_026g.rs`); hooks_026g.py writes the entries and shims from the TOML
  and lists the installs (with their owning patch) for patch_026g.py.
  link_026g.py links the arena; it builds the crate and runs the layer check
  first.
- **Overlap audit**: hooks_026g.py rejects two Rust hooks whose replaced
  spans overlap (each hook names its patch); the whole build's audit, across
  the asm and C installs too, is patch_026g.py's apply(): two writes over the
  same bytes stop the build (the self-test's test_writes and test_apply).
- **Sizes**: `python link_026g.py --sizes` prints each block's bytes and
  pages and, for `patches.code`, each patch's bytes from its symbols -- the
  budget a port reports before and after.
- **Tests**: `cargo test` and `cargo clippy --all-targets` in `rust/` (i686);
  the patch's own Unicorn check unchanged (`check_suicide_key_026g.py` runs
  the site to the reconvergence point against the original exe, which is the
  behavioural proof and handles the call-and-return shape); at a release,
  `selftest_026g.py`'s general rules derive every hook's checks from its
  declaration (the site's bytes, its branch to the generated entry, the
  entry's ABI, nothing aiming inside: test_writes, test_rust_hooks,
  test_rust_code, test_call_shapes) plus the engine, hooks-staleness and
  layer checks: a new patch adds no line to it.
- **The alignment probe** (`align_probe_026g.py`): Unicorn does not fault on a misaligned aligned-SSE operand. A check that imports it and calls `install()` has every Unicorn machine check each aligned-SSE memory operand our code runs (`.srp` to the arena's end) and reports the misaligned ones; `python align_probe_026g.py check_<patch>_026g.py <exe>` runs any check under it unchanged. `check_weapon_kit_026g.py` and `check_upgrade_preview_026g.py` have it built in.
- **The section guard** (`section_guard_026g.py`): the checks map every section readable, writable and executable, so a write into a constant of the code, or a jump into data, runs clean under Unicorn and faults in the game. `python section_guard_026g.py check_<patch>_026g.py <exe>` runs any check with the built exe's section protections watched and reports each write into a section that is not writable (by the emulated code, or by a stub of the check standing for the game) and each instruction run in `.srpd` or `.srpxd`. What it rightly reports: the writes `vostok/hook.rs` makes into the game's `.text` after VirtualProtect (patch 127's gates, patch 293's variants).
- **Not run in a game** until the owner plays it.

The generator regressions can also run alone in the dev shell, from
`client-patches`: `python -m unittest test_hooks_026g test_runtime_hooks_026g port.test_equiv_026g`.
They check forward/backward/wrapping calls, span decoding, multiple generated
Originals compiled and run on i686, and both equivalence-build subprocesses.
The self-test runs them too; `check_hooks_026g.py` also checks incoming flags
and Context flag edits through the generated lohook entries.

## 6. Porting an asm/C patch: the equivalence gate

`client-patches/port/equiv_026g.py` is **port-only tooling** (the owner,
"equivalence is only needed while we do the port"); the `port/` folder is
deleted once the last port lands. It builds the exe with the old patch (asm
or C, at a git revision) and the exe with the new Rust and runs each hook of
`port/equiv/<patch>.py` from the same input states in both -- the patch's
check cases, edge values, seeded random states, captured states -- comparing
the exit, the calls into the game and the memory written. It suits a port
that keeps the original's control-flow shape (a tail jump to the same
reconvergence). The holistic `call` hook wraps the original with
call-and-return instead, so a ported patch's fidelity is proven by its own
Unicorn check against the original exe (`check_<patch>_026g.py`), which runs
to the reconvergence point; the gate stays for shape-preserving ports and as
the porting model.

The equivalence gate may skip an out-pointer argument and a slot the game
never reads again (declared in the spec, with the proof cited), and a new
Rust patch that is not a port needs no spec -- its Unicorn check and cargo
tests are enough.

## 7. What a crate costs

The example's `patches.code` is about 190 bytes: the generated entry
(`RUST_CALL`), the shim, `OrigActionPresent::call`, and the weak
`memcpy`/`memset` the arena keeps one of. `core::fmt` is never linked (the
log takes pieces). `link_026g.py --sizes` gives the per-patch bytes.

## Voice hook additions

Patch 66 uses the same named-site declarations for five lohooks, a register-convention
call and two vtable pointer writes. The call adapter takes each argument from the
engine row's register or stack location, aligns the stack for Rust, and preserves
the nonvolatile registers. Pointer installs are generated and audited with code
installs. Void originals have a void Rust result. A lohook covering exactly one
`call rel32` replays a generated call to its original target, rather than copying
the displacement. Other relative-control-flow spans are still refused.

The engine generator supports scalar float arguments in XMM registers; voice
uses this for `cc_value<float>`'s minimum. The original game stack pointer is
`site_esp()` (raw's `Machine`): `Context::reg(Esp)` plus the entry's dispatch
slot and saved flags.

Voice policy is safe Rust in `voice.rs`; the Vostok boundary owns console storage,
live game snapshots, Scaleform values and the checked `voice-abi::Api` token.
The optional DLL has one versioned ABI shared with its Rust implementation.
The runtime supplies bounded byte comparison for LLVM-generated comparisons.
