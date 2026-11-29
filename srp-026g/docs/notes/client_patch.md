# Porting the srp client patch from 0.21d to 0.26g

Version scope: client 0.26g (build 2777, "0.26g0", linked 2015-01-15, no PDB) vs client 0.21d (build 2010, April 2014, PDB). Every address is a VA, image base 0x10000 in both; `.text` VA 0x11000 = file 0x400 in both.

Tags: **[V]** read in the exe/disassembly; **[I]** inferred. Patch-site status: **PROVEN** (0.26g VA + original bytes + the 0.21d site it corresponds to), **LIKELY**, **GUESS**.

Summary: the mutex patch ports 1:1 (PROVEN). One patch is 0.26g's own: two instructions of the battery rule (§3.9, written 2026-10-12, patch revision 3). The snapshot upload is still needed (the world is still frozen until the 0xE8 snapshot, and the client never sends its state); it ports with new addresses. Only 0x5D bytes of .text padding exist, so the upload code goes into a new PE section `.srp` (default) or over the dead `on_hash_mismatch` (fallback). The patcher, the assembly and a self-test are in `srp-026g/client-patches/` (reviewed against the disassembly 2026-10-12, §3.1–§3.5; not run live yet). The mode 3 battery patch is not needed: 0.26g serializes the next-battery time.

## Function map (`tools/re-kit/v026g/functions_matched.txt`)

- Made by `tools/re-kit/common/scripts/match_functions.py` (stdlib only, ~1 min): `python match_functions.py [--ref 021d --target 026g] [--stats] [--holdout 0.3 --holdout-from exact|tokens]`.
- Format: `<0.26g VA> <length> <0.21d name(s)>  # <confidence>; <method>: <details>; 021d <0.21d VA> len <0.21d length>`. `#` lines at the top are the header (format, counts, method legend). Hex without `0x`, like `v021d/functions.txt`.
- Hit rate: **22 478 of 35 070** distinct 0.21d functions (64 %); 16 956 **high**, 5 522 **medium**; weaker candidates are not written. 41 263 function starts found in 0.26g.
  - By method: exact bytes 9 807, exact shape 678, tokens 7 315, propagated 1 870, vtable 1 436, address order 1 372.
  - By area: Scaleform ≈ 93 %, STLport/boost/Bullet/OpenSSL high; **game code much lower** (survarium:: ≈ 30 %, network ≈ 18 %). 0.26g game code was recompiled with different settings: frame-pointer omission (`mov ebx,[esp+8]` instead of `push ebp; mov ebp,esp`), 16-byte function alignment with `int3` padding (0.21d is packed), different inlining. Library code (prebuilt) is byte-identical apart from relocations.
- Method (details in the script docstring): x86 length decoder → per-function normalized bytes, shape (prefix/opcode/modrm sequence), tokens (strings incl. `__FUNCSIG__` log strings, imports, RTTI vtables/type descriptors, later matched callees and globals). Passes: unique exact bytes, unique exact shape, reciprocal-best weighted tokens, propagation through matched pairs (instruction-aligned calls/pointers; call-sequence gaps need 2 agreeing callers), RTTI vtable slots, address-order gaps. Every non-exact candidate needs a structural check: shape similarity, or opcode-histogram cosine + instruction-count ratio (tolerant of the recompilation).
- Confidence:
  - **high**: exact bytes (≥ 6 insns) / exact shape (≥ 30 insns), or a strong signal plus structure ≥ 0.8 shape or (histogram ≥ 0.9 and size within ×0.75–1.33). Hold-out test (2 775 exact matches, 30 %, hidden from the hash passes): 2 680 recovered by the other methods, **1 wrong** (a high token match).
  - **medium**: one signal + a looser structural check. Hold-out on 222 hidden "≥ 2 unique strings" pairs (blocked from the token pass): 107 recovered by propagation/vtable/order, **0 wrong**. One wrong medium match was found by hand and fixed by tightening propagation (`game_world_core::clear` was given to 0.26g `new_game_state_history_item` 0x2D09C0); expect a few % of medium rows to be wrong, mostly where inlining differs.
- Function starts in 0.26g are heuristic (call targets, data pointers, int3-padding ends, tail jumps). A "length" runs to the next found start and can include an undiscovered neighbour.

## Exes used

- 0.21d original: `E:/sur-res-pro/downloads/v021d/extracted/game/binaries/x86/survarium.exe` (sha256 def82eea...). **Note:** `E:/ssrp/Survarium-0.21d-srp/binaries/x86/survarium.exe`, which `common/scripts/exes.py` lists as "original", is the srp-patched copy (same sha as `survarium_srp.exe`: mutex `EB 22`, cave filled, new tick). [V]
- 0.26g: `E:/sur-res-pro/downloads/v026g/extracted/Survarium/game/binaries/x86/survarium.exe` (12 894 840 bytes). Not modified.

## 1. Single-instance mutex — PROVEN

| | 0.21d | 0.26g |
|---|---|---|
| code | inline in `WinMain` 0x12644 | own function 0x124D0 (returns bool), same strings |
| mutex name | `survarium_or_its_installer_is_already_running` 0x7EB7B4 | same string at 0x9DAECC, pushed at 0x124D6 [V] |
| check | `cmp eax,0B7h` (ERROR_ALREADY_EXISTS) then `jne 0x1269E` (= OK) at **0x1267A** `75 22` | `cmp eax,0B7h` then `jz 0x12504` (= fail path) at **0x124F9** `74 09` [V] |
| patch | `75 22` -> `EB 22` | `74 09` -> `90 90` (fall through to `mov al,1; ret`) |

The fail path is the same message box (`%s or its installer is already running...`). Still needed: yes, if several clients must run on one PC.

## 2. Is the snapshot upload (option B) still needed? — yes

- **The world still freezes until the first snapshot.** [V] `game_world_core` ctor (0.26g, around 0x2D00B0–0x2D0136) sets, exactly like 0.21d 0x1CA5F8–0x1CA609:
  - +0x18FDD = server-mode argument (0.21d +0xC80D);
  - +0x18FDF = frozen = !(server_mode || replay) (0.21d +0xC80E), written at 0x2D0130;
  - `game_world_core::move` 0x2D2E40 returns at once while +0x18FDF is set (0x2D2E4A; 0.21d 0x1CCCB4);
  - only `game_world_core::deserialize` clears it (0x2D0FE7 `mov byte [edi+18FDFh],0`; 0.21d 0x1CAD89). It is reached from the 0xE8 handler (0x27BFF0), the 0.26g dynamic-info message (0.21d 0x53).
- **The client still never sends its state.** [V] `game_state_history_item::serialize` 0x324BE0 has three callers: `hash()` 0x325150 (CRC only), `game_world_core::on_hash_mismatch` 0x325A60 (debug compare of a server state, only with `-debug_hash_mismatch`) and the new `game_world_core::dump_game_state` 0x3285D0 (writes a file; string `survarium::game_world_core::dump_game_state`). None of them builds a packet.
- The hash report is still there: `try_send_all` 0x27CBF0 sends **0xDF** = `{u8 (event-horizon item time / 50), u32 crc}` (0.21d 0x46 had a u32 time), using `is_there_event_horizon_item` 0x2D1070, `event_horizon_history_item` 0x2D0B30 and `hash()` 0x325150 with the players-mask history at core+0x12280. [V] The CRC table generator 0x1C210 uses polynomial 0x04C11DB7, reflected, init/final 0xFFFFFFFF (boost crc_32, as 0.21d). [V]
- So a non-simulating srp still needs a patched client to obtain the first and the resync snapshots. The 0.26g snapshot message also changed (below), so srp's 0.21d forwarding needs work too.

### What changed around it [V unless tagged]

- Message ids moved. Server→client dispatcher `on_match_packet_received` **0x27A300** (FUNCSIG string 0xA08908; 0.21d 0x1A1520), jump table 0x27A738, ids 0xE3–0xF6 (20; 0.21d 0x50–0x59). Client→server ids 0xD8–0xE1 (10; 0.21d 0x40–0x47). Message-info tables: C→S 0x279A60 (table 0x279AE0), S→C 0x279B10 (table 0x279BF0); entries are `{u32, u16, u8 flags}` (0.21d `{u16, u8, u8}`); meaning of the fields not re-derived [I].

| 0.21d | 0.26g | evidence |
|---|---|---|
| C→S 0x40 connect | 0xD8 | `match_client::connect` 0x27A1B0 pushes 0xD8 |
| C→S 0x41 port probe | 0xD9 | 0xE3 handler 0x27B830 passes 0xD9 to `set_connection_ports` (vtbl+0xC) |
| C→S 0x42 ready | 0xDA | end of `network_client::on_match_ready`, 0x27AEAE |
| C→S 0x43 set-time reply | 0xDB | 0xE5 handler 0x27B570 (0x27B5E7); also sent by `try_send_all` 0x27CE7A after 0xE6, with three u16 |
| C→S 0x44 clock | 0xE1? | `try_send_all` every 1000 ms (0x27CE3E), empty [I] |
| C→S 0x45 input, new ones | 0xDC / 0xDD / 0xDE | not traced; 0xDE is built in 0x27EB90 [I] |
| C→S 0x46 hash | 0xDF | `try_send_all` 0x27CDC9, after `hash()` |
| C→S 0x47 leave (u32) | 0xE0 (**empty**) | `close_current_match` 0x27A790, send at 0x27A833 |
| S→C 0x50 ports | 0xE3 | state-0 case, 0x27B830 |
| S→C 0x51 static info | 0xE4 | state 1→2 case, 0x27B880: u8 flag, then a payload that goes through a decompressor (`[nc+0x4C]` vtbl+4) into a 0x578A0 buffer |
| S→C 0x52 set time | 0xE5 | 0x27B570: u8 sequence (window ±128 against `[nc+0x1F1C68]`), u16, u32 time → `game::set_time_in_ms`, reply 0xDB |
| — | 0xE6 | 0x27B770: two u16 timing values, sets `[nc+0x1F1C69]` (then 0xDB from `try_send_all`) |
| S→C 0x55 clock offset | 0xE7 | 0x27B7F0 → `floating_timer::set_offset` |
| S→C 0x53 dynamic info (snapshot) | **0xE8** | 0x27BFF0: u8 sequence (same window), **u8 compressed**; if non-zero the rest is decompressed into 0x8000 bytes first, if zero it is read as is; then `game_world_core::deserialize` 0x2D0B70 (string "--- THE VERY FIRST SYNCHRONIZATION ---"), whose item reader takes the u32 item time first |
| S→C 0x56 entered | 0xE9 | 0x27C5F0 → `enter_match` 0x2D1470 |
| S→C 0x57 left | 0xEA | 0x27C690 → `leave_match` 0x2D18A0 |
| S→C 0x54, 0x58, new ones | 0xEB–0xF5 | not traced (EB/EC, ED/EE, EF/F0, F1/F2 share handlers) |
| S→C 0x59 hash mismatch | **0xF6** | case 0x27A4F4; parsed only when `g_debug_hash_mismatches` (byte 0x1F1D32C) is set, else a log hint and skip |

- `network_client` grew: core pointer, match client and state moved from +0x7A00 / +0x7A08 / +0x7A1C to +0x1F1C40 / +0x1F1C48 / +0x1F1C64. `game_world_core` is now **embedded** in `pvp_match_core` at +0x1F8 (0.21d: a pointer at pvp+0x138).
- Packets: the `udp_match_packet` ctor 0x278D00 sets the write buffer at pkt+0x298 to `{allocator 0, data pkt+0x99, capacity 0x1FC, size 3}` and the writer at **pkt+0x2A8** (0.21d: pkt+0x284 `{0, pkt+0x7B, 0x208, 0x0C}`, writer +0x294). The datagram header looks 3 bytes long now [I: from the initial size]. Writing past the capacity still reallocates through a null allocator (`mutable_buffer::resize` 0x7AB30 → 0x7AB70).

## 3. Snapshot-upload port table

Status: **PROVEN** = 0.26g VA + original bytes [V] + the 0.21d counterpart; **LIKELY** = right place, one convention or meaning inferred.

### Patch sites

| what | 0.21d | 0.26g | original bytes (0.26g) → patch | status |
|---|---|---|---|---|
| mutex check | 0x1267A `75 22` | **0x124F9** `jz 0x12504` | `74 09` → `90 90` | PROVEN |
| default hash interval (full builds only, §3.6) | none (not in the 0.21d patch) | **0x27CC4F** `mov dword [esp+18h],64h` in `network_client::try_send_all` 0x27CBF0 | `C7 44 24 18 64 00 00 00` → `C7 44 24 18 32 00 00 00` (one byte, 0x27CC53) | PROVEN (the bytes and what reads them); the effect is not tried live |
| first-sync hook (before the ready send; ebx = network_client) | 0x1A27A8 `lea esi,[ebx+7A08h]` in `on_match_ready` 0x1A25CC | **0x27AEA1** `mov ebx,[ebx+1F1C48h]` in `on_match_ready` **0x27AA20** (then `mov esi,[ebx]` … `push 0DAh; call [edx+18h]`); returns to 0x27AEA7 | `8B 9B 48 1C 1F 00` → `E9 rel32 90` | PROVEN |
| request hook (0x59 / 0xF6 without the debug flag) | 0x1A16B1 `mov edi,[g_log_filter_tree]`, edi = nc | **0x27A505** `cmp byte [1F1D32Ch],0` (the `g_debug_hash_mismatches` test, one instruction earlier than in 0.21d so the debug branch becomes unreachable); esi = nc, ebx = reader, edi = 0 | `80 3D 2C D3 F1 01 00` → `E9 rel32 90 90` | PROVEN |
| request done (skip payload, return) | 0x1A1721 | **0x27A5AB** `mov edx,[ebx+8]; add edx,[ebx]; mov [ebx+4],edx; jmp 27A6FCh` | `8B 53 08 03 13 89 53 04 E9 44 01 00 00` (unchanged) | PROVEN |
| code cave | 501 zero bytes after .text at 0x6A1E0B (0x185 upload + 0x70 batteries) | **only 0x5D zero bytes** after .text (0x86F5A3–0x86F5FF; .rdata's raw data starts right after): too small. Cave = **`game_world_core::on_hash_mismatch` 0x325A60**, 0x47B bytes of code + 5 int3 (FUNCSIG "void __thiscall survarium::game_world_core::on_hash_mismatch(class vostok::network_core::buffer_reader)"). Its only reference is the `call` at 0x27A632 inside the debug branch (no pointer to it, no other branch into it: full-.text sweep) | sha256 of 0x325A60..0x325EDF = `f757a414…040c`; 47 base relocations inside, disabled by the patcher | PROVEN (dead once the request hook is in) |

The default cave is now a new section, which keeps `on_hash_mismatch` intact; the overwrite in the table above is the `--cave=hash-mismatch` fallback (§3.3).

### Functions and data the injected code uses

| role | 0.21d | 0.26g | convention (0.26g) | evidence | status |
|---|---|---|---|---|---|
| item serializer | `game_state_history_item::serialize` 0x1FDE3E (eax = item, push mask, push &writer, ret 8) | **0x324BE0** | **stdcall(item, writer*, mask), ret 0Ch** | called from `hash()` at 0x3251D7 with the same scratch writer; ends `ret 0Ch`; writes the u32 mask, then `player_history_item::serialize` … | PROVEN |
| `hash()` | 0x1FE15A | 0x325150 (eax = item, push &masks, ret 4) | | same 0x8000 alloca, writer layout, mask walk, CRC; cache at item+0xC0BB4 / +0xC0BB8 (0.21d +0xB993C / +0xB9940) | PROVEN |
| buffer write | `buffer_writer::w(writer*, src, n)` 0x155EBE, ret 0Ch | **0x7AC10** | **push src; push writer*; edi = n; ret 8** | `resize` 0x7AB30 (eax = mutable_buffer), then `memcpy` 0x424580; the only small function with that call pair | PROVEN |
| stack probe | `__alloca_probe_16` 0x2B3F00 | **0x424CA0** | eax = size | CRT code; used by `hash()` at 0x325182 | PROVEN |
| has event-horizon item | `pvp_match_core::is_there_event_horizon_item` 0x1DCBE6 (eax = pvp) | **0x2D1070**, now on the core (eax = **core**) | → al | same tests (head, server-mode flag, time window); `try_send_all` calls it at 0x27CD7A before 0xDF | PROVEN |
| event-horizon item | `game_world_core::event_horizon_history_item` 0x1CAB13 (eax = core) | **0x2D0B30** (eax = core) | → eax | server mode → newest; else walks back from the newest while time > horizon | PROVEN |
| initial item builder | `game_world_core::serialize` 0x1CA765 (called at 0x1A26CF) | 0x2D04F0 (esi = core), called at 0x27AD15 in `on_match_ready` | | new item 0x2D09C0, world serialize 0x2D2570, append at the tail | PROVEN |
| match client | `[nc+0x7A08]`, vtbl +0x18 `new_packet(id)`, +0x1C `enqueue(pkt)` | **`[nc+0x1F1C48]`**, vtbl +0x18 = 0x279FE0 (→ 0x37A0E0), +0x1C = 0x27A2A0 | thiscall, one stack arg | `match_client@survarium` vtable 0xA08864; same calls in `on_match_ready` / `try_send_all` | PROVEN |
| core | `[[nc+0x7A00]+0x138]` | **`[nc+0x1F1C40]` + 0x1F8** | | `try_send_all` 0x27CC76 / 0x27CD66, `on_match_ready` 0x27AD0D, 0xE8 handler 0x27C0C9 | PROVEN |
| network state | `[nc+0x7A1C]` == 2 | **`[nc+0x1F1C64]`** == 2 | | every state test in the dispatcher | PROVEN |
| newest history item | `[core+0x2678]` | **`[core+0x2FC0]`** (oldest +0x2FBC, count +0x2FB8) | | 0x2D04F0 appends there; 0x2D0B30 returns it in server mode | PROVEN |
| players-mask history | core+0x5ED0, head +8, node {+4 next, +8 mask, +0xC time} | **core+0x12280**, same node layout | | `hash()` mask walk; `try_send_all` 0x27CD8A | PROVEN |
| item time | item+0xB9938 | **item+0xC0BB0** | | `hash()`; item deserialize 0x324DA0 | PROVEN |
| packet writer | pkt+0x294 | **pkt+0x2A8** | | ctor 0x278D00; every 0.26g send (`lea esi,[ebx+2A8h]`) | PROVEN |
| carrier message | C→S 0x47 (leave, u32), reliable, unordered | **C→S 0xE0** (leave, **empty**), info `{0xFFFFFFFF, 500, 0x9F}` like 0xD8 / 0xDA: reliable (resent every 500 ms until acked), plain, fixed length 0 | | 0x27A833; table 0x279AE0; send path §3.2 | PROVEN (a non-empty 0xE0 leaves the client intact, alone in its datagram) |
| chunk size | 480 (12 + 1 + 8 + 480 ≤ 508) | 480 (3 + 1 + 8 + 480 = 492 ≤ 0x1FC; 16 bytes left for tail ack bytes) | | packet capacity 0x1FC, initial size 3, id written by `construct_packet` 0x3780B1, no x byte for flags 0x9F (0x3780E5) | PROVEN (§3.2) |
| packet pool | — | `[[nc+0x1F1C48]+0x578B0]`: +0x30 packets in use, +0x34 capacity = **256** | | `new_packet` 0x37A0E0, allocator 0x279D80, pool built at 0x378A77 with 0x2C000 bytes / 0x2C0 | PROVEN |
| packet flags | — | pkt+0x98 = 0x60 from the ctor: bit 5 single message, bit 6 may be joined | | 0x278D98, 0x3FCA86, 0x3FCAD5 | PROVEN |

### 3.1 Review of the injected code (2026-10-12) — PROVEN unless tagged

`snapshot_upload_026g.asm` was read instruction by instruction against the original 0.26g exe (`dis.py 026g`). The numbered list at the end of the .asm file repeats this per line.

| what the code relies on | read at | result |
|---|---|---|
| `serialize` is stdcall(item, writer*, mask) | 0x324BE0 `push ebx; mov ebx,[esp+0Ch]` (writer), `push ebp; mov ebp,[esp+0Ch]` (item), mask read at 0x324CB1, `ret 0Ch`; `hash()` pushes mask, &writer, item (0x3251D1) | right; saves ebx, ebp, esi, edi |
| scratch writer layout | `hash()` 0x32518A..0x3251B0 | `mutable_buffer {0, esp, 0x8000, 0}`, writer `{+0 0, +8 0, +0xC 0, +0x10 0xFF, +0x14 &buffer}`: same |
| players mask for the item | `hash()` 0x325197..0x3251CE: head `[masks+8]`, node +0xC time, +4 next, +8 mask | same walk; `hash()` reads address 8 when the list is empty, the patch passes mask 0 |
| `buffer_writer::w` | 0x7AC10: writer = `[esp+8]` after one push (last pushed), src = `[esp+10h]`, n = edi, `ret 8` | right; edi is only read; saves ebx, esi |
| `_alloca_probe_16` | 0x424CA0 (tail-jumps to `_chkstk` 0x429F20) | only eax and esp change; `hash()` takes the buffer from esp the same way |
| `is_there_event_horizon_item` / `event_horizon_history_item` | 0x2D1070 / 0x2D0B30, called with eax = `[nc+1F1C40h]+1F8h` at 0x27CD66..0x27CD85 | eax in, al / eax out; esi and edi survive |
| `new_packet` / `enqueue` | vtbl+0x18 = 0x279FE0 → 0x37A0E0 (`ret 4`, packet in eax); vtbl+0x1C = 0x27A2A0 (`ret 4`) | thiscall with one stack argument; esi, edi survive |
| packet writer | ctor 0x278D9F..0x278DD7: buffer at pkt+0x298 `{0, pkt+0x99, 0x1FC, 3}`, writer pkt+0x2A8 with +0x14 → the buffer | right |
| ready hook 0x27AEA1 | 0x27AE9A `mov byte [ebx+1F1C68h],0FFh` just before: ebx = network_client. After it the function reloads esi, edx, eax and pops edi; no flags are used | `pushad`/`popad` around the upload, then the replaced `mov ebx,[ebx+1F1C48h]`, then `jmp 27AEA7h`. The 6 bytes hold no relocation |
| request hook 0x27A505 | 0x27A300: ebx = reader (`[ebp+0Ch]`), esi = network_client (`mov esi,ecx`). Jump table 0x27A738 entry 19 = 0x27A4F4, which skips the payload when state ≠ 2 and **falls into 0x27A505 in every state** | the cave tests state == 2 itself; it ends at 0x27A5AB (reader := end, then the common exit 0x27A6FC, which uses ebx and ebp only). The 7 bytes hold one base relocation (0x27A507): the patcher disables it |
| thread | both sites are followed by the client's own `new_packet`/`enqueue` on the same object (0x27AEAE; the 0xE5 handler sends 0xDB at 0x27B5E7 from the same dispatcher) | the upload runs where the client itself sends |
| nothing else enters the replaced bytes | linear disassembly of both functions, the jump table, and a brute-force scan of `.text` for rel8/rel32 branches and pointers into 0x27AEA2..0x27AEA6 and 0x27A506..0x27A50B (`selftest_026g.py`) | none |

Fixed or added in the review:
1. **Never joined.** Each chunk packet gets `and byte [pkt+98h],0BFh` (§3.2).
2. **Pool guard.** The upload is skipped unless `chunks + packets in use + 16 ≤ pool capacity` (§3.2).
3. **Rebase safe.** The code has no absolute operands; the patcher disables the base relocation under the request hook (the draft only did so inside the overwritten function). The image has no ASLR flag (DLL characteristics 0x8000 in the original, 0x8100 with NX_COMPAT, file characteristics 0x122), so a rebase happens only if 0x10000 is taken.
4. The 0xF6 request must carry **one payload byte** (§3.4); the draft said "any payload".

Limits that stay: a world over 0x8000 bytes asserts in `mutable_buffer::resize` (0x7AB70, null allocator), exactly as the client's own `hash()` does every 100 ms, so the patch adds no new failure there. Since patch 98 (section 3.66) both buffers are 0xF000 bytes.

### 3.2 The carrier: C→S 0xE0 with a payload — PROVEN from the send path

Every C→S id is fixed length (transport.md §4), so no id carries a length; 0xE0 (leave, length 0) is kept because a real leave is told apart by being empty, and it is reliable (lifetime ∞, resend 500 ms). What the client does with a 0xE0 packet that has a payload:

- **Build.** `construct_packet` 0x378080 appends the id byte and, only for flags 0x40/0x20, a placeholder x byte (0x3780E5). 0xE0 has flags 0x9F: the packet is `3 header bytes, E0`, then whatever the caller writes. Nothing checks the size against the id's fixed length on the way out.
- **Enqueue.** `enqueue_impl` 0x3FCE30 touches the x byte only for ordered/unique ids, then links the same packet object into the connection's queue. No copy, no split (the splitter 0x3F9D00 is only in `enqueue(id, reader, size)` 0x3FD060, which the patch does not use).
- **Size.** `send_queued_packets` asserts only when the packet is over 0x1FC bytes (0x3FC310). A chunk packet is 3 + 1 + 8 + 480 = **492**.
- **Tail ack bytes.** `free = 0x1FC − size` (0x3FCA27); the client appends `min(wanted, free)` ack bytes (0x3FCA35..0x3FCA4B; wanted = (depth − 7 + 6)/7 ≤ 17, 0x3FC27E..0x3FC2AA). With 16 bytes free a chunk datagram can carry all but the 17th; when some did not fit, one extra keep-alive datagram with the full set follows the flush (0x3FCBCD..0x3FCBF4). The send completion handler removes the ack bytes from the packet again (0x3FAFE9: resize by −n), so a resend starts from 492 bytes.
- **Single datagram.** With no joined follower (`[pkt+4] == 0`, 0x3FB970) the packet's own buffer is sent: header filled in place by 0x3FB390, F = 0 because bit 5 of pkt+0x98 is set (0x3FB41A). **So the server receives `seq rseq ack0 E0 <payload> [tail ack bytes]`, single format.**
- **Joining.** Only with `-join_net_messages` (0x3FCA57..0x3FCA7D), and only when the first packet (0x3FCA86) **and** the candidate (0x3FCAD5) have bit 6 of pkt+0x98. The ctor sets 0x60 (0x278D98). The patch clears bit 6 on its packets, so a chunk is never the head of a joined datagram and never joined into one, whatever the option says. Bit 6 is tested nowhere else in `.text` (only these two `test byte [reg+98h],40h` exist); the low nibble of the byte is an in-flight counter (0x3FB2A4, 0x3FAFBE) and bit 4 "queued" (0x3FCEC4), both untouched.
- **Burst size.** A snapshot is at most 0x8000 bytes = **69 chunks** (0.21d worlds were 11–14 KB = 23–30); since patch 98 (section 3.66) 0xF000 bytes = **128 chunks**, which the u16 offset and total hold and the pool guard below still lets through with up to 112 packets in use. Three limits apply, all satisfied by one upload:
  - send window: the client sends while its next seq is 1..127 ahead of the newest acked (0x3FC2C3..0x3FC2FB); the rest of the queue is put back (0x3FCB81) and goes out on a later pass, nothing is lost;
  - unacked limit: ≥ 256 packets on the unacked list disconnects (0x3FC146). Only reliable packets count (0x3FB620);
  - **packet pool (new finding):** game-side packets come from a 256-packet pool (0x378A77: 0x2C000 bytes / 0x2C0) and stay out of it until acked or expired. `new_packet` 0x37A0E0 does not check for an empty pool: 0x279E8D asserts and returns 0, and `construct_packet` then writes to a null packet. So a burst that empties the pool **crashes** the client. The patch reads the pool's use count (`[pool+30h]`, compared with `[pool+34h]` by the client itself at 0x279D87) and skips the upload unless `chunks + in use + 16 ≤ capacity`. Since every unacked packet is a pool packet, this also keeps the unacked list under 256.
  - Pacing is therefore not needed for one upload. The server must not ask again before the previous upload is complete or about a second old (§3.4), or the guard will skip the new one.
- **Alternative carriers considered:** none is better. All ten C→S ids are fixed length and plain; 0xD8/0xD9/0xDA/0xDE are also reliable but have live meanings with non-zero lengths (a chunk could equal a real message's length), and the send-once ids would lose chunks. 0xE0's real form is the only empty reliable one.

### 3.3 Cave placement — section by default

**`--cave=section` (default).** A new section holds the upload code; `on_hash_mismatch` stays intact.

| header item | original | patched |
|---|---|---|
| NumberOfSections | 7 | 8 |
| section table | ends at 0x328; 216 zero bytes to SizeOfHeaders 0x400 | entry 8 at 0x328: `.srp`, VirtualSize = code size (0x1A4), RVA **0xA415000** (VA **0xA425000**), raw 0xC4AA00 size 0x200, characteristics 0x60000020 (code, execute, read) |
| SizeOfImage | 0xA415000 | 0xA416000 |
| SizeOfCode | 0x85E600 | 0x85E800 |
| security directory (file offset, size) | 0xC4AA00, 0x1878 | **0xC4AC00**, 0x1878 |
| CheckSum | 0xC5A7B2 | recomputed (imagehlp agrees) |
| DllCharacteristics | 0x8000 | 0x8100 (+ NX_COMPAT, every build but `--cert-only`) |
| file size | 12 894 840 | + 0x200 |

- **NX_COMPAT** (2026-11-07). The exe opts in to DEP. On macOS, Wine maps a 32-bit
  image without it as executable memory, and Metal then crawls: minutes before the
  first frame on macOS 26+ (DXMT issue #161). With the flag, Windows enforces DEP for
  the game and Wine does too: none of our patches allocates or writes executable memory
  at run time (`.srp`/`.srpx` are executable sections of the image), and the Mac runs
  (local matches against srp, lockstep held) used it. NX_COMPAT also turns off Windows'
  ATL thunk emulation, which the game does not use as far as known. Before the release
  that ships it: one run on Windows and one on Linux, and a line in its notes.

- **The Authenticode blob.** The attribute certificate table is found by the **file offset** in the security data directory and is the last thing in the file (0xC4AA00 + 0x1878 = file size), right after `.reloc`'s raw data. The new section's raw data must follow `.reloc` (sections are contiguous in the file), so the blob moves 0x200 bytes towards the end and the directory's offset follows it; it stays 8-byte aligned and last, as the PE format asks. Its bytes are unchanged.
- **Why it must stay readable.** At start `vostok::crypt::verify_sign` 0x13310 calls `CryptQueryObject(CERT_QUERY_OBJECT_FILE, own path, CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED 0x400, CERT_QUERY_FORMAT_FLAG_BINARY 2, …, &store, &msg, …)` (0x13336..0x1335B), then looks up "survarium.com" in that store and uses the certificate's key on the resources.db file table (§0; the default build skips that check since revision 12, §0.1, but still opens the store and finds the certificate first: verify_sign returns 1, a failure, at 0x1342F when `CryptQueryObject` fails). Dropping the blob would stop every start.
- **A changed file does not break it.** `CryptQueryObject` only extracts and decodes the PKCS#7 blob; it does not compare the Authenticode hash with the file (that is `WinVerifyTrust`; the exe has no `WinVerifyTrust`/wintrust or imagehlp checksum import, its only use of the signature is this `CryptQueryObject`). PROVEN two ways: the cert-only build already runs (§0), and `selftest_026g.py` makes the client's exact call on each built file: the store opens and the survarium.com certificate (1545 bytes, sha1 4b330026…eea6) is byte-identical to the original's, for the section, hash-mismatch and cert-only builds.
- **Relocations.** `.reloc` is untouched except the one entry under the request hook (0x27A507 → type 0). The new code needs none.
- **Risk, LIKELY harmless:** whether anything in the client minds an 8th section (a packer or anti-tamper check of its own image). None was seen: no code reads its own section table apart from the CRT/TLS startup (not searched exhaustively). If the section build misbehaves live, use the fallback.

**`--cave=hash-mismatch` (fallback).** As the draft: the code overwrites `game_world_core::on_hash_mismatch` 0x325A60 (0x47B bytes; unreachable once the request hook replaces the debug test), the rest becomes int3, the 47 relocations inside it and the one under the hook are disabled. No header change except the checksum. Loses the `-debug_hash_mismatch` compare.

### 3.4 Wire format for the server

**C→S 0xE0.** Flags 0x9F: plain, reliable, no x byte, fixed length 0 in the client's table.

| datagram | bytes after the id | meaning |
|---|---|---|
| single (F = 0) | none | a real leave (`close_current_match` 0x27A828) |
| single (F = 0) | `u32 item_time, u16 offset, u16 total, data[n]` with `n = min(480, total − offset)`, so 9..488 bytes | a snapshot chunk from a patched client |
| multi (F = 1) | none (take length 0, as the table says) | a real leave; a chunk never appears here (its packet cannot be joined, §3.2) |

- In a single datagram the message is everything between the id and the tail ack bytes (transport.md §3.1), so the server knows the length: 0 = leave, otherwise a chunk. Accept a chunk only if `offset % 480 == 0`, `offset < total ≤ 0x8000` (0xF000 since patch 98) and `length == 8 + min(480, total − offset)`; ack the datagram in any case.
- A chunk is resent every 500 ms until acked, and 0xE0 is plain (no transport dedup): drop duplicates by `(item_time, offset)`. Chunks can arrive in any order (the client sorts its send queue, transport.md §2.5, and UDP reorders): place each by its `offset`.
- When `total` bytes are present, the body is exactly what `game_state_history_item::serialize(mask)` wrote: `u32 active_clients_mask`, the player blocks, then the six u16-prefixed blobs (match.md §3). Its boost CRC-32 is what 0xDF reports for that item. The 0xE8 to send is `u8 generation, u8 0, u32 item_time, body`.
- Two uploads of one client never interleave within one `item_time`; a new request can produce a new `item_time` while old chunks are still being resent, so key the reassembly by `item_time`.

**S→C 0xF6 = "upload your event-horizon state".** 0xF6 is unique and variable length: `F6 <unique id> <payload>`, and the length getter rejects an empty payload (0x2799C1: `ok = remaining > 0`; a failed parse drops the whole datagram, transport.md §2.3). **Send one payload byte, `00`.** The hook ignores the payload. Send it only to patched clients (a stock client skips it and logs a hint).

The request is silently not answered when:
- the client is not in state 2 or has no match core yet;
- `is_there_event_horizon_item` is false: no history, or the event-horizon item came from a snapshot (item+0xC0BB9), or it is younger than the horizon (0x2D1070). So right after a 0xE8 the client has nothing to upload until its simulation passes the snapshot's time by the horizon (`max_ping_time_in_ms` + 250 ms);
- the pool guard skips it (§3.2).

Server rules: one request per client at a time; wait for the upload to complete or about 1 s before asking again; keep acking during the burst (up to 69 datagrams, 128 since patch 98, then resends after 500 ms).

**A tick's world (patch 211, since 2026-11-26).** A game of patch 211 keeps every world `hash()` (0x325150) serializes, the last 32 ticks, and takes a 0xF6 of two bytes, `01 <tick>` (the tick's time / 50, modulo 256), as "upload your world of that tick": the same chunks, with that tick's `item_time`; with no such world held, or no room in the packet pool for its chunks, it does what it does for `00`. It says so with the bit 0x04 of its 0xD8 debug byte (0x86, 0x87 with `-debug_hash_mismatch`; the late join's `connect_capability`). An earlier game's message check refuses a 0xF6 of two bytes (`srp_validate::messages`): send one only to a game that said so. The code, the ring and its check: `../../client-patches/README.md`, "The world of a tick"; why: `desync_capture.md`.

Code (added 2026-10-12): `crates/survarium/src/v026g/match_msgs/upload.rs`
(`Chunk::parse` with exactly these checks, `Reassembler` keyed by
`item_time`, `split` = what the patch sends); the request is
`ServerMessage::UploadRequest`. Since patch 98 `MAX_TOTAL` is 0xF000 (the last
chunk at 0xEE20, 480 bytes). The last chunk of a full 0x8000-byte world
starts at 0x7F80 and has 128 data bytes.

**First sync.** In `on_match_ready`, after `game_world_core::serialize` 0x2D04F0 built the initial item and before 0xDA, the client uploads `[core+2FC0h]` unasked. The chunks are enqueued before 0xDA; do not rely on their order on the wire.

### 3.5 Build and self-test (`srp-026g/client-patches/`)

- `snapshot_upload_026g.asm` → `nasm -f bin -DCAVE=0xA425000 … -o snapshot_upload_026g.section.bin` and `-DCAVE=0x325A60 … -o snapshot_upload_026g.hash-mismatch.bin` (433 bytes each = 420 cave + 6 + 7 hook bytes; both checked in).
- `patch_026g.py <survarium.exe> <out.exe> [--cave=section|hash-mismatch] [--cert-only] [--bin=<file>]`, or `<survarium.exe> --check …` (everything in memory, nothing written). It checks the exe sha256 (`ac33d993…f153`), each site's original bytes, the free section table entry and the file layout (section mode) or the function's sha256 (hash-mismatch mode), and refuses a .bin assembled for the other cave. `--cert-only` output is byte-identical to the `survarium_srp.exe` installed in step 0.
- (Later patches change these counts and hashes: §3.7, §3.8, §3.9 and §6 each name their own. With all of them, revision 3, the self-test counts 61 bytes in 17 ranges for the section build and 1220 in 60 for hash-mismatch; with §3.10, revision 4, 67 in 19 and 1227 in 62. The cert-only output is no longer the installed `survarium_srp.exe`, which is a full build since the morning of 2026-10-12.)
- `selftest_026g.py` builds the three variants into `srp-026g/target-a4/scratch/` and checks each: PE re-parse (sections aligned and contiguous, SizeOfImage, data directories, certificate table last and identical); every byte outside the intended ranges equals the original (section build: 40 changed bytes in 12 ranges below the old end of file, plus the 0x200 new bytes; hash-mismatch: 1199 bytes in 55 ranges; the counts include the checksum's bytes that happen to differ); no active relocation under rewritten bytes and the rest of `.reloc` untouched; ndisasm of the cave and hooks (every direct branch inside the cave or to one of the 7 external addresses, the two indirect calls are `[eax+18h]` / `[eax+1Ch]`, both entries start with `pushad`); no branch or pointer into the hooks anywhere in `.text`; imagehlp's checksum equals the header's; the client's own `CryptQueryObject` call still yields the survarium.com certificate; the hash interval site (§3.6) is `mov dword [esp+18h],32h` in the full builds and the original in `--cert-only`. **All checks pass (2026-10-12, again with §3.6).** Nothing was run or installed; the builds in the scratch folder are for inspection only.
- Not tested: the code itself running (needs a 0.26g match server to reach `on_match_ready`).

### 3.6 Default hash interval 100 → 50 ms (added 2026-10-12) — PROVEN bytes, not run live

- **Why.** A stock client sends its world hash (0xDF) when `last_sent + interval <= now` on the 50 ms grid, with interval 100: every second tick, on a phase of its own that is drawn again at each 0xE5 (match.md §14). Two clients on opposite phases never send a hash for the same tick, and the match server trusts a world only when two clients named its tick: worlds are compared only at the tick of an upload that happens to fall on the other client's ticks (about one upload in two; the others are not trusted), a client out of step is found late, so the end by the mode's rule and the results come late or not at all. With 50 every client reports every tick, so there is no phase.
- **Where.** `network_client::try_send_all` 0x27CBF0, the one-time block guarded by bit 0 of 0xA2B3940: `lea ecx,[esp+14h]` / `push ecx` / `mov esi,0AA19F8h` (the option object of `-hash_check_interval_in_ms`) / **0x27CC4F `mov dword [esp+18h],64h`** / `call 0x141B0` / `mov edx,[esp+14h]` / `mov [0A2B393Ch],edx`. After the push `[esp+18h]` is the variable whose address was pushed: the instruction stores the default, and 0x141B0 writes over it only when the key was given (it returns at 0x141CA without touching `[ecx]` when 0xDDF20 finds no value). [V]
- **Patch.** `C7 44 24 18 64 00 00 00` → `C7 44 24 18 32 00 00 00`: the imm32's low byte at VA 0x27CC53 (file offset 0x26C053), `64` → `32`. Full builds only (`--cave=section` and `--cave=hash-mismatch`); `--cert-only` is unchanged and still byte-identical to the installed `survarium_srp.exe`.
- **Checked** (the self-test repeats each): no base relocation covers the immediate (the nearest are at 0x27CC40 and 0x27CC4B, the two absolute operands before it); no branch of the function lands inside the instruction; the static 0xA2B393C has one writer (0x27CC60) and two readers, both the same `last_sent + interval` gate (0x27CD2E and 0x27CD58); the option object 0xAA19F8 is named only at 0x27CC4A and at its registration 0x853F50, so nothing else holds or reads this default. [V]
- **Without the patch:** start every client with `-hash_check_interval_in_ms=50` (LIKELY syntax, as `-server=`; not tried live). The key still wins over the patched default.
- The match server logs "… opposite hash phases …" when it sees the starved state (match.md §13).

### 3.7 Minimum video-memory startup check

The full patch includes the one-byte bypass already used by `play_skhid.sh`.
Verified against the original build 2777 executable (sha256 checked by the
patcher) and its disassembly:

- VA **0x106411**, file offset **0xF5811**: `73 0F` (`jae 0x106422`) becomes
  `EB 0F` (`jmp 0x106422`). The preceding `cmp ebx,0x14000000` compares the
  detected video-memory size against **320 MiB**. The skipped path pushes
  320 and a warning string, then calls 0x113580. [V]
- The target at 0x106422 returns the original detected size from EDI:EBX
  in EDX:EAX. The zero/unknown-size path at 0x1063F1 still returns
  0x14000000. Neither the measurement nor the fallback is changed. [V]
- This bypasses the startup rejection for a low reported VRAM size; it does
  not increase memory or replace the allocator launch options.
- **Who is affected** (read in the exe, 2026-10-12, not run): for a size of 320 MiB or more, and for a size that cannot be detected (0, answered as 320 MiB at 0x1063F7), the original `jae` already went to 0x106422, so the patched exe does there exactly what the original does. Only a detected size under 320 MiB takes another way: the original stops in 0x113580 (it formats the text and never returns), the patched one returns the size. The function's one caller (0xE9C3F) stores the size (0x1B3A1F0, 0x1B3A1F8) and then has a check of its own, 0xE9D26..0xE9D47: under the minimum it holds at `[esp+28h]`, which is 320 MiB again (0xE990A), it stops with "Not enough video memory to run Vostok Engine v1.0". So by the code a card under 320 MiB is still stopped, with that other text, unless that second check does not see it; this was not tried. The size goes to the memory statistics, a log line and one initializer (0x15583 → 0x13C40) and to nothing of a match's world.
- Applied to `section` and `hash-mismatch` builds, before the existing PE
  checksum update. `--cert-only` stays unchanged. The self-test checks the
  branch target, unchanged return paths, exact changed byte, relocation
  coverage, and rejection of unexpected instruction bytes.

### 3.8 Embedded default login server (optional)

`patch_026g.py --server=host:port` embeds a login address in either full
build. `make_client_026g.py` supplies its existing `--server` argument to
this patch and omits `-server=` from the generated full-build launch line.
Without an embedded address, the old behavior is unchanged. Cert-only
builds retain the old behavior too.

- Original path: `game::on_base_resources_created` reads the `server`
  option at 0x1EAE5F, then checks `replay` at 0x1EB0A4 if it is absent.
  Only when both are absent does `jz` at 0x1EB0AB reach the fatal error at
  **0x1EB25B** (`push 0x9FA990; call 0x113580`). [V]
- Replace those ten error bytes with a relative jump and five NOPs. The
  hook enters `default_server_026g.asm`, appended after the unchanged
  420-byte snapshot code in either cave. Its assembled stub is 51 bytes;
  the patcher appends the validated ASCII address and NUL. [V]
- The stub initializes the parsed `server` key at **0xA9C550**: copy to
  its existing 512-byte buffer, update the end pointer at +4 excluding
  NUL, and set the type at +0x224 to **4 (`type_string`)**. It jumps back
  to **0x1EAE2D** to rebuild the temporary string (begin, end and buffer
  limit), then the original `is_set_as_string` call at 0x1EAE5F fills it
  and selects the normal startup path. ECX, EDX,
  ESI and EDI are saved/restored; EBX and EBP are untouched. [V]
- Both the string and key are located relative to call/pop; the return
  jump is also relative. No injected absolute pointer needs relocation.
  The original hook's push operand relocation is neutralized by the
  existing range logic.
- Input investigation: filling only the temporary stack string and jumping to
  0x1EAE90 left the parsed key `type_unset`. That draft displayed the
  login screen but did not accept typing in manual tests; supplying an
  explicit `-server=` restored input. Initialize the key and re-enter
  the original option read instead. This is an observed correlation; the
  downstream cause of the typing failure has not been established. No
  direct keyboard use of this key was found. In the controlled A/B retest
  on 2026-10-12, both the original fallback and the corrected fallback
  accepted typing with the same shell launcher and Wine prefix. Only the
  fallback payload and PE checksum differed. The absent-key explanation
  is therefore unsupported; the original input failure remains unreproduced.
- Re-entry regression: 0x1EAE47 skipped the `lea edx,[ebp-0x288]` that
  sets the temporary string's buffer limit, then stored the stale EDX
  at +8. An execution harness using the original startup instructions
  reproduced the wrong limit; returning to 0x1EAE2D fixes it. This is a
  separate proven defect, not an established cause of the input failure.
- Explicit server values (including malformed ones) and replay selection
  remain untouched. Only the login address is embedded: the TLS login
  reply supplies the lobby address, and the lobby supplies the match
  address (`login_chat.md` sections 2 and 4.1).
- Hostnames are at most 63 ASCII bytes (the login host field is 64 bytes
  including NUL), and ports are 1..65535. The self-test checks both caves,
  a normal address and the maximum length, and the unmodified variants.
  Byte/disassembly checks cover all seven variants. A native 32-bit
  execution harness verifies both caves, normal/max-length addresses,
  rebasing, buffer bounds, key type and register/stack preservation.
  Sixteen further cases execute the original startup and key-read code
  for both caves and address lengths, covering fallback, explicit server,
  replay, and both options together, including the stack buffer limit.
  Under Wine Staging 11.8 / DXVK 3.1.1, the section build was launched
  through the existing shell launcher with `-server=` removed; the user
  confirmed the final revision-2 build accepts input. Lobby handoff and match
  entry were not separately verified.

### 3.9 The battery rule: two instructions become nops (written 2026-10-12, patch revision 3) — PROVEN bytes, the handler run outside the game, not run live

- **Why.** match.md §26: the rule's completion (the time at +0x15C, the "containers can be used" byte at +0x160) is not serialized, a rollback of the completing tick leaves it set, and the tenth battery cannot be put in again; the containers are closed for the rest of the match.
- **Where.** `gather_victory_items_rule_core`'s event handler 0x313A50 (mode 3's rule shares it):
  - 0x313A62 `0F 85 D3 00 00 00` (`jnz 313B3Bh`, after `cmp dword [ecx+15Ch],-1`) → six `90`: an event after a completion is counted.
  - 0x313B34 `C6 81 60 01 00 00 00` (`mov byte [ecx+160h],0`, between `mov [ecx+15Ch],edx` and `ret 0Ch`) → seven `90`: the containers stay usable.
- **What is left:** the handler counts every put and take, sets the completion time when a team has all and takes it back when not: 0.21d's handler 0x1FB8A9, with 0.26g's 3 s.
- **Checked** (`selftest_026g.py` check 13): the instructions around each site, no base relocation on either, no branch into either, `mov byte [reg+160h],0` nowhere else in the rule's code.
- **Run outside the game** (2026-10-13, `client-patches/run_battery_rule.ps1`, removed 2026-11-26, in the git history; Windows 11): the handler's 238 bytes (0x313A50..0x313B3D; no call, no absolute address) copied out of an exe and called in a 32-bit process on a made-up rule object (ten batteries, `+0x15C` = -1, `+0x160` = 1, a world with no lobby menu). Revision 2 (the players' exe): nine puts 9:0; the tenth 10:0, time t + 3000, byte 0; the count set back to 9 as a rollback does; the same put again: **not counted**, 9:0, byte 0; a take and a put: not counted. Revision 3: the tenth 10:0, time set, byte 1; after the count is set back the same put gives 10:0 again; a take gives 9:0 and time -1; a put 10:0 and a new time; a count set back with no replay leaves the time set until the next event, which takes it back. This is the handler alone: `can_use`, the rollback itself and the server's reading of the world were not run.
- Full builds only; `--cert-only` keeps the handler.
- **Builds** (revision 3, with everything of §3.7, §3.8 and §6): section sha256 `eedc5b5c9aa6111c999267eef8c6c27688d012aa203a7c6f6ccdbbc93262cf0d` (12 895 352 bytes), hash-mismatch `59eb5dfb1d1edb78e62d40001de04c47a10d6e3d4c22051f44be023112f49746`; with `--server=skhid.link:1234`, as the players' download is made, the section build is `ac947abd212d05f3172035967076517f057019b9e1499be06c28b622baf36d7b`. That one differs from the exe of the players' download of 2026-10-13 (revision 2, `30e928dd…4883`) in these 13 bytes (file 0x302E62, 0x302F34), the revision byte (file 0x36FC66, `02` → `03`) and the PE checksum, and in nothing else (compared byte by byte). The self-test counts 61 bytes in 17 ranges for the section build and 1220 in 60 for hash-mismatch.
- **Published:** in the players' download since 2026-10-13 12:22 UTC (a game started through the launcher takes it by itself, a game with an older download keeps the old rule until its player takes the ZIP; old and new games part at the tenth battery, match.md §26). **Not done:** a match of two or more players watched to a team's last battery.

### 3.10 A Documents folder the game may not write to: two start-up crashes (found and written 2026-10-13, patch revision 4) — PROVEN bytes, both crashes made again and the built exe started; not run past the sign-in screen

- **The reports.** Two BugTrap reports of one player, half an hour apart, each about two seconds after the game's start (the second before the renderer's DLLs were loaded), both with the user folder on another drive than the system's:
  - a breakpoint at 0x40141 with "assertion_failed / fatal error / failed opening file:`<Documents>\Survarium\Survarium_<Windows user>.journal` with open flags:create_always+read_write", `windows_hdd_file_system.cpp` line 97;
  - an access violation at 0xF9A8F (`esi` = 0, `edx` = 0xF9A80; the stack: 0x218980, 0x10E2DC).
- **The user folder.** 0x18BD0: `SHGetFolderPathA(NULL, CSIDL_PERSONAL, …)` (the call at 0x18C2A; a delay-loaded import), lower-cased, plus `\` and the application's name. No option and no setting names another folder. The engine mounts it as `user_data` at its start (0x14D3C…0x14DED; `user_data/user.cfg`, `user_data/crashes`, `user_data/streamed_textures`), and makes the folder itself when it is missing (a file of that name in its place is deleted first).
- **The second report: a mount without a root.** `vfs::mounter::finish` 0x469F0 ends every mount: the caller's callback (0x46ACC), then, when the result has a mount and it is not a lazy one, `root = [mount+34h]`, `ecx = root ? [root+40h] : 0`, and `file_system.on_mounted(ecx)` (0x46B31), which is `resources_manager::on_mounted` 0xF9A80 (bound in the manager's constructor, 0xF9288). That one reads `[node+30h]` at 0xF9A8F without looking. When the physical path is not there the mount fails ("mount physical path doesnt exist"), the result still has its mount object, the object has no root, and the node is null. The game's own message for it, "Cannot mount user_data folder. Please reinstall the application and try again." (0x148B0), is shown only for a result with no mount object at all, so it is never reached this way.
- **The first report: the journal.** The game's start (0x1F6940…0x1F69CB) decides the journal's use: 2 (replay) with `-replay_journal`, else 1 (record) when the option object `-record_journal` (0xA9D628) reads as set, else 0. `journaling`'s start 0xEB310 makes no journal for 0; for 1 it opens `<user folder>\Survarium_<user>.journal` with create_always and read_write through `journaling::open_file` 0x103EE0, whose open asks for an assertion on failure. The option is set by default: its initializer 0x851CC2 is `push 0A9D628h` / `mov eax,9DB51Ch` (the text "1") / `call 0DDFF0h`, which stores the number 1; 0x145C0 then reads "set". The option's description in the exe is "disable journal recording".
  - Every use of the journal object (42 places that name its flag 0xA8394C) tests the flag first, apart from the places that set or clear it.
  - The file is opened with `FILE_SHARE_READ | FILE_SHARE_WRITE` (0x400C4), so a second game on the same PC is not what refuses it; two games on one PC run.
- **The patch.**
  - 0x46B0B `33 C9 EB 03` (`xor ecx,ecx` / `jmp short 46B12h`) → `EB 29 90 90` (`jmp short 46B36h`, the function's four pops and `ret 0Ch`, where its other early exits go): a mount without a root is not announced. The path of a mount with a root is untouched. No relocation, no branch into the four bytes.
  - 0x851CC8 `1C B5 9D 00` → `0C BF 9D 00`: the default becomes the exe's own text "0" at 0x9DBF0C, the one three other options are given by the same three instructions (0x84CF92, 0x84E4F2, 0x853B02) and `bool_from_string` compares with. The base relocation at 0x851CC8 stays active (the tool does not count the site as rewritten code). `-record_journal=1` records as before.
- **Made again** (2026-10-13, Windows 11, a revision 1 exe, the second download's, started under the Windows debug API with `USERPROFILE` naming a throwaway folder, so that its Documents folder is that one's): a journal file with the read-only attribute, or a folder `Survarium` that refuses new files (a deny entry for "add file" and "add subfolder"), gives the first report's assertion, text and address, with the report's `ecx`, `esi` and `edi`; a Documents folder that refuses new folders gives the second report's access violation with the report's registers, and the stack shows `mounter::finish` (0x46B36), the physical path mounter (0x4FB90) and `query_mount_impl` (0x4D68E) above the two frames of the report. With the first patch alone the second situation runs into the first one's assertion: the two are one cause.
- **The built exe started** (same day, 28 s each, to the sign-in screen): Documents refuses new folders: no crash, one "mount physical path doesnt exist" line in the game's log; the folder refuses new files: no crash; an ordinary folder: no journal file, the log file as before; the same with `-record_journal=1`: the journal file is made.
- **Checked** (`selftest_026g.py` check 14): the instructions of `mounter::finish` from the read of the root to its end, before and after; no relocation on and no branch into the four bytes; the receiver's two instructions; the two texts; the initializer before and after; the three other initializers; the option's name and description; the relocation active in both; the option named nowhere but where it is registered and at 0x1F69B2; `journaling`'s test of the use.
- **Builds** (revision 4): section sha256 `3bd35a2078ab9288c1e30773cb4ade74f719fee15b2b5bc6ee39ca2f237d39fd` (12 895 352 bytes), hash-mismatch `74ae60e877a53fd82870694c8abe601ea3ebbbe177b367f88e8db86fc738a173`; 67 bytes in 19 ranges and 1227 in 62 differ from the original. With `--server=skhid.link:1234`, as the players' download is made, the section build is `ae3ddf43f38eecb9e5080b10aa6b8397ce5dbed0f133b381461c82cb17329f25`; it differs from the revision 3 exe made the same way (`ac947abd…6d7b`) in the four bytes at file 0x35F0B, two bytes of the address at file 0x8410C8, the revision byte (file 0x36FC66, `03` → `04`) and the PE checksum, and in nothing else (compared byte by byte).
- **What stays as it is:** a game in such a folder is played with settings that are not saved (the save, `console_commands::save` 0xEBE60 through 0xF7020, returns false when the file cannot be opened; read, not run), no log file and no local copy of a crash report in the user folder. The crash reporter of the download tells the player at the game's start (`client/bugtrap/README.md`, "Start-up notice": a message box in the game's language, from inside the game's process). What refuses the folder on a player's PC is not known from the reports (Windows' "Controlled folder access" for a program it does not know, or file rights on a moved Documents folder, would).
- **Published:** in the players' download since 2026-10-13 15:36 UTC, with the crash reporter that tells the player; the first sign-in with revision 4 on the players' server was logged three minutes later. **Not done by us:** a sign-in and a match with the built exe; the options saved into a folder that refuses the file.
- Full builds only; `--cert-only` keeps both sites.

### 3.11 The late join: a player enters a match being played (written by sushi-shi 2026-10-12/13 as an exe of its own, made patch revision 5 on 2026-10-13) — the code's own checks pass on the revision 5 exe; run in a game only as the hand-built exe, not as revision 5

What it is for, what the game does and what was run: `client-patches/README.md`, "The late join". Here: where it is in the exe, and what the release changed.

- **The sites** (`patch_026g.py`, `LATE_JOIN_PATCHES` and `LATE_JOIN_HOOKS`; each is checked against the original's bytes first). Rewritten in place, eight: `base_match_client::set_players_count` in both implementations (0x279610, 0x27A2E0: 17 bytes that worked out the mask size from the count become `mov eax,3` and nops), the kd stats rule's count (0x3237B4, `mov dl,[ecx+577B5h]` → `mov dl,14h`), the statistics handler's count (0x26D8F3, `mov al,[edx+577B5h]` → `mov al,14h`, since revision 9: §3.16), and the four loop ends of `shared_statistics::serialize` and `deserialize` (0x2F5ACF, 0x2F5AF4, 0x2F5BE6, 0x2F5C03: the compare with the live count at `+31E0h` → `cmp bl,14h`). Calls or jumps into the new code, eight, and the ready hook the upload patch has already: a player's animations (0x2CBF9B), a slot's ids (0x2D3880), the histories' constructor loop (0x2D3906), 0xD8's debug byte (0x27A23D), the 0xE4 case of `on_match_packet_received` (0x27A378), the player's deleting destructor (0x1F2013), `on_match_disconnected` (0x27B517), the `network_client` destructor (0x219E60), and `on_match_ready` (0x27AEA1, whose jump goes to the late join's `ready_hook`, which goes on to the upload code). None of the 16 holds an address: no base relocation is under one.
- **The code** is the second page of `.srp` and what follows: 4096 bytes of `late_join_026g.asm`, whose entries are at fixed offsets (0, 96, 128, 1664, 1856, 2048, 2336, 2432, 3072), then the C code (3513 bytes as built). The first page of the section is what it is without the late join: the 420 bytes of upload code, then the default-server stub and the address when one is given. The state (a lock, the list of profiles being loaded, the game's functions it calls, the match it belongs to) is one zeroed, writable page of its own, `.srpd`, on the page after the code: RVA 0xA418000 with the code as built, no bytes in the file. So the exe has nine sections, `.srp` is 0x2DB9 bytes (0x2E00 in the file) and the certificate table moves to file 0xC4D800.
- **What the release changed against the hand-built exe.** That exe had the code right behind the upload code, at offset 420 of the section, which is where the default-server stub goes: it could not have an address inside. The code now starts at the second page, whatever the first holds, and the exe has an address like any other (`--server=`). The code itself is the same sources; the C part is built by gcc 13.2.0 (Debian) here, another compiler than the author's, so the bytes differ. `late_join_026g.section.bin` is checked in with a `.json` that says where the C functions are and what built it; the release tools read it and need no compiler. `patch_026g.py --no-late-join` gives the revision 4 exe byte for byte (`3bd35a20…39fd`; `ae3ddf43…9f25` with `--server=skhid.link:1234`).
- **Builds** (revision 6, with §3.12 and §3.13; revision 7's are in §3.14): 12 906 616 bytes, sha256 `c85026bb2224fdfad3f3219545e08615349c039a5e80c823abbc4f9083747bcc`; with `--server=skhid.link:1234` `82265418234cf12ad2cd410567608d84bc150cfb152e99fd79e34880f93551ba`. `late_join_026g.section.bin`: 7609 bytes, sha256 `346df54b03816accdb3c64ed6d4687d795ca1c299771716836723e366208afaf`; built twice, the same bytes; NASM 2.16.03 on Windows gives the 4096 bytes of assembly that 2.16.01 gave.
- **Checked** (`selftest_026g.py` check 15, 2026-10-13: 670 checks in all pass; 673 with §3.12's, 2026-10-14, and the counts of the next sentence are then 135 bytes in 27 ranges): the build with the late join against the build without it, for no server, a server and the longest server name: 133 bytes differ before `.srp`, all in the 26 intended ranges (the 15 sites, four bytes of the ready hook, the revision byte, the header fields and the two section entries); each rewritten site disassembles to its instruction and nops, each hook to a call or jump to its entry and nops; the ready hook's code starts with `pushad` and jumps on to the upload code; the relocation table is the build's without it; `.srpd` is where the code looks for it; Windows computes the same checksum and reads the certificate. The C tests pass under AddressSanitizer and UBSan (with `setarch -R`: the sanitizer of this compiler loops at start otherwise). `check_late_join_026g.py`, with its addresses moved to the new place, passes on the revision 5 exe (2026-10-14, Unicorn 2.1.4): the patched machine code run on made-up objects, as the README says. **Run with the revision 5 exe** (2026-10-13, the test server): a match of two, in step for eight minutes with one resync, and the prediction line each minute; a join into it was tried and not completed, for a reason of the test and not of the code (§3.12). **Not run:** a join that completes.
- **Not in `--cave=hash-mismatch`:** that build has no section to put the code in, and no writable page. It stays the fallback of revision 4.


### 3.12 A game that goes on without the focus (written 2026-10-14, patch revision 5) — PROVEN bytes, run in the lobby, not run in a match

- **What the stock game does** (PROVEN, `transport.md` §6.1): `engine_world::logic_tick` 0x1A030, once the window was shown (engine_world+0x313), asks `is_application_active` (`mov edx,[ebx+8]` / `mov eax,[edx+30h]` / `lea ecx,[ebx+8]` / `call eax` at 0x1A0E1..0x1A0EB), then `test al,al` / `jz 1A113h` (0x1A0EC, 0x1A0EE). Active: `game::tick` (the game's vtable +8, 0x1A0F0..0x1A104). Not active: 0x1A113, the game's vtable +0xC, `on_waiting_for_render`, which sends what is queued and ticks the lobby link, and nothing of the game moves. Seen live 2026-10-13 with three games on one PC: only the one in front played; the two of a match never named the same tick in their hash reports (49 uploads vouched by player 0 alone, 7 by player 1 alone), and a third that was taken in got its world after 28 s and was given up 60 s after its place was reserved (`new place 2 timed out during preparation or catch-up`). The owner saw the same on the screen: the timer of a window without the focus stands still and jumps on when it has it again.
- **Why it matters for the late join:** `game/late_join.rs` lets a newcomer in when every game of the match has its resources loaded and its roster installed (`resources_loaded && installed_roster > index`), and a newcomer's own catch-up hash must be one the majority names for the same tick within 1.5 s. A game that stands still answers neither. One player at another window holds up every join.
- **The patch** (`RUN_UNFOCUSED`): `74 23` at 0x1A0EE becomes `90 90`. The call and the test before it are kept and checked as the original's. No relocation is under it. In the builds of revision 5 only; the build without the late join keeps the jump (the self-test checks all three).
- **The other gate is untouched:** before the active check `logic_tick` reads engine_world+0x30E (copied to +0x30F) and goes to the same not-active branch when it is zero (0x1A0CE..0x1A0D6). What sets it was not read; with a minimised window the patched game went on (below), so it was not zero there.
- **Measured** (2026-10-14, one PC, one game in the test server's lobby, windowed 1280x720, the focus taken away by a script for 15 s, then the window minimised for 15 s; `client-patches/README.md` patch 12 has the table): without the patch the game's log says `eating time: 18.444` and `15.550` after the two and it used a whole core while it stood still; with it no `eating time` line comes, it used 46 % of a core not in front (42 % in front) and 146 % minimised. Windows' cursor is shown and free on the whole desktop while the game is not in front, with and without the patch (`GetClipCursor` = the desktop; over the game too).
- **Not run:** any match with it; exclusive fullscreen with alt-tab (the settings file is in Documents, which this PC's folder protection lets only the game write: it has to be set in the game); the mouse in a match.
- **A crash found the same night, not of this patch:** a game whose join the server gave up (it had its world and was in sync, never entered) died when the server closed its link: access violation at 0x15EE8D writing 0xD1, right after `network_client::close_current_match [disconnected_by_initiator]` and `remove_model: model is not inserted now`. Not looked into yet. A player whose join times out would get it.
- **The test-session build does not work now:** `late_join_026g.py --test-session N` (the exe that passes the login by for `late_join_native`) dies at its direct connection: access violation at 0x110D9 writing 0x3BFDC4 (an address in `.text`), called from `direct_match` (the code at +2560) through 0x21C0AF, 0x27A1E6 and 0x37A132, three times out of three, 2026-10-14. Not looked into.

### 3.13 Three faults of a match that takes players in (found and written 2026-10-13/14, patch revision 6) — PROVEN bytes, each run with Unicorn, not run in a game

The first two were seen on the players' server in the first hour after revision 5 was released (three late joins by 2026-10-14 00:07 UTC: the first and the third completed, the second killed one game of its match and the newcomer's game stopped answering twice); the third on the test server the hour before.

- **The hud's lists of players.** PROVEN: 0x234880 (called once, from 0x1F83D0 at 0x1F855D with the hud = game_world+0x1FC and the options = the network client's vtable+0x34, `[nc+1F1C48h]+0Ch`; 0x1F83D0 is called from the match-ready path 0x27AB1F and from 0x2190BC) makes `root.list_set_players` on the hud's movie +8 (rows `id`, `team`, `name`, `ping`, `rank`, `artifacts`, `squad_state`, `squad_id`), `root.set_players_list` on the movie +0x14 when there is one (rows `id`, `team`, `name`) and `root.set_enemy_icon_ids` on the movie +0x10; the three loops end at the count `options+577B5h`, which `lj_native_install` raises. A row's numbers are refreshed by 0x236D30 (`root.list_update_player`), called for every place below the count each tick the list is shown (0x23B42C..0x23B475), so a place with no row was refreshed into nothing. Seen live: the two players of a match did not have the newcomer in their scoreboard.
- **The fix:** `install_context` (the late-join code) calls `rebuild_lists(hud, options)` after a successful install, with the two as 0x1F8542..0x1F855D pass them. It checks that the hud is the one this match's start made (`[hud+1Ch]` = the options, both movies there), builds 0x234880's frame (`sub esp,5D4h`, the four registers, `ebp` = the hud, `ebx` = `[esp+98h]` = hud+8, zero in the two values the function's end releases besides the arrays, `[esp+0DCh]` and `[esp+160h]`) and jumps to 0x234E71. `lists_hook` at 0x23572B (`mov ecx,[esp+98h]`, right after the third invocation) compares the frame's return address with `install_context`'s: that run goes to 0x2363CA, the function's own release of the two arrays and its `ret 8`; the game's own run does the seven bytes and goes on at 0x235732.
- **A box that is no box.** Seen live (the dump of 2026-10-13 23:49:30 UTC, 0.3 s after the server reserved a place for a newcomer in a match whose play had begun 0.4 s before that): access violation at 0x399A8 in `loose_oct_tree::update_bounds` 0x396F0 (`mov eax,[esi+0Ch]` / `mov edx,[eax+20h]`: the free node list is empty), returning to `insert_impl` (0x39DFF), `insert` (0x39E76), the tree's `move` (0x3A2B1, its erase-and-insert branch) and `scene::update_model` 0x14FED0 (0x14FEFC: `models_tree->move(model+118h, model->vtable[4Ch]())`, the tree at scene+0x9B7664): a model that was in the scene, moved. PROVEN in the dump: the box in `insert_impl`'s frame is `FFFFFFFF 7FFFFFFF FFFFFFFF` for the centre and for the half extents, `xmm7` is a not-a-number and `xmm3`, the tree's doubled size, is infinity. PROVEN in the code (and in the engine's 0.100b source, `vostok/collision/sources/loose_oct_tree.cpp`): `out_of_bounds` 0x39C90 is true for a not-a-number; `update_bounds` works out the size to reach as `extents * pow(2, power)` with `power` the floor of a logarithm of a not-a-number taken as unsigned (`edi` 0xFFFFFFFE in the dump), which is infinity, and its loop `for (radius = extents*2; radius <= new_radius; radius *= 2)` takes a node for a new root each turn and never ends. 0.26g's trees are fixed pools with nothing behind them (the constructor 0x393B0 takes the memory and the count and strings the free list through node+0x20; the scene makes four of 0x400 nodes of 0x28 bytes at 0x14F919, 0x14F94A, 0x14F97B, 0x14F9AC), so the free list ends: **a bigger pool ends the same way.** The game's other threads went on (the server resynced that game 5 s later and heard it for 12 s). LIKELY: a model of the newcomer with no place yet; which one was not found (the heap is not in the dump), and the other game of the match lived. The newcomer's own game loaded the world twice (in step at 23:49:35.6 and 23:50:18.7) and neither time got as far as agreeing on a tick with the others, which took the two joins that completed about a second; the first time the match server last heard it at 23:49:40.8, 50 s before it gave the join up (23:50:30.0), so that was not the fault of a join given up; the second time the lobby last heard it at about the giving up. Its player reports the same tree out of nodes while loading: LIKELY the same fault, their dump not seen here. `box_hook` at 0x39E52 (in `insert` 0x39E30, after the object's vtable+0x20 gave the box, before it is copied to object+4): a box with an exponent of all ones in any of its six floats becomes (-1,-1,-1)..(1,1,1). `insert` is the tree's vtable+0 (0x9DE254), the one way a new box gets in: `move` calls it in both its branches (0x3A690, 0x3A2AF), and the two other callers of `insert_impl` (0x3A67B, 0x3A75B) put back objects with the boxes they were stored with. The exe has one copy of this code for all its trees (the scene's four, the collision world's). A finite box is not touched, so nothing a match computes changes.
- **A model that is not in the scene.** Seen on the test server (2026-10-13 22:42 UTC, the dump of a game that had loaded a match, was never let in and was sent back after 60 s: `close_current_match`, then this). PROVEN: `scene::remove_model` 0x14FF60 (the scene, the model's pointer by value) finds the model in the list at scene+0x9B358C (0x14FF88, `cmp edi,esi` / `jnz 15006Ch`); not found, it logs (0x150012, "remove_model: model is not inserted now") and falls into the same code: 0x155D00, the model's vtable+0x40, the tree's erase (0x15019A), and `erase(it, it+1)` with `it` = the end (0x1501B4), which copies what lies after the list over its end and adds to a reference count through it (0x15EE8D, the crash). The second list in the same function is erased only when found (0x1501D9), and the function's end (0x1501F2) lets go of the pointer it was given (`lock xadd [model+0D0h]`, 0xE0210 at zero). `add_model` 0x14FE60 puts a model into the list and into the tree together and nothing but the two takes one out, and the tree's erase (0x3A600 reads the object's node) did not fault before the crash: LIKELY the model is in another scene's list and tree. `REMOVE_MODEL`: the six bytes at 0x14FF9B (`cmp [1F1D60Ch],ebx`) become `jmp 1501F2h` and a nop; the base relocation at 0x14FF9D is disabled. So this scene is not touched and the pointer is let go of; a scene that holds the model keeps it and lets go of it in its own time. (The first writing of this jumped to 0x150215, past the letting go: the model would have been kept for ever.)
- **Revision 6.** `REVISION` is 6; `late_join::spoken_by` takes 5 and later, so 5 and 6 are one queue and play together. A server asks for 6 (`SRP_MIN_PATCH_REVISION=6`): a game of 5 in a match can be killed when a player joins.
- **Checked:** `selftest_026g.py` 682 checks (the two hooks as calls into the code, the jump in `remove_model` and the function's end it goes to, the one relocation entry, 158 or 159 bytes before `.srp` in 31 ranges; no branch of the original into the replaced bytes). `check_revision6_026g.py` (Unicorn 2.1.4): see `client-patches/README.md` patch 13. `late_join_026g.section.bin`: 7609 bytes still (the new routines are in the assembly's free bytes), built twice with the same bytes.
- **The Flash side** (PROVEN in the decompiled ActionScript of `flash_movies/hud.swf`, `player_icons.swf`, `replay_player.swf`): `HUD.list_set_players` is `PlayerList.addPlayersList`, which sets `_players` to the new array, marks the player's own row by the name `set_local_name` gave, and makes both teams' data providers anew; `set_players_list` (the movie +0x14, the replay player's bar) makes a new data provider; `HUDIconLayer.set_enemy_icon_ids` sets the array. So a second call replaces. A row made anew has kills and deaths 0 until `list_update_player` (`PlayerList.updatePlayer`: by id, when kills, deaths, ping, artifacts or rank differ), which 0x23B421 sends for every place below the count each tick `[hud+0BAh]` is set (`root.show_player_list`, 0x2384C0). The ping the game sends is the constant 0x42 and it sends no score. A player's marker (`root.create_player_icon`, 0x23BD60) is made by `player_ready` 0x1F29D0, which the late-join install calls; the other three callers of 0x23BD60 are in 0x234880 after the lists, for what is not a player, and are not run again.
- **What a row means.** The lists are made again when the place is prepared, before the newcomer is let in; a newcomer whose join fails keeps its row for the rest of the match, as a player of the first roster who never loaded does. (Since patch 39, §3.36, a place has a row only while it is in the match.) The server's results screen (0x97) has a row for every place too, by the place's number (`id` = place + 1), with the numbers of the last trusted snapshot: seen live for both completed joins (the newcomer's score, pay and screen), and a place that never entered is a row of zeros.
- **Not run:** a game. Not known: what moves a model to not-a-numbers; whether a model so taken in is drawn right afterwards; what stopped the newcomer's game of 2026-10-13 23:49 (its dump); which scene holds a model that `remove_model` does not find; that the options the hud was started with (the client's vtable+0x34, `[nc+1F1C48h]+0Ch`) are the object whose count the install raises (`[pvp+124h]`): the game reads the count through both (0x234EC0, 0x23B435) and the late join checks the match's seed through both, but no run has shown one pointer equal to the other; were they two, the lists would be made again without the newcomer and nothing else would differ.

### 3.14 A newcomer's grenades and traps: the order of the saved objects (found and written 2026-10-14, patch revision 7) — PROVEN bytes, run with Unicorn, not run in a game

Seen on the players' server in the first hour of revision 6: a player whose three kits each had two grenades was taken into matches being played four times in three matches and never let in (the server gave each join up after 60 s); the six players taken in fine had none. With revision 5 the games already in such a match died (§3.13's second fault).

- **The list.** PROVEN: the world core has one list of what it saves as "game objects": core+0x18914 the first node, +0x18918 the last; a node is a vtable, +4 the node before, +8 the next. `core::serialize` 0x2D2570 walks it (0x2D2699: `node->vtable[0](stream, second stream)`, into the state's buffer at item+0xBBF30, the third length-prefixed part of a world's body, `game_objects_serialized_state`), `core::deserialize` 0x2D2770 walks it again (0x2D2B74: `vtable[1]`, then 0x2D2C98: `vtable[2]`). Each object reads what it wrote, with no length and no id: the order of the list is the layout of the bytes. Nothing else names the list but those that add to it and the game project's removal at the world's end (found by the displacements 0x18910, 0x18914, 0x18918 in the whole code).
- **Who adds to it.** Four functions: `grenade_core`'s bind 0x303820 (node grenade+0x10, vtable 0xA13FE8, or 0xA046D0 in the client's class; two ids taken), called for each grenade of a stack by the grenade item's bind 0x309EC0; the trap item's bind 0x3067A0 (node trap+0x74, vtable 0xA14298 or 0xA04658; one id), for each trap of a stack; the game project's `add_to_world` 0x285750 (four kinds of the map's objects; 0x318800 is the server project's); nothing else. The two binds are an inventory item's vtable+0x70, which the inventory's bind 0x2FC7D0 calls for its 23 slots, called by the kit's bind 0x2D75B0, called for a slot's three kits by 0x321820, whose one caller is the core's start 0x2D3820 (0x2D3880, the hooked call): slots first, then (0x2D3B29) the project. The other item classes (21 vtables with that slot were found: weapons 0x2E30F0, medkit 0x33D360, oxygen tank 0x33E3D0, artefacts, the plain item 0x2FFFD0) take ids or go into lists of their own and are saved by their player's inventory (`medkit::serialize` 0x33DBD0 starts with `inventory_item::serialize`), inside the player's block.
- **The fault.** The late join binds a newcomer's slot with the same 0x321820 when the project's objects are in the list: its grenades came last in the games of the match and first in the newcomer's own. PROVEN in kept worlds: match 0x1f03ab47's game objects are 7 bytes until place 2 was prepared and 13 after, six zero bytes at the end; the first worlds of four other matches begin with a zero byte for each grenade of their first players, before the map's objects (in one of them three of those bytes are `04`, spent, 15 minutes later). `grenade_core::deserialize` 0x303F80 reads one byte (1: in the physics world, 2: thrown, 4: spent), eight more when thrown and 88 more (a transform, two velocities) when in the physics world, and on those bits puts the grenade into the tick list (vtable+0x10) and the physics world (vtable+0x18): a byte of another object read as `FF` is a grenade thrown to a place of what follows it. The trap's 0x3053C0 reads a state byte and more when it is not 0.
- **The tick lists are not it.** The seven lists at core+0x18840 (count, first, last; a node is `this`, a function, +8 before, +0xC next, +0x10 an id, +0x14 the list's number) are walked each tick in the order of the nodes' ids (0x2D1D20 copies a list, sorts by +0x10 and calls), and a place's ids are of its own range since revision 5: when a node was added does not matter there. A grenade's node goes into list 6 when it is thrown (0x303B90) and out when it is spent.
- **The fix, the order** (`late_join_026g.asm`, `bind_slot_reserved`, the code the hooked call and the late join both bind a slot through): the first and the last of the list are kept and zeroed, the game binds the slot, and when the slot left nodes the kept ones follow its last (`last+8` = the kept first, the kept first's `+4` = that last, the list's last = the kept last); a slot that left none gets the list back as it was. The list is then the slots' objects from the newest slot to the first, each slot's in the order the game bound them, and the map's.
- **The fix, the states** (`late_join_install_026g.c`): before `bind->core` the list's first node is kept; after it the nodes up to that one are counted (`added`), and `shift_saved_objects` walks the states (core+0x2FBC the oldest, item+0xC0BAC the next; 11 of them, 128 with `-debug_hash_mismatch`): the buffer at item+0xBDF30 (`+4` the bytes, `+8` the room, `+0xC` the size; 0x3246D0 makes it with the bytes at item+0xBBF30, room 0x2000 and no allocator, so it never grows) gets its bytes moved up by `added` and zeroes in front. PROVEN that an untouched grenade and trap save as one zero byte: `grenade_core::serialize` 0x303DA0 writes `(spent ? 4 : 0) | (in the physics world ? 1 : 0) | (thrown ? 2 : 0)` and nothing more when both of the last are off, and the constructor 0x303640 starts with all three off; `booby_trap_core::serialize` 0x3052E0 writes the state's byte and nothing more for 0, which the constructor 0x3043C0 sets. A state whose hash was worked out already keeps it (item+0xC0BB4, +0xC0BB8): it was reported.
- **Why the states matter.** 0.26g rolls back: an input for a past tick has `move` load the state before it (0x2D2FF0, 0x2D357A) and play the ticks again. A state saved before the install, loaded after it, has fewer bytes than the list has objects. With the nodes at the list's end (revisions 5 and 6) the newcomer's objects read what lies behind the bytes; with them in front every object would read out of step. With the bytes put in, a load of such a state leaves the newcomer's objects untouched, which is what they were.
- **While the games install.** Each game installs when it has loaded the newcomer's kits, so for a moment one game's world has the bytes and another's has not, and their hashes differ though neither is wrong (so it was in 5 and 6 for such a newcomer). The match server resynced a game whose reports were the minority's for a second (`divergence_confirm_ms`): with a world of the other kind. Now `Game::check_hashes` judges no report of a tick up to the moment the last game of the match has the place (`Game::installing`: a game that has loaded and has a place to install whose admission did not fail), and forgets what stood against a game before. A place whose admission failed stays as each game has it, as before.
- **Revision 7.** `REVISION` is 7. Two slots' grenades are in the other order than in 5 and 6, so the games part when one is not as it began: a server asks for 7 (`SRP_MIN_PATCH_REVISION=7`), put up with the ZIP.
- **Builds:** 12 907 128 bytes (512 more than revision 6: `.srp` is 0x2E4E bytes, 0x3000 in the file), sha256 `a83aca6b1c281c0fa5563319308f28caa80e90787284ee37ab31cc6f3539f95c`; with `--server=skhid.link:1234` `8b79f306f1c99c6ddcda64420a124a56fa768a559b2da0c0fc28fa186423a11e`. `late_join_026g.section.bin`: 7758 bytes, sha256 `4b97a9a5a39fbc85a89c65b86f743882c6670ac71ef49699459186614315ff51` (gcc 13.2.0, GNU ld 2.41.90, NASM 2.16.01; built twice, the same bytes). `--no-late-join` gives the revision 4 exe as before (`3bd35a20…39fd`, `ae3ddf43…9f25`).
- **Checked:** `check_late_join_026g.py` (Unicorn 2.1.4): `saved_objects` runs 0x321820, 0x2D75B0, 0x2FC7D0, 0x309EC0, 0x303820 and 0x3067A0 through the hooked call on made-up kits (slots at a start, three objects of the map appended as 0x285864 does, slots after them, a slot with none, a list of the map's alone) and reads the list back with every link; `native_preparation` runs the whole install for newcomers with (2, 0), (0, 1), (6, 3) and (1, 1) grenades and traps into a list of two and four states (7 bytes, none, 0x1FFE, 3), and checks the list, the ids, every state's bytes and size and the bytes behind them. Seven copies with one thing broken (the nodes appended as before, the link back missing, the last not restored, the states not touched, the bytes behind instead of in front, no look at the room, the oldest state only) fail it. `untouched_objects` runs the constructors (`grenade_core` 0x303640; the trap's 0x3043C0 as far as 0x3044E3; the two base constructors 0xF70F0 and 0xF17E0 are a `ret`), then each node's `serialize` and `deserialize`: one zero byte written, one byte read, the object the same byte for byte, nothing called but the grenade's look for its owner; with the grenade thrown or the trap armed it fails. `selftest_026g.py`: 682 checks. Server: 1,214 tests, two new, which fail without the change.
- **Not run:** a game. **Not known:** whether a join while a grenade is in the air agrees (the newcomer's game puts the bodies into the physics world in the list's order, the others had them in the order they were thrown; so it is for any world loaded then, also without the late join); what a player saw who, taken in late, "was not hurt by grenades" (the splash damage 0x339630 asks the physics world for the bodies in reach; nothing was found that leaves a late player out).

### 3.15 The game's clock is brought up at 30 % (found and written 2026-10-14, patch revision 8) — PROVEN bytes, not run in a game

Seen on the players' server on 2026-10-14 (match 0x69f8c0ba): after every resync a player at a round trip of 196 ms had 6 to 9 s in which the server dropped nearly every input, a player at 300 ms 13 to 15 s, a player at 22 ms about one. Twelve resyncs of the first in four minutes.

- **Where the time goes.** A client that starts from a snapshot has its clock put at the snapshot + 350 ms (`game.rs::sync_plan`, `SYNC_LEAD_MS`; since 2026-10-14 only a client that enters, `sync_start`: a client resynced while it plays is put at the match clock, match.md §30); the snapshot is its uploader's event-horizon item (500 ms old there) and ages by the round trip of the 0xE5 that the client must answer first (`begin_timing`). Measured: the clock is 250 to 264 ms behind at 22 ms, 462 to 484 at 196 ms, 539 to 566 at 300 ms. The server then sends the lag as 0xE7, the game makes it up at 5 %, and an input more than `HORIZON_MS` (250) late is discarded: until the lag is under 250 ms less the way there, every input.
- **The 5 % is a setting.** PROVEN: `floating_timer::set_offset` 0x1EE9E0 (the only caller is the 0xE7 handler 0x27B7F0, with the timer `game`+0x52D8 and the i16 as it came, no clamp) first rebases the timer (0x146B60: the time read by 0x147110 becomes the base, a correction that still runs keeps what is left of it for the same factor), then stores `[timer+0x28]` times +1 or -1 (the offset's sign; the floats 0xA70884 and 0xA2D778) at +0x24 and puts the end `offset / (factor * 1000)` seconds from now (+0x10). 0x147110 reads `base + elapsed * [+0x20] + min(elapsed, end - base) * [+0x24]`: the clock runs at 1 +- the factor until the end. `[timer+0x28]` is written once, by the `game` constructor (0x1E9848 `movss xmm0,[0A799C8h]` ... 0x1E986D `movss [esi+28h],xmm0`). 0xA799C8 is in .data and is the value of a console variable: the object at 0xA9D0D0 (registered by 0x851330 into the list at 0x1F1D66C; name at +0x10 `time_floating_factor`; +0x40 the value's address, +0x44 the least 0.001 from 0x91A8F0, +0x48 the most 0.5 from 0x927A44; the class of vtable 0x9E7C6C, whose text setter 0xECB70 stores a value in range and the least for one out of it). The address 0xA799C8 is in the code twice, the registration and the constructor. `max_ping_time_in_ms` (0xAA1DF8, an integer one, vtable 0x9E7CCC) is kept in `user.cfg`; `time_floating_factor` is not (a player's file read 2026-10-14: 122 lines, that one among them, this one not).
- **A new correction replaces the one that runs**: `set_offset` computes the end from now for the new offset alone. So the server sends the whole lag, and sends again only when the first is done.
- **The patch**: `CLOCK_FACTOR_PATCH` in `patch_026g.py`: the four bytes at 0xA799C8 (file 0xA67DC8), 0.05 to 0.3. In the builds with the late join. No relocation is under them (checked at build and in the self-test).
- **What depends on the factor**: the timer's speed and nothing else. The simulation plays ticks of 50 ms up to the clock's time (`move` 0x2D2E40), so a faster clock plays them sooner; no rule reads the timer's rate. Games of 0.05 and of 0.3 play one match.
- **The server** (`match_msgs::clock`, `game.rs`): `Peer::clock_factor` from the patch revision of the session that connects (`server.rs::revision_of`: the store's `client_revision`; a game back in its place after an update is asked anew). `correct_clock` waits `offset / factor` and a second before it measures again. Taken for the original, a fast game is right in its own 1.3 s and the server only waits longer; taken for fast, an original gets the lag that is left in place of the correction that runs, which changes nothing (tests of both).
- **Revision 8.** `REVISION` is 8. A server need not ask for it.
- **Builds**: 12 907 128 bytes, sha256 `9673dc5a9053b0901dbcb426cb05b665c2e204d812ed94a05cd148ed45094756` (no server), `5701a96dd56920300d9a493c8160823f4c2dcf20b441c68d460cca2a56386aea` (`--server=skhid.link:1234`). Against the revision 7 exe of the same server: the revision byte, the four bytes and two bytes of the PE checksum, nothing else. `--no-late-join` still gives the revision 4 exe byte for byte.
- **Checked:** `selftest_026g.py` 700 checks (check 16); `late_join_026g.py --check-bin` and the two Unicorn checks as before (their code did not change). Server: 1,223 tests, eight of them new; five copies of the server with one thing of the change broken each all fail one of them.
- **Not run: a game.** Not known: how 130 % and 70 % look and sound for a second or two; whether a frame may play any number of ticks (seven after a sync's load already).

### 3.16 A newcomer's score on the scoreboard (found and written 2026-10-14, patch revision 9) — PROVEN in the code, the game's own code run with Unicorn, not run in a game

Seen on the players' server on 2026-10-14 (match 0x57b21c79: five at the start, five taken in later, places 5 to 9). The scoreboard of a player of the start (Tab, in the match) had every newcomer's score 2.7 to 4 times what the results screen and the server had (1088 for 327, 467 for 116, 149 for 43, 80 for 30, 79 for 23), and the five players of the start, and every kill and death, right. Six minutes in, a newcomer with no kill and no death had 953. The worlds of that match, the scoring player's own uploads among them, hold the right statistics (that newcomer: nothing that scores): the numbers were only in the game's memory. The results screen, the rewards and the quests are the server's, from the statistics, and were right.

- **The scoreboard's score** is the hud row's `rank` (0.21d `game_world_ui::set_player_stats_info` 0x181CD6 names it so; 0.26g `list_update_player` 0x236D30): the hud's cell at +0xC2 + 8 × place, written by `game_world_ui::on_player_score_changed` 0x237050 alone (0.21d 0x181DE4, +0xB6), which 0x234880 (the hud's `initialize_match`) gives the network client as the score-changed callback. Kills and deaths in the same row come from `kd_stats_rule::fill_match_hud_state` (0.21d 0x1FD7C1) every tick, for its count, which the late join already makes 20 (0x3237B4).
- **`base_game_statistics_handler`** (the network client's, +0x1EE8D8; vtable 0xA0755C; 0.21d names, 0.26g the same code at other offsets): `m_scores[20]`, u16 at +0x31F0, which `serialize` (0x26DB40, slot +0x30) does not write: the world holds only the shared statistics at +8. `m_players_count`, u8 at +0x3240. The callback, a `boost::function2` at +0x3218.
  - `start_match` (0x26D8D0, slot +0x3C; called by `on_match_ready` at 0x27AD07, after the hud's `initialize_match` at 0x27AB1F) copies `options+0x577B5`, the roster of the start, into +0x3240, tells the callback `m_scores[i]` for every `i` below it, and copies the roster into the shared statistics' live count (+0x31E8) apart.
  - `on_event` (0x26DB80, slot +0x44; the shared statistics' callback at shared+0x31A0 is the thunk 0x26DEA0, `jmp [vtable+44h]`, called by every event site after it adds to the record, e.g. 0x2F4DE1): `m_scores[place] += floor(value × weight × k + 0.5)`, no bound, and the callback when it changed.
  - `deserialize` (0x26DB60, slot +0x34) = `shared_statistics::deserialize` (0x2F5BE0) + `recalculate_scores` (0x26DC30): for `place < m_players_count` the score from the statistics, stored and told when it differs.
  - `clear` (0x26D880, from `on_match_disconnected` 0x27B4C9) zeroes `m_scores` and the count at every match's end.
- **The rollback.** `game_world_core::move` (0x2D2E40) loads a kept state (0x2D2770, at 0x2D2FF0 and 0x2D357A) whenever an input for a past tick comes; 0x2D2770 calls the handler's slot +0x34 (0x2D2B0F), and the ticks after it are played again, with their events. For a place of the start the load works the score out again, and the events add to that. **For a newcomer's place** (`>= m_players_count`: `lj_native_install` raises `options+0x577B5` and the live count, not +0x3240) the score was never worked out again, so every rollback over one of its events added it once more: two to four times in a match of ten, where nearly every input comes for a past tick.
- **The 953.** `start_match` tells the hud a 0 only for the places below the roster, and the hud is not made anew between matches, so a newcomer's cell showed what a player had had in that place in an earlier match until its first score (LIKELY: the last match of that player's game had a newcomer in the same place, whose 255 would have been shown so inflated).
- **The patch**: `STATISTICS_COUNT` in `patch_026g.py`: `mov al,[edx+577B5h]` at 0x26D8F3 (file 0x25CCF3) → `mov al,14h` + four nops, in the builds with the late join. The loaded value goes into +0x3240 alone (`push edi`, `mov [esi+3240h],al`, then `eax` is loaded anew). With 20, `recalculate_scores` works every place out again at every state loaded, and `start_match` tells the hud a 0 for every place at a match's start. Places with no player have zero statistics (the patched serialize writes all twenty records, and the worlds of real matches have zeros there): a score of 0, never told again. The live count stays the roster's. Readers of +0x3240 in .text: `start_match`'s store and loop, `recalculate_scores`' loop, and four stores of a zeroed register (the constructor 0x26D750, `clear`, the two `finish_match` 0x26D9C0 and 0x278CB0); nothing else. Nothing of the world changes: games of 7, 8 and 9 compute the same match and hash alike. The newcomer's own game was not affected for itself: its static info has every place up to it (`registry.rs`, the join rebuilds it), so its roster count covers it; it was for the places taken in after it.
- **Revision 9.** `REVISION` is 9. It plays with 7 and 8; a server need not ask for it (`late_join::spoken_by`, the clock's factor from 8 on).
- **Builds** (with §3.17): 12 907 128 bytes, sha256 `03202d5ee70b9523560f8e9b362b80939f9f7cf05a6f699bc08e9945700820b7` (no server), `f30c3c666bf87ed6eecaea613523f7259306b7881d3157dde1ed4d80149211a1` (`--server=skhid.link:1234`). Against the revision 8 exe of the same server (built again from `main`: 5701a96d…6aea, the released one): the revision byte, the six bytes, one byte of §3.17's jump and the PE checksum, nothing else. `--no-late-join` still gives the revision 4 exe byte for byte. `late_join_026g.section.bin` is unchanged.
- **Checked:** `selftest_026g.py` 733 checks with §3.17's (check 17: the six bytes; `start_match`'s use of the count and the live count's copy beside it; `deserialize` and `recalculate_scores`; the vtable's slots; every reader of +0x3240; no branch or address into the six bytes). `check_late_join_026g.py` runs the game's own `start_match`, `on_event` (through the thunk and slot +0x44) and `deserialize` (the reader intercepted, a kept state put back) on a made-up handler for rosters of 1, 5, 8 and 19 with a newcomer, and 0, 1 and 3 rollbacks over a tick in which a starting place and the newcomer score: the original gives the newcomer 13, 26 and 52 for 13 and leaves every later cell at the earlier match's value, the build gives 13 each time and a 0 in every cell; given the original for the build it fails. `check_revision6_026g.py`, the C tests and `late_join_026g.py --check-bin` as before.
- **Not run: a game.** Not seen: a scoreboard of revision 9 with a newcomer on it.

### 3.17 The team points during the countdown (found and written 2026-10-14, patch revision 9) — PROVEN in the code, the game's own code run with Unicorn, not run in a game

Seen on the players' server on 2026-10-14: under "Awaiting match start" the bars of the team points showed 63 and 53, the end of that player's match before (0xd881ba4, points [53, 63]); the new match's 150 and 150 came when play began. A player wrote that it was so before srp's patches too: it is the original game's code (0.21d's `update_ui` has the same branch).

- **`game_world_ui::update_ui`** (0x23B200; 0.21d 0x183502), when the hash of the hud's state (+0x24 to +0x2D8) changed: with the countdown's flag (+0x15C, the timelimit rule's, while the match waits or counts down) it shows the pregame (0x236AD0 with 1, 0x236B50 with the text) and jumps to the players' rows (0x23B328 → 0x23B421). Otherwise it shows the start's tip once (0x2375C0), hides the pregame (0x236AD0 with 0), shows the match time (0x236A00) and goes on at 0x23B383: it takes the current player (counted up, and down at 0x23B405), draws the team points (0x2364C0 → `root.set_game_progress`, the state's +0x90/+0x92 and the player's team), in Team Deathmatch the last players (0x236610 → `root.set_last_players`, +0x94/+0x95) and the respawn time (0x236C30 → `root.set_respawn_time`, +0x08).
- **The state has the match's own numbers during the countdown**: the rules fill it every tick, the countdown too: the tdm rule (0x316430) its tickets and alive counts, the gather rule (0x3140C0) its points, the respawn rule (0x316C20) the time to the local player's respawn or 0. Only the drawing waited for play.
- **The patch**: `PREGAME_PROGRESS` in `patch_026g.py`: the countdown's `jmp 0x23b421` (E9 F4 00 00 00) → `jmp 0x23b383` (E9 56 00 00 00), in the builds with the late join. The countdown is shown as before; then the three drawings play makes, without the match time and the tip.
- **What the three draw then.** The team points: the start's (150 and 150 in Team Deathmatch, 0 and 0 with batteries). The last players: the hud movie hides them while a team has tickets (`HUD.as` `set_game_progress`: `team1LastPlayers.visible = team1 == 0`); the counts the tdm rule has before its start event (the event recounts them, 0x3160D8 → 0x3161F0) are never seen. The respawn time: no player waits for one during the countdown (the saved worlds of match 0x57b21c79: the respawn rule's times are empty from 50 ms to the start at 21 750 ms), so 0; `set_local_respawn_time` keeps the last value it drew (0xACFC30), draws nothing for the same one and an empty text for 0. So nothing but the bars changes, and they show what the first refresh of play would.
- **The jump.** Both paths reach 0x23B383 with the stack as deep (0x236AD0 `ret`, 0x236B50 and 0x236A00 `ret 4`, 0x2375C0 `ret 0x10`) and with what the code from there reads alike (`edi` the hud, `ebp` the state's hash stored after the rows; `esi` and `ebx` set anew). The rel32 holds no address; no base relocation is under it, and no branch or 4-byte value aims inside it.
- **Checked:** `selftest_026g.py` check 18 (the five bytes; both paths of the original around them; the calls from the target to the rows and nothing leaving elsewhere; the calls' `ret`; the three movie functions; nothing aiming inside). `check_late_join_026g.py` runs the game's own instructions from the flag's test (0x23B307) to the rows (0x23B421) on a made-up hud, the functions taken at their entry, for modes 4, 3 and 2, with and without the tip shown: the countdown of the original calls the pregame's two alone, the build's the same and then the three with the very arguments play gives them; play is the same in both; the stack, the hash, the hud and the player's count end as they began; given the original for the build it fails.
- **Not run: a game.** Not seen: a countdown of revision 9.

### 3.18 The weapons' random state at a spawn (found and written 2026-10-14, patch revision 10) — PROVEN in the code, the game's own spawn run with Unicorn, not run in a game

Seen on the players' server on 2026-10-14 (match 0x1ce45cbe, seven players at the start and four taken in later): the newcomers went out of step 18 times, the starters never. Six of those were short, each at a moment another player respawned into a kit he had used before the newcomer's world was made; in the saved worlds the newcomer's world then differed from the others' in four bytes only, the random state of that kit's weapon. (The other twelve are the server's: inputs made while a resync world loads, not touched here.)

- **The state.** PROVEN: `weapon_core` (vtables 0xA11094 / item 0xA1114C; the client's `weapon` 0xA04174 / 0xA0422C, made over it by 0x243640) keeps a boost `minstd_rand` at +0x5BC: the constructor 0x2DF0D0 stores 1 (0x2DF429); the spread of a shot draws from it (`instant_fire` 0x2E23A0 → 0x2E1D50 and, per pellet, 0x2E2120; the normal distribution 0x2E4850 is made anew on the stack for each draw and keeps nothing; `uniform_01` 0x2AB6E0 and the uniform 0x2E49F0 do `x * 48271 mod 2^31-1`, `mov ecx,0BC8Fh` and `__aullrem` by 0x7FFFFFFF); `weapon_core::serialize` 0x2E3130 writes it after the item's header (f32 condition, u8 place, u8 kit, u8 slot), and `deserialize` 0x2E3490 reads it back (0x2E34C1). A register plus 0x5BC is in `.text` five times, those five (0x2DF429, 0x2E1DCC, 0x2E2195, 0x2E315D, 0x2E34C1; the other eight `BC 05 00 00` are on the stack or no operand), and the weapon's +0x5AC, which the item pointer plus 0x5AC would be, is the weapon's ammunition slots wherever it is used (read by hand: 0x245042, 0x2DF411, 0x2DF5D0, 0x2E0A8B, 0x2E0EB0, 0x2E266C, 0x2E26C0). So nothing sets it at a respawn.
- **What a world holds.** PROVEN: a place has a player object for each of its three kits (place entry at core+0x18458 + place × 0x30: three pointers, +0xC the current kit, +0xD the target); `game_world_core_client::serialize` 0x3218E0 writes the current and the target and then the current kit's player alone. So a game that loads a world during a match (a newcomer, a game that is resynced) has every other kit's weapons as they were in it before: at 1 for a newcomer. The same in any game for a rollback (0.26g loads a kept state whenever an input for a past tick comes): a kit that was not current in the state loaded keeps what the first run of the ticks after it left.
- **The spawn.** PROVEN: every respawn rule has the spawn 0x316DA0 at vtable slot +0x5C (0xA16014, 0xA16084, the client's 0xA06D1C, single player 0xA06D8C; the value is in the file at those four slots only, and no branch aims at it). The rules tick through the node the base constructor makes (0x316700: `mov dword [esi+120h],317D30h`; 0x317D30 = `jmp [eax+50h]`), from the world's tick 0x2D1E20 (the tick's time) called by `move` 0x2D2E40 for the first run and every replay. The player respawn rule's slot +0x50 (0x316820) spawns each place whose respawn time (rule+0x138, in the world: 0x316C90 / 0x316D50) is the tick's time, calling slot +0x5C with (place, spawn point, that time). A player who enters a match gets its respawn time from the core's entered handler (0x2D2010: each rule's slot +0x20, 0x316BC0 = `rule[place] := time`), so a match's first spawn is one of these too. All modes of the game's list use rule 91 (`player_respawn_rule`); rule 92 (`single_player_respawn_rule`, whose slot +0x50 0x267980 spawns through 0x2679D0 and not through the spawn) only the test mode `loopback_client`.
- **Inside the spawn** (PROVEN): 0x316DE3 makes the target the current kit; on a change of kit the rule's slot +0x60 (the client's view, 0x2678E0) and the statistics' slot +0x2C are told; 0x316E50 takes the new kit's player into `esi`; 0x316E70 calls its initialize (vtable+0x1C: `player` 0x1F2540 → `base_player` 0x2DAC00: transform, physics, animations, effects, damage model, then the inventory (player+0x10C) set up from the profile by 0x2FCB70, which writes the weapons' condition and a flag (+0x5F4) and makes no object, and a weapon taken in hand by `inventory::action` 0x2FCAA0) with the time in `ebp` (`mov ebp,[esp+20h]`, 0x316DC8, the third argument); on a protection time the damage model's timer; then at 0x316EA0 `mov edx,[esi]` / `mov eax,[edx+20h]` and the call that puts the player into the world (vtable+0x20, 0x2DA850: the tick lists, `+0x33F` = 1). `esi` and `ebp` are written nowhere between 0x316E50 and that call; after 0x316EA0 nothing reads a flag. A weapon can fire only from its fire state (0x30EBF0, the one caller of `instant_fire`) in the tick of a player in the world, so nothing draws from the new kit's weapons from the moment the kit is current to that call.
- **The weapons of a player.** PROVEN: the inventory's 23 slots are pointers at +0x10C (0x2FCB70's last loop: `lea esi,[edi+10Ch]`, `mov ebp,17h`); a slot holds the item part of its object, which for a weapon is weapon+0x10; the weapon slots are 7 and 10 (the table at 0x925F98 that 0x2FCB70 sets weapons up by; `inventory::action` with 7 or 10 in 0x2DAC00; two weapons a kit in the late join's ids). An item is a weapon exactly when its vtable+0x70 (the bind every inventory item has, which the inventory calls for its slots, 0x2FC7D0) is `weapon_core`'s bind 0x2E30F0: the value is in the file only at 0xA0429C and 0xA111BC, +0x70 of the item vtables of `weapon` and `weapon_core` (their RTTI names, both at offset 0x10 of their objects). The player's place and kit are its bytes +0x114 and +0x115, the two the item header of the world carries (`inventory_item::serialize` 0x2FFDF0 through item+0x250 → +0x174 → the holder).
- **The patch** (`WEAPON_RANDOM_HOOK` in `patch_026g.py`; `weapon_random_hook` at offset 3712 of `late_join_026g.asm`, 118 bytes in its free part, after `box_hook`): the five bytes at 0x316EA0 (file 0x3062A0), `8B 16 8B 42 20`, become `call 0xA426E80`. The code: `pushad`; the address of 0x2E30F0 taken relative to the code (call/pop: no absolute operand, no relocation); for each of the 23 slots of `[esi+10Ch]`, an item whose `[[item]+70h]` is that address gets at item+0x5AC (weapon+0x5BC) `h = ((place << 16 | kit << 8 | slot) * 0x85EBCA6B) ^ (time * 0x9E3779B1)` (mod 2^32), `state = (h ^ h >> 15) mod (2^31 - 2) + 1`, in 1..2^31-2 (0 would stay 0, 2^31-1 would become 0); `popad`; the two instructions; `ret`. It writes nothing else. `patch_026g.weapon_random_state` is the same formula. Only in the builds with the late join; `late_join_026g.section.bin` differs from revision 9's in those 118 bytes only (the C code after the assembly the same, byte for byte; built with the same gcc 13.2.0, GNU ld 2.41.90 and NASM 2.16.01; `--check-bin` current).
- **Why every game computes the same.** The place, the kit and the slot are the player's and its inventory's, the same objects in every game; the time is the place's respawn time, which is in the world, on the 50 ms grid, and the same in a replay. After any spawn the new kit's weapons have that state in every game, whatever they had before; a kit's weapons can be drawn from only while it is current, and a kit becomes current only by a spawn (0x316DE3), by its slot being bound (0x32182D, at the start and at a join, before its first spawn, weapons fresh from the constructor in every game) or by a world loaded (with its weapons' states from the world). So a game that loaded a world mid-match agrees from the next spawn of each place on, and a rollback over a respawn into another kit gives the same state again.
- **What else reads the state** (PROVEN): the world's hash (the current kit's weapons, now the same in every game); the match server's reading of a player's block skips the four bytes (`match_msgs/players.rs`, `MAGAZINE_AT`) and does not depend on them; the late-join code (`late_join_*.c`, `.asm`) never names +0x5BC (its newcomer's weapons come from the game's constructor in every game and are set at the newcomer's first spawn).
- **Revision 10.** `REVISION` is 10. A game of 10 and one of 9 or before part at a match's first spawn (10 puts a state that is not 1 into every weapon of every spawned kit), so **a server asks for 10** (`SRP_MIN_PATCH_REVISION=10` with the check on). The match server needs nothing: `match_msgs::clock::factor` takes 8 to 0x7F as fast (10 included), `late_join::spoken_by` takes 5 and later. A late-join exe built by hand (`0x80`) is let in by the check and has not the patch.
- **Builds** (with this section alone; with §3.19 too, the hashes of revision 10 are there): 12 907 128 bytes, sha256 `e02183a89db5e0eb3166a3f88a9cb9e229f4897dd653023e3e78cf07e91ff97f` (no server), `af1fa71d0e32835fba3e08e17c5e33dc2327c9e3507c931de03cf6fef1e48390` (`--server=skhid.link:1234`). Against the revision 9 exe of the same server (built from `main` 3b034dc: `03202d5e…20b7`, `f30c3c66…11a1`): the revision byte (file 0x36FC66), the five bytes (file 0x3062A0), 118 bytes of `.srp` (file 0xC4C880, the hook's code) and two bytes of the PE checksum, nothing else (compared byte by byte). `--no-late-join` still gives the revision 4 exe.
- **Checked:** `selftest_026g.py` 760 checks (check 19: the five bytes; the spawn's instructions around them and the registers; the rules' vtables and tick; the initialize and the inventory's slots; the constructor, the bind's two vtables and their RTTI names; every [register+5BCh] of `.text`; the hook's code: what it tests, the one store, the two instructions, no branch out; nothing aims inside the five bytes). `check_late_join_026g.py` (Unicorn 2.1.4) runs the game's own spawn 0x316DA0 on a made-up rule, world and place with three kits (weapons of both classes in slots 7 and 10, an ammunition item and a grenade item), its calls intercepted, for four places, kit changes, times and protection times, as two games (the new kit's weapons drawn from, and at 1): the build gives both games the states `weapon_random_state` names, after the initialize and before the player is put into the world, and changes nothing else (the other kits' weapons, the other items, the registers, the stack, the calls and their arguments); the game's own `uniform_01` then draws the same numbers in both; the original leaves them apart; the original given as the build, and copies of the build with slot 10 left out, the time left out or every item taken for a weapon, fail it. `check_revision6_026g.py`, the C tests (AddressSanitizer, UBSan), the packaging tests and `late_join_026g.py --check-bin` pass.
- **Not run: a game.** Not known: a match of revision 10 watched through respawns with a newcomer. Not covered: the single-player respawn rule (the test mode only). Other state of a kit that is not current may be stale in the same way after a world's load (nothing of it was found to differ in the saved worlds of match 0x1ce45cbe; not looked for further).

### 3.19 A first world's kit choices and inputs, in time order (found and written 2026-10-14, patch revision 10) — PROVEN in the code, the game's own code run with Unicorn, not run in a game

Reported by the analysis of the six matches after 0x1ce45cbe (players' server, 2026-10-14): five of fifteen late joins were wrong from their first tick and never let in; for two of them a newcomer's world with one player's next kit changed reproduced the newcomer's reported hash byte for byte (a CRC search over single bytes), LIKELY a third. That reproduction was not run again here; the cause below is read in the code and run with Unicorn.

- **The first world.** PROVEN: `game_world_core::deserialize` 0x2D0B70 reads the world (0x2D2770, which puts the world's next kit of each place, the chosen one, into place+0xD at 0x2D2A37 and handles the kit in use apart), and when the world is still frozen (+0x18FDF: a game's first world of a match: every game's at a match's start, a newcomer's, a game's that comes back; a resync's world is not one) clears the flag and, for each place of the world's mask, calls 0x2D4AB0 and 0x2D4B50 (at 0x2D1050 and 0x2D1055, the only calls of the two) with edi -> {core, the world's time, place}.
- **The two entries.** PROVEN: 0x2D4AB0 gives the place's input list (core+0x2FCC, 0x480 a place; a node: +0 the next newer, +4 the next older, +8/+0xC the value, +0x20 its time; the list: +0 count, +4 the oldest, +8 the newest, +0x10 the pool) an entry of the current player's input (+0x32C, +0x330) at the world's time, 0x2D4B50 the kit-choice list (core+0x89D8) an entry of **the kit in use** (`mov bl,[edx+115h]`). Both walk from the newest end to the first node at or before the time: one of the same time gets the value; otherwise a new node (0x1FCB60, the pool's allocator, which gives the oldest node back first when the pool is full) is linked **at the newest end**, whatever newer nodes there are. Every other writer keeps the lists in time order: the network's inserts (0x1FB41B for inputs, 0x1FBF00 for kit choices) walk from the oldest to the first node not older and put the new one before it through 0x2D4850 (the list's insert before a node, at the end for none); the game's own new entries (0x1FBDF1) come at the newest end (LIKELY always the newest; not needed here).
- **Who reads the kit choices.** PROVEN: each place's tick 0x321790 (its node in the world's first tick list, function set at 0x2D4D0B) walks from the newest end to the first entry at or before the tick's time and makes its value the place's next kit (place+0xD) when that kit is there (`< 3` and the kit's player not null), otherwise keeps it. So the first world's entry, put at the newest end with the kit in use, is the one every tick from the world's time on finds: a kit the world had chosen (a choice made before the world), and a choice relayed between the server's 0xE5 and the world for a later time, are both hidden by the kit in use; the newcomer respawned that player in another kit than the other games did, and was out of step from the respawn on (the world itself had the right next kit). Run with Unicorn: the original's block on such lists leaves `[(t-200, 2), (t+100, 1), (t, kit in use)]`, and every tick from t on sets the kit in use, where a game that played the match has 2 and then 1.
- **The patch** (`FIRST_LOAD_INPUT_HOOK`, `FIRST_LOAD_KIT_HOOK` in `patch_026g.py`; `first_load_input` at offset 3840 and `first_load_kit` at 3920 of `late_join_026g.asm`, 178 bytes with `entry_at_time`): the two calls (`E8 5B 3A 00 00` at 0x2D1050, file 0x2C0450, and `E8 F6 3A 00 00` at 0x2D1055, file 0x2C0455) go to the new code; no other byte of the original changes. The input entry is the same (the current player's input); the kit choice is place+0xD, the world's next kit. `entry_at_time` walks from the newest end: an entry of the same time is given the value, as before; otherwise a node from the game's own allocator, with the time, goes before the oldest entry that is newer, through the game's own 0x2D4850 (the place is looked for after the allocation, which may have taken the oldest node away; the network's insert re-checks for the same reason). With no newer entry the node goes at the newest end, as the game's own put it: the lists are then the original's but for the kit choice's value (run with Unicorn: the same lists when the next kit is the kit in use).
- **Why every game agrees, starters too.** The world is the same for every game that loads it, so is each place's next kit; the entries relayed by the network are the same in every game, and with every writer keeping the lists in time order a list ends the same whatever came first, the world or a relayed entry (in the original the order of the two decided where the first world's entry went). The tick works the next kit out of the lists: for a tick at or after the world's time the newest entry at or before it is the first world's entry (the world's next kit, which is what that tick leaves in the games that played: they had worked it out of the same entries up to that time, and the world was saved after its tick) or a relayed one, as in the other games. A starter's first world at a match's start is no other: before it no game of the match had played, all load the same world. **A change for games that load the same first world**: a kit chosen before a match's first world was reset to the kit in use by the original and is kept by the patch, in every game of revision 10 alike.
- **Inputs.** The value is unchanged; only the place of the node: an input relayed before the first world for a later time is no longer hidden by it for readers that look from the newest end (`discard_input` 0x27D2D0 and the network's own insert walk from the oldest; 0x2DC4B0, a reader of the next input, walks from the oldest and skips the misplaced node anyway). LIKELY no game was put out of step by the inputs' order alone (not looked for in the matches); the patch makes the list what every other writer keeps.
- **Revision 10**, with §3.18; nothing on the server.
- **Builds** (revision 10, §3.18 and this; with §3.20 too, the hashes of revision 10 are there): 12 907 128 bytes, sha256 `6689d3549a13f63a38d60a031df5aa4a4903ad811f291d4a35425ef8400f9923` (no server), `1656e51d96a6eb6c1f7da61bfa513f37db620f410c4eaf8a4b93bbcf49404efe` (`--server=skhid.link:1234`). Against the revision 9 exe of the same server: the revision byte, the PE checksum, §3.18's five bytes, seven bytes of the two calls' displacements, and 296 bytes of `.srp` (file 0xC4C880..0xC4C9BF: both sections' code), nothing else. `late_join_026g.section.bin`: 7758 bytes, sha256 `23063ded089b2e2f04699a0df34f5221992254f3fe0def23ecfb022c6b3fac34`, the C part byte for byte revision 9's. `--no-late-join` still gives the revision 4 exe.
- **Checked:** `selftest_026g.py` 787 checks (check 20: the two calls and that they were the only ones of 0x2D4AB0 and 0x2D4B50; deserialize's block of the first world and the read of the next kit; the two originals' kit in use and their own append; the tick's search from the newest end and the network's inserts in time order; the new code's reads, calls and stores; nothing aims inside the two calls). `check_late_join_026g.py` runs the block 0x2D0FF2..0x2D105E (the game's own instructions with the two calls, the allocator 0x1FCB60 with 0x2D48B0 and 0x5A540 on made-up pools, the insert 0x2D4850), then the places' own tick 0x321790 for eight ticks, for four places: a choice before the world and one relayed for later, empty lists, an entry of the world's very time, every entry newer, and the pool full (its oldest node given back): in the build every list is in time order with the world's entry at its time and the next kit after each tick is what a game that played has; in the original the case of the newcomer hides the later choice; the original and copies of the build with the kit in use read, with the node always at the newest end, or with an entry of the same time not found, fail it.
- **Not run: a game**, nor the CRC reproduction of the joins with the patched exe. Not known: whether the two other wrong joins of those matches had this cause.

### 3.20 A weapon's state that a respawn kept (found and written 2026-10-14, patch revision 10) — PROVEN in the code and in saved worlds, the game's own spawn run with Unicorn, not run in a game

Reported by the analysis of the evening matches of 2026-10-14 (players' server): §3.18 resets the random state alone, and most of the stale-kit desyncs of match 0x47d5fa35 (and some of 0x3c67147b and 0x4301ed65) were not of it. Every saved world of those matches that was rejected or unchecked was compared byte for byte with the checked one of the same tick (of the twenty matches of the evening, 0x47d5fa35 and 0x3c67147b have such pairs of this kind; for the others the hashes the games reported were compared with checked worlds changed by hand).

- **What differed** (PROVEN, bytes of saved worlds, mapped to fields by the serializers' own field names, which the exe passes to its writers):
  - a weapon's random state (`weapon_core`+5BCh, §3.18): every stale-kit pair;
  - `m_last_tick_time_in_ms` (`weapon_core`+5A4h, the u32 after the random state; writer `weapon_core::serialize` 0x2E3130, name at 0xA10F5C) of the kit's weapon in slot 10: -1 in the games that had loaded a world, the time it was last in hand in the others: 0x47d5fa35 place 4 kit 0 (-1 / 58700, worlds 564750..573450, six games out of step at 570400) and place 6 kit 1 (-1 / 364174, worlds 764800 and 769800, six at 771550); 0x3c67147b place 1 kit 0 (-1 / 73150, world 588400); 0x4301ed65 place 5 kit 0 (-1 / 81450 in the majority's worlds 739800 and 744800; its random states were 1 in every game, so §3.18 alone could not help; LIKELY, no rejected world of that tick);
  - a player who left and came back (0x47d5fa35 places 2 and 7, back in at 521250 and 525400; seven games out of step from 531900): 20 and 8 bytes of the current kit's player: `player_profile::serialize_dynamic` (0x2F7CC0) `amount_in_storage` of two and of one stack item (662 / 884 and 9 / 13; 53 / 76), the `m_condition` of three items of the kit (one the slot-7 weapon; 0.889 / 1.0 and the like), the slot-7 random state and the slot-10 last tick time (-1 / 312300). The profile is one per place, serialized with the current kit's player: a game that loaded a world while the player was away built that place's profile and objects anew from the static info (full storage, conditions 1.0), the games that had seen the player kept them as he left them. Not touched by this section (see below).
  - Nothing else of a player's block differed in any of these pairs; the other rejected worlds of the evening differ in many fields and in their animations (other causes).
- **The weapon's fields** (PROVEN in the code): `weapon_core::serialize` writes, after the item's header (`m_amount` or `m_condition`, place, kit, slot): the random state +5BCh, `m_last_tick_time_in_ms` +5A4h, `m_load_ammo_on_next_activate` +5F4h, `m_ammo_in_magazine` +5E5h, `m_fire_queue_type` +5E6h, `m_current_ammo_id` +5B1h, `m_is_round_chambered` +5F1h (with a chamber), `m_ammo_switch_time_in_ms` +5A8h and `m_next_ammo_id` +5B2h (two or more kinds of ammunition), then its state machine (+468h, 0x331FF0), +3F8h (0x3312F0), `m_aimed` +5E8h, the recoil (+5FCh, 0x32FEE0), the scope when aimed (+288h, 0x31DA30), +5ECh as a byte, `m_need_to_auto_reload` +5F5h, +320h (0x38CC90) and the object at +278h (its vtable+14h). What sets them again at a respawn:
  - the initialize (`player` 0x1F2540 → `base_player` 0x2DAC00) keeps the spawn's time at player+324h, sets the inventory up from the profile (0x2FCB70: each weapon's condition from the profile and `m_load_ammo_on_next_activate` = 1; the stacks' amounts), and activates the item it puts in hand (player+128h, vtable+14h; `weapon_core`'s 0x2E2A30): aim 0, recoil 0.0 and +60Ch -1, +5ECh 6, +5F5h 0, the ammunition item from +5B1h, the ammunition loaded (0x2E27C0: the magazine when empty, a round into the chamber), +5A4h = the spawn's time, +5A8h -1, +5B2h = +5B1h;
  - the removal before a spawn: the respawn tick takes the place's current player out of the world when it is in it (0x316987..0x3169A0, vtable+24h with 1: 0x2DA790), and so does a player's departure (0x316BE0): the weapon in hand is put away (0x2DA7ED) and the inventory goes back to the profile (0x2DA840 → 0x2FD2D0): each weapon's magazine and chambered round back into its ammunition stack, both then 0 (0x2FD370 → 0x2E18E0: 0x2E1936, 0x2E1941), the stacks back into the storage (0x2FD4B4), the conditions back into the profile. (The death handler of the slots, 0x2FCA50 → `weapon_core`'s item vtable+20h 0x2E3390, wears the condition and writes item+5E5h, which is weapon+5F5h, `m_need_to_auto_reload`, not the magazine.)
  - only the weapon in hand is ticked (vtable+28h, 0x2E09E0: `dt = time - [+5A4h]`, then `[+5A4h] = time`); the saved worlds show it: a kit's slot-10 weapon keeps the time of its last use while its owner plays with the slot-7 one.
  So a weapon not taken in hand at a spawn keeps +5A4h, and every weapon keeps the fire mode +5E6h (written by the constructor, the player's input 0x2E0CA0 and the deserialize alone) and the ammunition kind +5B1h (constructor, the tick at the end of a change of kind, the selection 0x2E0DE0 → 0x2E0E87 when the kind in use has no rounds, the kit's list 0x2E41D0, deserialize): what the kit's last life left in the games that played it, the constructor's in a game that loaded a world since. Both are in the world's bytes: the hash parts the games at the respawn. The magazine and the chamber are 0 after the removal above; the aim, the recoil, +5ECh, +5F5h and +5A8h of a weapon put away are LIKELY what the putting away (0x2DA7ED) leaves, not read further.
- **Who reads +5A4h** (PROVEN: every [register+5A4h] of `.text`, eleven): the constructor, the tick and the activation, the serialize and the deserialize, the aim on and off (0x2E1B50, 0x2E1BF0: the weapon in hand), the change of ammunition kind (0x2E2650, the player's input on the weapon in hand), the client's draw of the weapon (0x244E10, the client weapon's vtable+48h), and 0x26D028 (another class's +5A4h, read by hand). So a weapon not in hand is not affected by its value until it is activated, and the activation sets it first.
- **The patch** (`KIT_STATE_HOOK` in `patch_026g.py`; `kit_state_hook` at offset 3168 of `late_join_026g.asm`, 129 bytes in its free part, after `register_animations`): in the respawn rule's spawn (0x316DA0, §3.18) the five bytes at 0x316E57 (file 0x306257), `8B 16 8B 52 1C` (`mov edx,[esi]` / `mov edx,[edx+1Ch]`, the load of the initialize's call), become `call 0xA426C60`. There esi is the new kit's player, the spawn's own [esp+10h] the kit of the player that was current before and [esp+18h] the new one's (0x316E02, 0x316E06; the game's own test of a change of kit at 0x316E0A; both paths reach 0x316E53, which reads the spawn point at [esp+1Ch], with the same esp). For each item of the inventory's 23 slots whose vtable+70h is `weapon_core`'s bind 0x2E30F0 (as §3.18): +5A4h = -1 at every spawn; and at a spawn into another kit than the one before, the constructor's values (0x2DF0D0) of +5A8h (-1), +5B1h, +5B2h, +5E5h, +5E6h, +5E8h, +5F1h, +5F5h (0), +5ECh (6), +5FCh..+608h (0.0), +60Ch (-1) (`KIT_STATE_FIELDS`). Then the two instructions. Nothing else is written. The initialize then activates the weapon it puts in hand as it does a new one. `late_join_026g.section.bin` differs from §3.19's in those 129 bytes only (the C part byte for byte the same; `--check-bin` current).
- **Why every game ends alike.** The kit before and the new kit are the place's (in every world); at a change of kit the fields above are the constructor's in every game, whatever the kit's last life left; at a respawn into the same kit that kit's player was the current one, so it was in every world a game loaded and in every state a rollback loaded, and every game has it alike; +5A4h is -1 in every game at every spawn and the weapon in hand gets the spawn's time from its activation. A rollback over a spawn does the same again.
- **What changes for a player** (compared with the original), exactly two things, both only after a respawn **into another kit** (a respawn into the same kit keeps them; the original kept them in the games that had played that kit, a game that had loaded a world since had the first ones anyway):
  - the kit's fire mode is forgotten: its weapons are back at mode 0, the first of each weapon's own list from its config (0x30AC90..0x30ACEF; a shot reads the list at the mode, 0x30E946..0x30E94C; a single-shot-only or burst-only weapon has one entry). PROVEN;
  - the kit's ammunition kind is forgotten: id 0, the first of the weapon's list of this kit's ammunition slots that hold matching ammunition (built when the kit is made, 0x2C75B0 → 0x2E41D0 at 0x2C799A: always a kind the kit carries). PROVEN. Edge case: when the kit's rounds of kind 0 are used up (the place's storage of it is empty) and another kind still has rounds, the original kept the kind the player had switched to and loaded it at the spawn; now the weapon spawns on kind 0, empty, and goes to a kind with rounds (0x2E0DE0 → 0x2E0E87, the first kind with rounds) only at an input of the player with bit 20h or 40h of its actions (+32Ch+4 of the player). PROVEN that the switch waits for that input; which keys set those two bits is NOT PROVEN (LIKELY fire or reload).
  The magazine, the aim, the recoil, +5ECh, +5F5h, +5A8h and the chamber are reset too, as a safety: LIKELY no-ops (the removal before a spawn already leaves the magazine and the chamber 0; the rest LIKELY by the putting away). No round is lost or added and the server's count of ammunition does not change: the reset writes no stack, no storage and no profile. +5A4h of a weapon not in hand has no effect (above). The random state: §3.18.
- **Not covered** (open):
  - NOT PROVEN edge case: rounds in a magazine of a weapon with no ammunition item (+538h null). The unloading 0x2E18E0 returns at once for such a weapon and leaves the magazine; the reset at a change of kit would then drop those rounds. No way was found for a magazine to be loaded without an ammunition item (0x2E17D0 and 0x2E27C0 load from it).
  - **A player who left and came back** (above): the place's profile (the storage of stacks and the conditions kept in it) differs between the games that saw him leave and the games that loaded a world while he was away, and no world carries it. Fixing it needs a decision: every game resets the profile of a place that comes back to its static values (a returning player gets his storage back; the server's count of what he used would be short), or the world carries the profiles of the places that are away (a world format change for the server's parsers). This revision makes the rest of such a return agree only at his next spawn into another kit; the current kit's fire mode and ammunition kind of a returning player can still differ.
  - The other items' own state is not reset: artefacts (`artefact_base::serialize` 0x313670: `m_state`, `m_time_left_to_cool`, `m_container_id`, `m_time_left_to_spawn`, `m_last_activation_time_ms`; spring, lifebone, onyx: `m_time_left_to_deactivate`; onyx `m_damage_to_absorb`), medkits (0x33DBD0: `m_active`, `m_activity_time_ms`, `m_delay_ms`, `m_applied_influence`), oxygen tanks (0x33E790: `m_active`, `m_amount_ms`). Whether the initialize or the death sets them again was not read; none of them differed in the saved worlds of the evening (LIKELY rare, not proven absent). A weapon's state machine (+468h), +3F8h, +320h, the object at +278h and the scope (+288h, saved only when aimed) are not reset either; no saved world showed them apart.
  - The single-player respawn rule (the test mode `loopback_client`), as §3.18.
  - Two newcomers of 0x4301ed65 (from the world of 548400) reported the same wrong hash from 556000: no fresh-object value of a weapon (random state, last tick) of any place, alone or in pairs, nor any u32 of their own two blocks set to 0, 1, -1 or 1.0, gives it (CRC search on the world of 559300): not this cause, not found. 0x6968f246 at 234600: a game that came back had, for another player who came back, the full storage and conditions of 2.0 and 1.992 (one more than the others' 1.0 and 0.992): a back-in of the kind above with something more; not found.
- **Revision 10**, with §3.18 and §3.19; nothing on the server.
- **Builds** (revision 10, §3.18 to §3.20): 12 907 128 bytes, sha256 `c43bfd8a1f67369c394470848aa7610a19405122c306414992a47784c2def85e` (no server), `c2188027dfce70a4591d13912fea5560b4492de5a39bf394cb28d8d31ac2746b` (`--server=skhid.link:1234`). Against §3.19's build of the same server (`1656e51d…4efe`): the five bytes (file 0x306257), 129 bytes of `.srp` (file 0xC4C660, the hook) and two bytes of the PE checksum, nothing else (compared byte by byte). `late_join_026g.section.bin`: 7758 bytes, sha256 `8bc3be3bef1378f1be064a302ac333638c4e2099b9a4db265c399910b722928f`. `--no-late-join` still gives the revision 4 exe.
- **Checked:** `selftest_026g.py` 814 checks (check 21: the five bytes; the spawn's kit bytes, the test of a change, the two paths' esp; the constructor's values of the fields; the initialize's time and activation and what the activation sets; every [register+5A4h] of `.text`; the writers of the fire mode; the hook's code: what it reads and tests, its stores exactly `KIT_STATE_FIELDS` and +5A4h, no other write, the two instructions, no branch out; nothing aims inside the five bytes). `check_late_join_026g.py` (Unicorn 2.1.4) runs the game's own spawn 0x316DA0 with both hooks on made-up objects (three kits, weapons of both classes in slots 7 and 10) for five spawns (changes of kit and respawns into the same kit, with and without protection), as two games, one whose weapons are as a kit's last life leaves them and one with a new weapon's values (at a respawn into the same kit, both as the world has them): in the build, at the initialize, the new kit's weapons are alike in both games, every field as above, and nothing else of any weapon changes but the random state (the other kits' weapons not at all); the original leaves them apart; the original and five broken copies (slot 10 left out, the change read from the wrong place, the fire mode left out, every spawn taken for a change, the last tick left out) fail it. `check_revision6_026g.py`, the C tests (AddressSanitizer, UBSan), the packaging tests (44 on Linux, 19 on Windows) and `late_join_026g.py --check-bin` pass.
- **Not run: a game.**

### 3.21 Team Deathmatch's rule counts a death after its own end (found and written 2026-10-15, patch revision 11) — PROVEN: the handler run outside the game, the live signature made again; not run in a game

- **Why.** match.md §37: in two live matches a team ran out of tickets and its players died one by one, and one dead player of that team stayed in the rule's alive mask for the rest of the match; the server saw a player alive and the match ran to the time limit (930 s and 925 s). The same mechanism as §3.9: the death handler (`tdm_rule_core` event 1, 0x316090) returns at once when the rule's completion time (+0x12C) is not -1; the end test 0x316470 sets it (now + 3000) when a team has no tickets and no player alive; the constructor (0x31601D) is the only other writer and the time is not serialized. A rollback over the death that completed the rule loads the tickets and the masks and not the time, and the replay of that death is skipped: the bit is back and stays, and so do the tickets.
- **Where.** 0x3160F1 `0F 85 E6 00 00 00` (`jnz 3161DDh`, after `cmp dword [esi+12Ch],-1`) → six `90`. The jump of the other event (0x3160E4, "not event 1") stays.
- **What is left:** the handler counts every death: the ticket, the alive mask, the respawn flag, the recount and the end test, which sets the time again, later, at every death after the first end (the end test also writes it into the field +32Ch of every player in the alive mask, 0x316500, and 0 into +330h; the respawn rule writes the spawn time plus the spawn point's +20h there, 0x316E90, when that is not 0; the player's constructor sets -1 and 0, 0x2E5303, and its load reads both from the world, 0x2E54D3: a serialized field, LIKELY the protection after a spawn, so the end protects who is still alive until the completion time; what reads it was not traced). Nothing reads the time but the rule (`rule_completed` 0x316520, the end test and the guard; the world's save copies `rule_completed` into a history byte nothing reads, modes_maps.md §11); the match's end is the server's, which sets it 3 s after the first snapshot with a team out.
- **What changes in the 3 s after a real end** (checked 2026-10-15 for the merge): a death there now costs its ticket, clears its bit and runs the end test again, which moves the completion time and the survivors' +32Ch to that death + 3 s. A ticket never goes below 0 (the handler takes one only from a team that has one, 0x31612C). The one case where the result can change: both teams at 0 tickets, one team out, and the other team's last alive players also die in those 3 s: the original's server counted that team the winner (by alive players, 0x316301), revision 11 and the server count a draw (`winner_tdm`). With the survivors protected by +32Ch (LIKELY) such a death should be rare; not seen in the data. Left as it was in 10 and before: a completion time from a world a rollback threw away in which a team was out, but is not out in the replay, stays set (no serialization takes it back); in 10 that client then skips every later death, in 11 it counts them and only writes that stale time into the survivors' +32Ch at each death (a world difference at each such death, which a resync puts right, not a stuck match). Such a rollback was not seen.
- **Checked** (`selftest_026g.py` check 22): the six bytes are the original's in the build without the late join and nops in the default build; the instructions around them; the handler's only jumps to its return are the two named; no relocation under the six bytes and no branch into them; the rule's code touches +12Ch at seven places (the constructor, the guard, the end test's four, `rule_completed`).
- **Run outside the game** (2026-10-15, `client-patches/run_tdm_rule.ps1`, removed 2026-11-26, in the git history; 32-bit PowerShell on Windows 11): the code of 0x316000..0x317000 copied to the same addresses of a process and the handler called on a made-up rule (two teams of two, 5 and 1 tickets), the flag setter 0x316630 replaced by `ret 8`. A death of team 1's last ticket, a second death of the same player (out of the alive mask), the death of its last player: tickets 5:0, alive 0011, time set. A rollback loads the tickets and the mask (1011) and not the time. The same death again: **original** (and the build without the late join): alive 1011, time unchanged, and a later death of team 0 is not counted (tickets 5:0 as before): the live signature of 0x1f07c8fb and 0x7ce977cb. **Revision 11**: alive 0011 again, time set again, and the later death counted (tickets 4:0). This is the handler with its recount and end test, not the game: the rollback itself, the respawn rule and a server reading the world were not run.
- **Revision 11.** `REVISION` is 11. A game of 11 and one of 10 or before part at the first death after a team is out (the older one does not count it): a server asks for 11 (`SRP_MIN_PATCH_REVISION=11`), put in the same change as the ZIP. Before that match.md §28's fix 1 (a server that reads the team as out from its blocks) works with every revision; both together are harmless, the check then never fires. A build without the late join (`--no-late-join`, `--cave=hash-mismatch`) keeps the original handler and says 4.
- **Builds** (revision 11 before §3.22, §3.18 to §3.21): 12 907 128 bytes, sha256 `985ca3410f024a9e391a8f6fd5750295d6c0add8185fc244245c15371400b75a` (no server), `b728a80c62a8da6b0dca46de55236d1e7c4b010190f9c0fddf884e0c998d6ece` (`--server=skhid.link:1234`). Against revision 10 made the same way (`c43bfd8a…ef85e`) the exe differs in the six bytes (file 0x3054F1), the revision byte (file 0x36FC66, `0A` → `0B`) and the PE checksum, and in nothing else (compared byte by byte).
- **Not run: a game.** Not known: whether a rollback crosses the deciding death in every match (the live data say it did in both that ran a team out), and what the field +32Ch does in the 3 s after an end (not traced beyond its writers).

### 3.22 A field-of-view setting (found and written 2026-10-15, patch revision 11) — PROVEN in the code, the projection run with Unicorn, run in a game on an earlier revision

Asked for by players: 0.26g has no field-of-view setting, the camera is fixed at 65 degrees (vertical).

- **The option the game already has.** PROVEN: the video options' constructor (0x262929) makes option 7, a float slider (vtable 0xA06728) of snap 1, labelled `st_fov_option` (the label key at 0x9FD11C, offset +214h of the options; "FOV", "Sichtfeld", "Поле зрения", "Поле зору" in the five localizations), and names its console variable by `mov eax,offset "fov"` at 0x262930 ("fov" at 0xA0659C, pointed to from there alone). The command lookup (0xEB7C0) finds no "fov", so the option is dead: no range and no value. `Settings.as` of `main_menu.swf` maps index 7 of the video tab to `_slider_fov` and settingsTabs_15 declares `_slider_fov`, but no frame places it.
- **uro_fov.** PROVEN: a float console variable (object 0xAA6510, vtable 0x9E7C6C; name "uro_fov" at 0xA281D0 through +10h; value 0xA6FA28, 65.0 in .data; least +44h, most +48h), registered at 0x85ADF0 with the range 0 (`xorps xmm0,xmm0`) to the float 100 at 0xA710D0, saved in `user.cfg`. Its value is pointed to by the registration alone (0x85AE2A): nothing read it.
- **The projection.** PROVEN: 0x242900 is slot 0 of five vtables, by RTTI those of `player_input_handler` (0xA0406C), `game_camera` (0xA04084), `free_fly_camera` (0xA047F0), `demo_camera` (0xA0482C) and `lobby_camera` (0xA09ED8), and pointed to from nowhere else. It pushes far (this+8Ch), near (+88h) and the viewport's aspect, loads the zoom (+90h; 1, a scope's factor while aimed) times 1.134464 (the float at 0xA2D9EC, 65 degrees in radians, read there alone) into xmm0, calls the matrix builder 0xEEE30 (which takes the tangent of half the angle) and returns `ret 8` with the matrix in eax.
- **The float setter.** PROVEN: the setter of every float console variable (0xECB70, vtable 0x9E7C6C, 63 variables) stores a value only when it reads as a float within the least and the most; otherwise it prints its error (0xEC530) and stores the least. So `sensitivity 20` gives 0.01, `s_general_volume 150` gives 0, and a wrong `uro_fov` gives its least. The ranges of all 63 were read by running their registrations with Unicorn. The menu's sliders send values within their range only.
- **The zoom** (PROVEN, 0x1F3480, at every frame): camera (player+F470h)+94h, the zoom at +90h of its camera part, = `1 + (target − 1) × p`, p = the weapon's aim progress (+5FCh, 0..1), target = the fitted scope's `fov_factor` (scope+114h, read from the scope's config at 0x258845) or else the weapon's +5B4h, which the weapon's cook sets to 1 / `aim_zoom_factor` (0x30AB61..0x30AB94); 1 when nothing is aimed. The same function sets the near plane from scope+118h or weapon+5B8h. The configs: `fov_factor` 0.25 in all three scopes (PSO-1, Giperon, Leupold), `aim_zoom_factor` 1.0 (13 weapons), 1.1 (25) or 1.2 (12). 0.10b had the same design: `weapon::instant_aim_start` set the player's target zoom to the scope's `fov_factor` or the weapon's own, `instant_aim_end` to 1, slid linearly over the aim time, and its projection took `cam_fov` (a console variable over `default_vertical_fov`, 60 to 70) × π/180 × the zoom; 0.26g made the angle a constant.
- **The patch** (`FOV_PATCHES` and `FOV_PROJECTION_HOOK` in `patch_026g.py`, only in the builds with the late join): `mov dword [0xAA6554],50.0; nop` for `xorps; movss [0xAA6554],xmm0` at 0x85AE06 (xmm0 is loaded with the most right after; the only branch in, `je 0x85ae06`, lands at its start), the relocation at 0x85AE0D disabled; at 0 the builder would take tan 0. The projection's first instruction (`fld dword [ecx+8Ch]`, 6 bytes at 0x242900, file 0x231D00) becomes `jmp 0xA426240` + nop, to `fov_projection` (offset 576 of `late_join_026g.asm`, 126 bytes in its free part after `query_players`), which pushes far, near and the aspect as the original, computes the angle `65·z + (uro_fov − 65) · max(0, (z − 0.25) / 0.75)` degrees in x87 (`fcomi`/`fcmovb` for the max; the constants 0.25, 4/3, 65 and π/180 after its code), puts it in radians into xmm0, calls 0xEEE30 and returns `ret 8` with the matrix in eax. The rest of the original's body stays, never reached, with the constant's relocation.
- **The setting's slider** (2026-11-06, the owner: "we can move fov to game maybe?"): the Settings' Gameplay tab, exe patch 83 (`uro_fov` in the Settings' call, `hud_options.rs`; `dxvk-option.md`). Until then `mov eax,0xA281D0` at 0x262930 named uro_fov for the video options' option 7, a slider of the Graphics tab; it is the original's again, "fov", no variable's, and the movie binds no control to it. Kept, a video option named uro_fov would write the value it read at the window's opening at every Apply of the video tab (`options_item_float::apply` 0x2616E0 executes its +1Ch on the variable; its initialize 0x2614E0 reads the variable; `options_tab_changed` 0x1FF933 reads nothing again), over the Gameplay slider's.
- **Why that formula:** z = 1 gives uro_fov; a full scope (z = 0.25) gives 65 × 0.25 = 16.25 degrees, the original's, whatever the setting; iron sights (z = 0.909 or 0.833) nearly uro_fov (at 100: 89.9 and 88.9 degrees for 90.9 and 83.3); between, the angle falls monotonically as the zoom goes in (its slope in z is 65 + (uro_fov − 65)/0.75 ≥ 45); through a scope it is `65·z + (uro_fov − 65)(1 − p)`, the setting's part fading with the aim. At 65 every zoom is the original's. A zoom below 0.25 (none in the configs) would get the original's angle.
- **Revision 11**: a camera is not in what a match computes and nothing else read the constant; two games of 11 at different FOVs played one match (below). Revision 11 as a whole does not play with 10 (§3.21), and a server asks for 11.
- **What follows from it for a player:** the lobby, spectator and replay cameras follow the setting.
- **Builds** (revision 11 with §3.21): 12 907 128 bytes, sha256 `3943fe6ebc2c3dc3788d3533401766fc7e79c856d235d520ce8e93ed54de1146` (no server), `8aea6cb41e3df47c6568ea51f593fc0bd76410285c3367cb13aa5db4aa0e3d43` (`--server=skhid.link:1234`). Against §3.21's build of the same server: the six bytes of the hook (file 0x231D00), three bytes of the option's address (file 0x251D31), eleven bytes of the least (file 0x84A206), two bytes of the PE checksum, one byte of the disabled relocation entry and 126 bytes of `.srp` (file 0xC4BC40, `fov_projection`), nothing else (compared byte by byte). `late_join_026g.section.bin`: 7758 bytes, sha256 `8857b5c2b74b5831d7fd833906054d7490e4479927177e850ab253e0ff13c310`, §3.20's but for those 126 bytes (the C part byte for byte the same; the assembly assembled with NASM 3.02, which gives §3.20's 4096 bytes from §3.20's source). `--no-late-join` still gives the revision 4 exe.
- **Checked:** `selftest_026g.py` check 23 (the two sites in place and the hook; "fov" and "uro_fov" and what points to them; `fov_projection`'s read of uro_fov, blend, constants, call, XMM registers and return; the original's body after the hook, the constant's only reader; the five vtables by RTTI; the least and the most; nothing aims inside the sites in place), the hook with the other late-join hooks (check 15) and the relocation check (the table differs from the build without the late join in the two disabled entries, `scene::remove_model`'s and the least's). On Linux with NASM 3.02 the self-test fails the same 70 disassembly-text checks before and after (NASM 2.16.01 spells some instructions otherwise; Windows' checks 7 and 8 and check 21 skipped there). `check_fov_026g.py` (Unicorn) runs the original and the revision 11 projection, 0xEEE30 included, at 50, 65, 74.5, 90 and 100 degrees, zoom 1, 1/1.1, 1/1.2, 0.625, 0.325 and 0.25, three viewports: the matrices are the formula's (the original with the matching constant, a few ulp), a full scope is the original's at every setting, and 65 is the original's at every zoom. Run beside it: every general register and XMM1..7 on return are the original's, the x87 stack balanced, at the precision controls 0x37F and 0x07F. `check_late_join_026g.py` and `check_revision6_026g.py` pass.
- **Run in a game** (2026-10-15, a local server and `srp-bot`, an earlier form of the patch, the zoom multiplied by uro_fov, on revision 2, with `fov_slider_026g.py`'s slider): the lobby and a match, the view following the slider from 50 to 98, the value saved to `user.cfg`. **Run with this revision's exe** (2026-10-15, a local server built from this source, Wine): two games in one match, one at 100 with an SVD and a PSO-1, one at 50 with an SKS; the scope and the iron sights as the formula says, each game started with the setting saved in its `user.cfg`. **Not run:** Windows; the Giperon and the Leupold (the PSO-1's `fov_factor`); a game of 10 with one of 11.

### 3.23 A battery under the floor (found and written 2026-10-15, patch revision 11) — PROVEN in the code, the scan run with Unicorn, a test build run in a game

A battery dropped by a dying carrier can end up under the floor, out of reach for the rest of the match.

- **The scan.** PROVEN: `base_player::detect_usable_object` (0x2D84C0; called at a use's start 0x2D8900, every tick of a use 0x2D86AD, for the prompt 0x246FCD) casts one ray from the eye (player+47Ch) along the view (+46Ch), `usable_objects_detection_distance` long (2.0 at 0xA710D8), through the collision world's `ray_query` (vtable+4Ch: every hit, sorted nearest first; groups 0x114, mask 0x8A). It ORs each hit's collision group (`get_collision_group`, vtable slot 0; the 0.10b enum: walkable 2, hittable 8, usable 80h); a usable object is the result if its `can_use` (vtable+30h) says yes, and at any other hit it stops once walkable and hittable were both seen (0x2D861C `and al,0Ah; cmp al,0Ah; jz`).
- **The use.** PROVEN: at the start the hit's point is stored (player+148h); every tick 0x300830 (vtable+38h) checks the player is alive and the eye within the native distance of that point.
- **A battery.** PROVEN: `victory_item_core::can_use` (0x300710) is at +30h of two vtables only, the usable-object vtables of `victory_item_core` (0xA13E8C) and `victory_item` (0xA0437C). Their +44h, `get_transform` (`usable_object`'s is 0x2F8440), is the battery's own (0x246ED0: `sub ecx,14h; jmp 0x300A20`): the carrier's transform, the container's, or its own.
- **The patch as it was until 2026-11-07** (the NASM `pickup_below_026g.asm` at `.srp`+800h, gone since: the scan is the Rust patch `use_scan` now, the last two bullets): the frame grows by 8 for a flag (0x2D84C9); `call reach` at 0x2D84E9 doubles the ray (relocation 0x2D84EB disabled); `solid` at 0x2D861C sets the flag and goes on where the original stops; `candidate` at 0x2D85BE takes a usable object beyond the native distance or the flag only if it is a battery whose centre (vtable+44h) is below the feet (player+43Ch) and at most 1 m from them across, and makes the feet its point; the original otherwise. The 4 m ray from the eye reaches about 2.3 m below the feet, through any number of floors (kept so on purpose).
- **Revision 11.** A use is in what a match computes: a game with it takes a battery an older game leaves. Patch 21 already makes a server ask for 11.
- **Builds** (revision 11 with §3.21 and §3.22): sha256 `bf289387d1dedf6bf1fd2d8bd41d3d190d1e8bdeae54fa0d6b3e7e882b9842c6` (no server), `6b752ed0a23c03f4eb82111c955fe4bed61f7c087c40f6d78de4c686ecf0c46a` (`--server=skhid.link:1234`). Against §3.22's build: the frame byte, the three hooks, one relocation entry, the PE checksum and the code at `.srp`+800h (compared byte by byte).
- **Checked:** `selftest_026g.py` check 24 and the late join's byte and relocation checks; `check_pickup_below_026g.py` (31 scans of made-up hits, the original and the build).
- **Run in a game** (2026-10-15, two games on Keln, a test build with the same rule that called 0x2F8440 directly instead of vtable+44h): a battery stuck under the floor was picked up. **Not run:** this build; Windows. Not known: which hits the real collision world returns for a battery inside geometry.
- **The whole scan in Rust** (2026-11-07; the asm above is gone, its `.srp`+800h free). PROVEN in the bytes, beyond the scan's line above: the hits are a `buffer_vector<closest_ray_result>` {begin, end, allocator, capacity end} with the multithreaded allocator (0xA8001C), 28h each, `ray_query` (0x77560, ret 18h) appending them and sorting them nearest the origin first (0x78960); the groups are ORed as a word and `test al,al` takes bit 7 of the sum, cleared after every usable hit (so only that hit's); a hit's object (+1Ch) is a `base_physics_object` (`get_collision_group` its slot 0, AX: 0x716C0, 0x7AB10, 0x356D50, 0x357A90), its user data at +0Ch a `collision::game_object` (slot +4 `cast_to_collision_geometry`: 0x2F8BB0 `lea eax,[ecx-4]`, 0x300040 0 elsewhere), and the usable object the first of `query_objects_by_type<usable_object>` (0x2DC390: ESI the result list, the geometry's subscribers +0Ch..+10h, each cast by 0x2DD730 = vtable+20h, `mov eax,ecx` for a usable one) in a second vector of that allocator, freed per hit; `can_use` (+30h, AL) of the five bodies 0x2F8080, 0x300710, 0x305070, 0x31C6B0, 0x31CB10. Every family is from the RTTI (each vtable's locator at -4: `vtables.tsv`). The Rust patch `use_scan` (`rust/patches/src/use_scan.rs`) hooks the start (`use.detect`, 6 bytes, out by the `ret 8` at 0x2D8697), runs the rule (`use_scan/rule.rs`: no address) over those calls in the native's order and writes EAX and the point as it does; the only differences are where the game would read a null (no object, no geometry, an empty list: no usable object here), and that a usable list is freed as soon as its first object is taken (the game frees it after that object's tests). It also answers patch 85 (a dropped gun): an object Use takes now goes first (`weapon_pickup.md`).
- **Checked (the port):** `check_use_scan_026g.py` (55 scans of made-up hits, the original and the build, two of them an empty usable list, the build only; with `--against` the asm build of main 87e5a379f, 72 scans the same: the answer, the point, the ray, every call in order, the frees as a set; an across of 0.98 m in the Rust is caught); `cargo test` of the rule (its order of calls too); `check_engine_026g.py` (the seven new functions, five through vtables); `check_weapon_pickup_026g.py` (the yield). **Not run:** a game with this build.

### 3.24 Replay fixes: the camera after a kit change, a full sound queue, sounds after a seek (found and written 2026-10-15, in patch revision 11) — PROVEN in the code; all three run in a game (the seek also with Unicorn)

Both came up while watching `.sur` files made from match recordings (`replay_sur.md`). None changes what a match computes, so none has a revision number of its own (owner, 2026-10-15): they are in 11. A build without the late join keeps the original's bytes for both.

- **The camera follows its player into another kit** (`REPLAY_REATTACH_THUNK`, `REPLAY_REATTACH_SLOT`). replay_network_client's "is this place mine" (vtable 0x9FF344, slot +0x54 at 0x9FF398) is 0x54E10, `xor al,al` / `ret 4`. The client respawn rule's kit change (0x2678E0) asks it and re-attaches the camera to the place's new kit object when it says yes, as the live client's 0x27B550 does for its own place. The replay never did: it kept the old kit's object as the one watched, and the new kit's weapon got a HUD of 0 + 0x2E4 in `weapon::draw` (0x24502B), an access violation at the watched player's first respawn into another kit, in first or third person. The slot now points at a thunk in the seven int3 after is_player_current 0x242A40 (`mov eax,ecx` / `jmp 242A40h`), so "mine" is "the place the camera is on". The slot keeps its base relocation. The slot's only other caller, 0x1F2990, ends in a `ret 4` that does nothing. **Run**: a replay of a 10-player match followed one player in first person past that player's kit change at 748.5 s, where the exe without it died.
- **A weapon with a full sound queue drops the new sound** (`SOUND_QUEUE_HOOK`, `SOUND_QUEUE_CAVE_SITE`). Each weapon has a queue of delayed sounds, `delayed_callbacks_queue<64>` at weapon+0x9FC (begin, end, capacity end; 0x38 bytes an item). Only the weapon's destructor empties it. Each sound id keeps one item for good, plus a chain of at most 2 or 4 waiting ones. `add` (0x2454A0) drains what is due by the game clock, then pushes without looking; `push_back` (0x245AD0) asserts at 64 (`int3` at 0x245B32). A seek in a replay moves the game clock and leaves the queue as it was. A replay died that way about 50 s after a seek, in the simulation tick (an animation's sound event, `weapon_sound_effect::on_sound_event` 0x2981A0). What filled the queue in those 50 s is not proven: the dump holds no heap.
  - Where: at 0x2454C1, after the drain, `8B 06 8B 4E 04` (`mov eax,[esi]` / `mov ecx,[esi+4]`, esi = the queue) becomes `jmp 835A20h`. At 0x835A20, in the 42 int3 between a `ret` (0x835A15) and the next function, 20 bytes: `mov ecx,[esi+4]` / `cmp ecx,[esi+8]` / `jae` to `jmp 24569Ah`, else `mov eax,[esi]` / `jmp 2454C6h`.
  - Why 0x24569A is safe: it is the game's own exit for a sound past its chain's cap, in the same frame. Nothing between 0x2454C6 and its branch at 0x2454F1 pushes, pops or moves esp. It calls the sound's functor with flag 0, which the sound player 0x297E20 takes as "do not play", and returns with `ret 18h`. The queue is not touched, so no chain pointer goes stale.
  - Effect: while a weapon's queue is full, its new delayed sounds are dropped until it drains, where the game used to die. This is in live games too, where a full queue also killed the game.
  - It also changes live games, but only where a full queue used to kill the game. The owner accepted this (2026-10-15).
- **A replay's seek empties the weapons' sound queues** (`SEEK_CLEAR_HOOK`, `seek_clear`, `replay_seek_026g.asm` at `.srp`+A00h after the pickup code). The seek (0x1EE2E0, esi = game, edi = the target) loads a key frame, sets the clock, re-simulates to the target and sets the clock to the target. The queued sounds kept the old timeline's times, so a sound waited behind them, late by the seek's distance (reloads were heard late), and the re-simulation's sounds all came due at once.
  - Where: for a user seek only (`test bl,bl` / `jnz`: a key frame reached in play takes the jump), `lea eax,[edi-3E8h]` at 0x1EE3A3 becomes a jump to `seek_clear`. It walks every place's three kit players and their 23 inventory slots. For every client weapon (item vtable 0xA0422C, written only by its constructor and destructor), it does what `~weapon` 0x243790 does: destroys the functors (0x245C50, which calls only a functor's manager with "destroy" and plays nothing), sets the queue's end to its begin, and empties the fx history (weapon+828h, the duplicate check). Then it runs the lea and goes back.
  - Replay only: the seek starts from the replay reader `[game+53C8h]`, which only `-match_replay` sets. Its only callers are the replay's seek functor 0x1EF8C0 and the replay movie's slider 0x233E2F. A live game never runs it.
  - Live clock corrections (0x27B5D7) are left alone: clearing there would drop real pending sounds, such as the rest of a reload.
  - Not covered: a weapon in no kit's inventory slot (none found, LIKELY none exist).
  - Run with Unicorn (`check_late_join_026g.py`, `seek_clear`): the seek's end ran on made-up places, kits and weapons. On a user seek every client weapon is emptied, its managed functor is destroyed once and nothing is invoked; items of another class, a key frame in play and the original leave everything as it was.
- **Checked** (`selftest_026g.py`, `test_replay_reattach` and `test_sound_queue`):
  - the bytes of all three sites in the original, in the build without the late join and in this one;
  - the instructions around them;
  - that no rel8/rel32 branch or 4-byte value aims inside the hook or into either padding;
  - no base relocation under the new bytes;
  - push_back's full test uses the same two fields as the cave;
  - `test_seek_clear`: the seek's site and steps, its two callers, the vtable's two writers, the destructor's clear, and the cave's start and end.

### 3.25 The sign-in reports a stale shell_32.dll in the temporary folder (written 2026-10-15 as patch revision 13, never released; in revision 12 since 2026-10-16) — PROVEN bytes, run with Unicorn, not run in a game

One known cheat, "Survarium 0.26e ESP NAT" (`surv_26e_esp_hack_v21`,
`cmtme.exe`, 2014), is an external wallhack: it reads the game's memory from
its own process and draws on a window of its own over the game's. It touches
the game once — it writes a DLL to `%TEMP%\shell_32.dll` and loads it into
the game, where the DLL unloads `bugtrap.dll` and then itself (`ofstream`
`out|binary`, 10 240 bytes, sha256 `a7f7593f…b817`, carved from the exe's
`.data` at 0x40A020). As shipped it does not start against 0.26g: it looks
for the 0.26e window title and its memory offsets are 0.26e's, both in
`cmtme.exe`. A port would change those. Players can patch any client check
out, so this is not proof; it is a first count, to learn whether the cheat
is here at all before deciding whether to worry about it. Only the one file
is checked, because the cheat leaves it behind and never removes it, so it
also catches a PC where the cheat ran in an earlier session.

- **The site** (`STALE_DLL`, full builds only, `stale_dll_026g.asm` at
  `.srp`+E00h): `sign_in_on_connected` finishes the 12-byte version field
  with `mov [edi+8],eax` / `mov [edi+0Ch],dl` at 0x380889 (bytes 8..11 are 0,
  eax being 0; byte 12 is the EULA flag). These two become `call` the cave
  and a `nop`. The cave saves every register (`pushad`), asks Windows whether
  `%TEMP%\shell_32.dll` exists (`GetTempPathA` through `GetProcAddress`,
  then `CreateFileA` with `OPEN_EXISTING` and no access, then `CloseHandle`;
  `kernel32.dll` and the two imports `CreateFileA`/`CloseHandle` are the
  exe's own), restores them (`popad`), and does the two writes it replaced
  with the flags in byte 8: `0x80` the check ran, `0x80 | 0x01` it ran and
  the file exists. Every register but eax is as the game had it; the image
  may be rebased (call/pop-relative addressing, like the other caves).
- **The field**: the text still ends at byte 6, so a server that reads only
  the text (`parse_sign_in`) is unaffected, and the patch revision in byte 7
  (§6) is unchanged. Byte 8 was 0 in every earlier exe.
- **The server** (`login-server/src/lib.rs` `parse_sign_in`, `v026g.rs`):
  reads byte 8 as `cheat_flags`, next to the patch revision, and logs it in
  the sign-in line; `0x01` also logs a warning line with the account and
  address. Nothing else is done with it (the owner: only count at first). A
  shadowban, if wanted, should be delayed, so a caught player cannot tell
  which sign-in flagged them.
- **Nothing a match computes changes**: revisions 11 and 12 play together.
  The two writes do what the originals did; the stack and every kept register
  are restored; the field's length is unchanged.
- **Run with Unicorn** (`check_stale_dll_026g.py`): the hook and its code run
  on the built exe, loaded as it is and again 1 MiB higher (a rebased image),
  with the Win32 functions stubbed. Byte 8 is `0x80` on a clean machine and
  with the file elsewhere or `GetTempPathA` missing, `0x81` with
  `%TEMP%\shell_32.dll`, including a 258-letter temporary folder; a folder
  too long for the name gives `0x80`. Every register but eax is kept, the
  stack is restored, and every handle opened is closed.
- **Checked** (`selftest_026g.py` check 26, `test_stale_dll`): the two
  instructions become the call and a nop (the build without the late join
  keeps them); no relocation under them and no branch into them; the cave is
  `stale_dll_026g.section.bin`, sits after the seek code and before the
  late join without overlap, saves and restores every register, calls only
  itself, the four imports and `GetTempPathA`, branches only inside itself,
  and names only `kernel32.dll`, `GetTempPathA` and `shell_32.dll`. Check 11
  works out byte 8 as the check's.
- **What it is not**: proof, and not a defence. A ported cheat that skips the
  `%TEMP%` DLL, or a player who deletes the file, leaves nothing to count.

### 3.26 The transparent effects scroll their textures as in 0.29 (written 2026-10-16, patch revision 13, README patch 28) — PROVEN in the code, the game's compile run with Unicorn, not run in a game

London's sand and fire (0.29a3 content) are forward_default materials with
`use_uv_scrolling`; 0.26g's forward effect ignores it. The research behind
it: `scratch-london/engine-work-research.md` sections 1 to 3 (not in this
repository); everything below was read again in 0.26g's code for the patch.

- **What 0.29 does** [V, 0.29a3 decoded with `unbcj.py`, compile 0x7F2600]:
  unless `use_sequence` is on it reads `use_uv_scrolling` into bit 6 of the
  shader configuration's byte 0Ch (0x7F286C..0x7F28B1); after the uv
  distortion's constants, with that bit set, it sends
  `uv_scrolling_parameters0 = (0, 0, transparency_map_scroll_u_direction,
  transparency_map_scroll_v_direction)` and `uv_scrolling_parameters1 =
  (emissive_map_scroll_u_direction, emissive_map_scroll_v_direction, 0, 0)`,
  a value the material lacks being 0 (0x7F2CD0..0x7F2E34). The key names end
  in `_direction`; 0.26g has the two emissive ones (its g_stage reads them)
  and not the two transparency ones, which the patch carries.
- **What 0.26g has** [V]: g_stage's compile sets the same bit from the same
  switch (0x1DE4F1..0x1DE533; its configuration at [esp+18h]) and sends the
  same two constants with 0x1A8900 (0x1E0815, `ret 8`, ecx = &float4, then
  the compiler and the name). `fill_shader_configuration_macros` 0x3C9B80
  makes `CONFIG_USE_UV_SCROLLING` of byte 0Ch bit 6 (0x3C9F51, the stack
  followed from the function's start: its three macro helpers are cdecl).
  forward_default's compile (0x1D8F40) keeps its configuration at [esp+50h]
  (zeroed at 0x1D8F90..0x1D8FA3, passed with `lea edx,[esp+58h]` after two
  pushes at 0x1D9100); byte 0Ch is written nowhere else in it; `use_sequence`
  is byte 4 bit 4 (0x1D9075).
- **The keys and the masks** [V in data]: the shader key has a slot per macro
  that `shaders/masks` lists for the shader, `_` otherwise. The retail
  masks list `CONFIG_USE_UV_SCROLLING` for `gbuffer_pass` and not for
  `forward_base` or `vertex_base_z_shifted`, and all 495 retail
  `forward_base.ps` keys have `_` in that slot (`scratch-london/engine-research`
  `masks26.txt`, `sh26.txt`). So with the retail data the bit picks the same
  files. A binding the shader's constant table has no entry for is skipped
  (`shader_constant_table::apply_bindings` 0x3D7F40: no match, next).
- **The sites** (`FORWARD_SCROLL_HOOKS`, full builds only,
  `forward_scroll_026g.asm` at `.srp`+B00h, 540 bytes: after the seek code,
  which ends at +A97h, and before the shell_32.dll check at +E00h):
  - 0x1D90DC `8A 54 24 56 8B 75 10` (`mov dl,[esp+56h]` / `mov esi,[ebp+10h]`)
    becomes `jmp 0A425B00h` and two nops. Both ends of the angle
    attenuation's read meet there (0x1D90D8, 0x1D90DA; al the switch); esi
    and edi are written again before they are read; the flags are not read
    before `and eax,ecx` (0x1D90FD). The entry: `use_sequence` on, nothing;
    else pushad, `use_uv_scrolling` through the game's key check 0xF6C00
    (eax the node, esi the name) and lookup 0xF6B10 (eax the node, edi the
    name; it assumes the key, so the check comes first), a non-zero value
    sets the bit; popad, the two instructions, back to 0x1D90E3.
  - 0x1D94CB `8A 4C 24 57 80 E1 03` (`mov cl,[esp+57h]` / `and cl,3`)
    becomes `jmp 0A425B40h` and two nops. The uv distortion's block ends
    there from both sides (0x1D931E's `jz` and 0x1D94C6, esi 2 on both);
    the flags are written (`cmp cl,2`) before they are read. The entry: with
    the bit, pushad, the four numbers (a float when the value's type word
    +14h is 2, else an integer made a float, as 0x1D9249 reads them; 0 for
    a missing key), two `set_constant<float4>` with [ebp+8], compile's
    first argument, as the compiler; popad, the two instructions, back to
    0x1D94D2. xmm0 is lost; no xmm register is read after 0x1D94CB before it
    is written again.
  - 0x14990F `89 7C 24 2C 8D B3 3C 12 00 00` (`mov [esp+2Ch],edi` / `lea
    esi,[ebx+123Ch]`) in `renderer_context::renderer_context` (0x148570)
    becomes `jmp 0A425C00h` and five nops: right after the last of its 19
    `register_constant_binding` calls (20 in the exe), `scene_time`'s
    (0x1498A6..0x14990A). The entry makes the binding as the game does:
    {&value, 4, name, 0, 4} on the stack, the name the shared string of
    "scene_slomo" (0xE0B50, `ret 4`) held while
    `register_constant_binding` (0x3BCCC0, eax the binding, the resource
    manager [226047Ch] pushed, `ret 4`) runs, then let go (0xE0AE0 at a
    count of 0). The value is a 1.0 in `.srp` (read and execute): the
    binding copies the address and the size into the backend's constant
    host (0x3BCD02..0x3BCD09), which reads it; nothing in 0.26g names
    `scene_slomo`, so nothing writes it [V for the exe's strings; the read
    at every frame is I]. The handle the constructor keeps for its own
    bindings (+5520h, +5524h) is not kept for this one. The stack keeps the
    game's alignment at the call (20h of binding space after pushad).
  - No site holds an address (no base relocation under them), nothing aims
    inside one but its first byte, the build without the late join keeps
    them. The .bin ends with the address it was assembled for.
- **Nothing a match computes**: shaders and their constants only. Revisions
  12 and 13 play together; a server need not ask for 13 (one that offers the scrolling shaders
  in a patch does: its minimum revision is at least that patch's number).
- **Run with Unicorn** (`check_forward_scroll_026g.py`, the image as is and
  rebased by 1 MiB with its relocations): the original's and the build's
  compile from 0x1D8F40 to its `ret 0Ch` on 11 made-up materials (the
  config's two helpers, compile_begin, set_texture, set_constant<float>,
  <float2>, <float4>, the colour conversion, color_write_enable, end_pass
  and end_technique being stubs that record what they are given): the
  build's calls from the exe are the original's with the original's values,
  compile_begin's configuration differing only in bit 6 of byte 0Ch and only
  when the switch is true and `use_sequence` is not; its own calls are the
  two constants with the expected values, right after the uv distortion's;
  every register after both hooks and at the return is the original's; no
  lookup of a missing key. The third hook against the game's own
  `scene_time` binding (0x1498A6..0x14990F) with the same stubs and three
  made-up name counts: the same calls, the name `scene_slomo`, the value
  1.0 in `.srp`, the same alignment at the call, every register and
  [esp+2Ch] after the hook as the original's.
- **Checked** (`selftest_026g.py` check 28, `test_forward_scroll`): the
  sites, the original's instructions around them, the configuration's
  accesses in compile, g_stage's code, the fill function's bit, the
  constructor's bindings, no relocation under and no branch into a site,
  the code's only calls (0xF6C00, 0xF6B10, 0x1A8900, 0xE0B50, 0xE0AE0,
  0x3BCCC0) and jumps back, the exe's texts it reads and its own data.
- **Not proven**: a game was not run; no scrolling shader exists in any
  archive yet (London plan, phase 2). That an unbound constant host holds 0
  (why `scene_slomo` is bound at all) is not proven; the binding makes it
  1.0 either way. That the GPU draws 0.29's shaders in 0.26g correctly is
  the London plan's phase 0, not this patch.
### 3.27 "Watch replay": the lobby's link starts the updater (written 2026-10-15, patch revision 14, README patch 29; first written as revision 12 at `.srp`+B00h, then as revision 13 at +DA0h; moved to +220h on 2026-10-16, when revision 12's patches' mount, revision 13's scrolling and the shell_32.dll check had taken the rest of the first page) — PROVEN in the code, the handler run with Unicorn; not run in a game

The lobby's History asks the server for a replay; the server sends `9E` with the link `replay <id 8 hex> <token 32 hex> <sha256 64 hex> <size>` (shown: no), and the movie's **Download and watch** calls `ExternalInterface.call("video_tutorial_link_clicked")` (contract: `private/lobby-movie/live/CONTRACT-R1-REPLAY.md`).

- **The original handler** (PROVEN, read 2026-10-15): the name `video_tutorial_link_clicked` is entry 106 of the callback names at 0x9C56C8 (0x9C5870); the handler 0x28CDA0 is in the file once, as the delegate's `mov eax,28CDA0h` at 0x283053, and no call or jump goes to it. Thiscall, one argument, `ret 4`, al = 1. It takes the lobby client from its owner (`[[esi+9Ch]+53ACh]`, vtable+3Ch, in eax at 0x28CDB6), then `ShellExecuteA(NULL, "open", client+1E6144h, NULL, NULL, SW_SHOWNORMAL)` through the delay-loaded SHELL32 import at 0xAEFE74, then `enable_element("root.statusPanel.videoTutorial", 1)` (0x22A660). Any text the server sent was opened as a file, a program or a URL.
- **The buffer** (PROVEN): lobby client +1E6144h. Its five uses in the file: emptied at 0x26F34F (`mov [ebp+1E6144h],bl`); filled by the 9E reader (0x2713A0: a show byte to +1EE611h, a u16 count of UTF-16 units into a 0x1F8-byte stack buffer, `WideCharToMultiByte(CP_UTF8, 0, ..., client+1E6144h, 2 × count, ...)` at 0x27143E, then a zero at the end, 0x271444; a failed conversion leaves an empty string); tested for empty at 0x2768A1; opened by the handler. It always ends with a zero.
- **The patch** (`REPLAY_LINK_HOOK`, `replay_link_026g.asm` at `.srp`+220h = 0xA425220, 472 bytes, ending at +3F8h, in the builds with the late join only; after the upload code, the default server's stub and its address (+1A4h, or +21Dh at the most with the longest address) and before the patches' mount at +400h (section 0.2), nothing else in between): `6A 01 6A 00 6A 00` at 0x28CDB6 becomes `E9 65 84 19 0A 90` (`jmp 0xA425220` / nop). No base relocation is under the six bytes and nothing aims inside them. `replay_link` (pushad; its own address by `call/pop`, nothing absolute) reads the buffer byte by byte against its pattern: the literal `replay `, a run of 8 lower-case hex digits, ` `, 32, ` `, 64, ` ` (a pattern byte 80h + n is a run of n hex digits), then 1..10 decimal digits and the zero; a zero matches no literal and no class, so it never reads past the string. Anything else: `popad / mov al,1 / pop esi / ret 4` and nothing more. A match: `GetModuleFileNameW(NULL, buf, 520)` (IAT 0x870074; a path of 520 units or more, none, or one without a backslash does nothing), the folder with its backslash as the working folder, `<folder>updater_skhid.exe` as the program (a fixed name in the code; the link is never a program), the command line `updater_skhid.exe <link>` (the updater reads no first argument: `updater_logic::replay::command`), `CreateProcessW` (not imported: `GetProcAddress(GetModuleHandleA("kernel32.dll"), "CreateProcessW")`, IAT 0x87003C / 0x870084) with no inherited handle, no flags and this environment, then `CloseHandle` of both handles (0x870040). The frame is 0xE84 bytes, under one page. ShellExecute is no longer called, so no file association, no shell and no zone prompt is involved; `enable_element` is not called.
- **Why nothing else changes:** the handler is reached only through the delegate; the code before 0x28CDB6 is the original's; the registers the callee must keep are restored by `popad` and the original's own `pop esi`; the direction flag is clear on return (`cld`). The rest of the original's body stays in the file, never reached (its relocations untouched).
- **Revision 14.** Nothing a match computes: 11 to 14 play together. A server sends a replay link only to a game that says 14 or more (`session::v026g::replays::MIN_REVISION`; an older game would hand it to ShellExecute: a file name that does not exist, so nothing opens; not tried). Revisions 12 (no signature check, the patches' mount, the shell_32.dll report) and 13 (the forward effect's scrolling) have no replay link.
- **Builds:** without a server sha256 `df9e66463bd8cb4bc4fa2536d87bc39fd7bfa8b17a0ebd184cb18392264a60ae`, with `--server=skhid.link:1234` `0ad0132a767dc87c571065b1c9cbe7071f152ae5fc26cc1b5f0fbdc629ebcf49` (12 907 128 bytes each). Against revision 13 made the same way by the tool of `main` decacfa (`7929b863…d842`, `94c3b0fc…16ae9`) they differ in the PE checksum (file 0x170, 2 bytes), the hook (file 0x27C1B6, 6 bytes), the revision byte (file 0x36FC66, 0D to 0E) and the 472 bytes of code at file 0xC4AC20, and in nothing else (481 bytes; compared byte by byte). (Before the move, as revision 13 at +DA0h on the never-released signed revision 12: `4aee61b7…45f3`, `ab5dd99e…aebe`; at `.srp`+B00h on revision 11: `80fe17f7…e7fa`, `2de2f1bc…9af2`; that code was 597 bytes, its pattern one byte per character.) `--no-late-join` still gives the revision 4 exe byte for byte (`3bd35a20…39fd`).
- **Checked:** `selftest_026g.py` check 29 (the hook in all three builds, the handler's instructions, the import and the strings, the name table entry and the one reference, every use of the buffer, no branch into and no relocation under the hook, `replay_link`'s IAT slots by the import table, its only exit, its pattern and fixed name) and check 15's layout of the first page (the code at [+220h, +3F8h), also with the longest default server, whose first page ends at +21Dh); 1114 checks in all pass. `check_replay_link_026g.py` (Unicorn 2.1.4) runs the handler from 0x28CDA0 on a made-up owner and lobby client, the Windows calls as stubs: the original opens every text with ShellExecuteA and enables the element; the build starts `<folder>\updater_skhid.exe` with `updater_skhid.exe <link>` and the folder for 16 good links (sizes 1 to 10 digits, all hex digits, folders with spaces, Cyrillic letters, a UNC path, the longest path that fits) and starts, opens or enables nothing for 83 other texts (other prefixes and case, every field one short, one long, upper-case, with `"`, `&`, `|`, `\`, `/`, `:`, `.`, `%`, `^`, a non-ASCII letter or a zero; extra and missing spaces, tabs, line ends; a signed, hex or 11-digit size; programs, paths, UNC, URLs; a 4000-byte text; an empty buffer) nor when Windows says no (a cut path, a folder too long for the name, no folder, no path, no kernel32, a failed start: nothing is closed that was not opened); the registers, the stack and `ret 4` as the original's. **Not run:** a game; Windows' own `CreateProcessW` from the game.

#### The game's `-match_replay=` (read 2026-10-15) — PROVEN unless tagged

- The command line is the ANSI one: `GetCommandLineA` at 0x12504 → 0xDE300, which drops the program's name (a quoted name up to its closing quote, else up to the first space or tab) and copies the rest into a 4 KiB buffer (0xA7DDDC, bounded by 0x12780).
- The keys are read once by 0xDF020: spaces and tabs part them; a key starts with `-` (or `--`) and ends at a space, a tab or `=`; after `=`, a value that starts with `"` runs to the next `"` that has no `\` just before it (0xDF1E3..0xDF20F), the quotes not kept; any other value runs to the next space or tab. **So `-match_replay="D:\My Games\...\srp_x.sur"` is one value with its spaces.** The value is copied with no bound into a 0x200-byte stack buffer (0xDF25A) and by `is_set_as_string` (0xDDEB0) into the 0x200 bytes at `[ebp-278h]` of `on_base_resources_created` (0x1EAE64): a value of 512 bytes or more overruns the stack (the original's own fault; the updater never gives one).
- The replay's name is then cut to 259 bytes (0x1F02E4..0x1F02EC: `0x12780` into a 0x104-byte buffer), and a name that starts with `\\` or has `:` before any `\` (0x41050) is a path used as given, `.sur` not added (0x1F0307..0x1F0311).
- The engine's file layer opens with `CreateFileA` (0x400C8; LIKELY the replay reader's path to it, 0x1F05BA → 0x1F01B0, not followed to the end). Either way a character the ANSI code page does not hold is lost in `GetCommandLineA`.
- **What the updater gives:** the full path in quotes when the ANSI code page holds every character of it and it is at most 259 bytes; else its short (8.3) form when that does; else it tells the player (`client/updater/README.md`, "Watch replay"). A path cannot hold `"`, and it ends in `.sur`, never in `\`.

### 3.28 One upgrade on several items: taking it off names the item (written 2026-10-17, README patch 30; the revision is the release's) — PROVEN in the code, the lobby code run with Unicorn; not run in a game

The owner's rule (2026-10-16): one camouflage or decal of the stash on any number of items at once, later weapon attachments too (`items.md` §6 has the client's model, which holds that as it is). Two things of the lobby named no item:

- **`46 02`** (PROVEN): Flash calls `drop_upgrade_item(<the item the upgrade window shows>, <upgrade>)` (the window's drop and cancel; `on_item_sold` with the camouflage's `is_attached_to`). The callback is the delegate `{lobby ui, 0x29A9D0}` (`mov eax,29A9D0h` at 0x2818FA, its one reference; the name `drop_upgrade_item` at 0x9C56E8). The handler reads the arguments' values at `[[ebp+8]+8]` +8 (the item, esi) and +20h (the upgrade, edi), logs `ui: detach_upgrade[%u] from [%u]`, takes the kit (`[[ecx+6A0h]+4620h]`) and the lobby client (owner vtable+3Ch), and calls 0x2708C0 (its only caller), which writes `46 02 <kit> <upgrade>` (new_packet 0x37A0E0, mutable_buffer::resize 0x7AB30, enqueue 0x379640). After the call it only pops what it pushed and returns `ret 4`.
- **`83 46 02`** and **`83 46 01`'s detach_first** (PROVEN): both call `process_detach_upgrade` 0x275220 (`ret 8`: the lobby client, the upgrade; its only callers 0x27558B and 0x275760, and its address is in the file nowhere else). It sets the upgrade's `is_attached_to` to 0 (`update_inventory_item` 0x287CC0), then finds **the first item of the inventory holding it** (`find_if` 0x277CF0 over lobby client+1EA978h, items 0B4h apart; its only call, 0x27534D, cdecl), and takes the record off that item (0x2775B0, 0x277520).

**The patch** (`SHARED_UPGRADES_HOOKS`, `shared_upgrades_026g.asm` at `.srp`+700h = 0xA425700, 181 bytes, entries at +0, +60h, +80h, +90h; in the builds with the late join only; after the patches' mount, which ends at +6C3h, and before the pickup code at +800h):

| site | original | patched | code |
|---|---|---|---|
| 0x29AAD5 | `push edi / push ecx / call 2708C0h` | `call 0xA425700` + 2 nops | `drop_upgrade`: reads the item as the handler does, writes `46 02 <kit> <upgrade> <item>` with the game's three packet functions (one resize of 13 bytes), keeps ebx, esi, edi, ebp |
| 0x275756 | `mov ecx,[eax] / push ecx / add eax,4 / push ebp / mov [esi+4],eax / call 275220h` | `jmp 0xA425760` + 10 nops | `detach_answer`: reads `<upgrade> <item>`, calls process_detach_upgrade with the item as a third argument, takes it off the stack, jumps to the case's end 0x275765 |
| 0x275589 | `push edi / push ebp / call 275220h` | `call 0xA425780` + 2 nops | `detach_first`: the same with the answer's host (ebx) |
| 0x27534D | `call 277CF0h` | `call 0xA425790` | `find_host`: the item whose id is the third argument (`[esp+58h]` there: above the call's return address, the three cdecl arguments, four registers and the function's 2Ch, its return address, the lobby client and the upgrade), or the end; with 0, the original find_if |

No base relocation is under a site, nothing aims inside one, and the code holds no address (relative calls and jumps only), so a rebase changes nothing. Then `process_detach_upgrade` takes the record off that item if it holds it, as before; every other item keeps its record. The upgrade's `is_attached_to` is still set to 0 first; the full inventory the lobby sends after each answer makes it again from all the records (`fill_inventory_contents`), so the stash shows a cosmetic that is still worn elsewhere as worn.

- **Wire:** `46 02 <kit> <upgrade> <host>` and `83 46 02 <upgrade> <host>`, the host appended. The lobby reads only that form (`requests.rs`): a game without the patch is refused at sign-in by the release's `SRP_MIN_PATCH_REVISION`, and its short `46 02` is an unreadable request (`st_cannot_relocate_item`).
- **Nothing a match computes:** the lobby only. A game with it and one without play together.
- **Builds:** without a server sha256 `0e1438823aff1da32916798467af910cfff0f7345e7b6103497e551f20f85087`, with `--server=skhid.link:1234` `019f2c678fa5e69e9fea60fa73ecbf2c8f7fcf9803b3dd7e2a44474b6da711de` (12 907 128 bytes each, the revision byte REVISION's). Against the builds of `main` 01eb96a (`9ef299c0…7aa1`, `b937e86f…3ad0`) they differ in the PE checksum (file 0x170, 2 bytes), the four sites (files 0x26474E, 0x264989, 0x264B56, 0x289ED5: 4, 7, 15 and 7 bytes) and the code at file 0xC4B100 (171 bytes that are not int3), and in nothing else (197 bytes; compared byte by byte).
- **Checked:** `selftest_026g.py` check 31 (each site in the original, the build without the late join and this one; the callers of the replaced calls; the handler's reads of the arguments and its epilogue; the code's only calls and jumps; no relocation, nothing aiming inside) and check 15's layout of the first page. `check_shared_upgrades_026g.py` (Unicorn 2.1.4) runs the original's and the build's drop handler from 0x29A9D0 and `process_succeeded_inventory_action` from 0x275520 (with the game's own searches and vector code; the packet functions, `update_inventory_item` and the log filter stubs) on inventories where one camouflage is on two vests and a decal on two: the original sends `46 02 <kit> <upgrade>`, takes it off the first vest for `83 46 02` and for `detach_first`; the build sends the item too, takes it off the vest named and no other (the item 0: the original's search; an item that does not hold it or no item: nothing), reads the message to its end, and `detach_first` moves a decal between the slots of one vest while the other keeps it. **Not run:** a game.

### 3.29 A kit chosen before the match starts is played at once (written 2026-10-17, README patch 31, the next release's revision; the rules: `kit-change-before-start.md`) — PROVEN in the code, the places' and the respawn rule's tick, the spawn, the view and the hud run with Unicorn; 3417c05 run in a game

The owner's wish: a kit may be changed while the match loads, not only after a death; the player then plays the new kit at once, where it stands, with no death and no penalty, and only before the match starts.

- **How a kit is chosen today** (PROVEN). The in-match hud shows the kits (`root.show_profiles_selector`, called only by 0x2383B0 at 0x238451) when the local player's `m_is_alive` (+33Ch) turns false and hides them when it turns true (`game_world_ui` 0x23B740, the transition at 0x23B7B3..0x23B7F7; 0x2383B0 also gives the hud the cursor, 0x23A930). The movie's `profile_changed` (a tab clicked) calls 0x233F06 → 0x1F8070, which queues a profile input {place, kit} at the game's time (0x1FB730, sent as 0xDE, relayed as 0xF3 to the others) whatever the player's state, then hides the kits. Each tick the place's tick 0x321790 makes the newest kit choice at or before it (the list `[core+89D8h]` + place×480h, kept in time order, §3.19) the place's next kit (place+0Dh, if under 3 and that kit has a player); the respawn rule's spawn (0x316DA0) makes the next kit current (0x316DE3). So a choice is played at the next spawn, which comes only after a death (0x316AA0) or the first entry (0x316BC0).
- **What the tick does** (0x316820, slot +50h of the respawn rules' vtables 0xA16014, 0xA16084, 0xA06D1C; `[esp+8]` the tick's time, `ret 0Ch`): per place the current player (0x2D0AB0); a place whose respawn time (rule+138h) is now goes to its team's list, a player in the world (+33Fh) to the list of the living; slot +54h (0x3171D0) gives points; each spawned place's player, when in the world, is taken out (vtable+24h with 1, 0x2DA790: an alive one through 0x2D99C0, which clears `m_is_alive` and counts nothing; the weapon put away; magazines and slots back into the store, 0x2FD2D0) and spawned (slot +5Ch with the place, the point and the time). The spawn reads only +8 (the position), +14h (the yaw, which 0x2DAB70 stores at +490h; the pitch passed is 0.0) and +20h (protection ms: then the damage model's `m_invulnerability_time_in_ms` +32Ch = time + it, found through the player's +108h vtable+8, 0x1F1790 → player+2E0h) of its point; on a change of kit it tells the client rule's view (+60h, 0x2678E0) and the statistics handler (vtable+2Ch, the client's empty `ret 10h`, 0x2DED60). No rule event: no death, no ticket.
- **The state and the statistics** (PROVEN). The time rule writes its state to core+18FE4h at each change (0x317EFC waiting, 0x318291 countdown, 0x31816B in process) and in deserialize (0x318025): 1 waiting, 2 countdown, 3 in process. Nothing in the simulation but the batteries (0x3148B3) reads it: before the start a player could move and fire as in play, but the client's input is in its warmup mode then (below). A place's record of the shared statistics is at handler+8 + place×1F8h (0x2F5AE3): `events[28][3]` u16 (0x335750), then `received_damage[20][3]` f32 (0x3353C0), 198h bytes in all. The feet are player+43Ch (the matrix +40Ch, which deserialize 0x2DB8B9 and the tick 0x2D9461 write and the controller is set from).
- **The pre-start camera and input** (PROVEN; the bug of the first build). The client's time rule ticks through 0x267AA0 (its node, 0x267A75): `logic_tick` (0x318100), then, for a tick first played (`time > [core+18FC4h]`, 0x267AD2) and a state other than the one the network client keeps for the camera (+1F1C60h, 0x267AE6), it keeps the new state (0x267AFB) and calls 0x27B1A0: the local player bound, then the player camera with the first person input (`switch_to_player_camera(1)`, 0x1F8200: the input handler's mode 0) in play (state 3), else the warmup's (`switch_to_warmup_camera`, 0x1F8190: mode 3, `process_warmup_mode` 0x242200, no movement) (0x27B1C8..0x27B1E5). The first world sets it the same way (0x27C147). The view of a spawn into another kit (0x2678E0) binds the new kit's player as the local one and then always calls `switch_to_player_camera(1)` (0x26794D): in the first build's game test (2026-10-17, two games, map 78) the kit changed and the player was then in first person and free to move during the countdown. A death and a respawn into another kit before the start did the same in the original.
- **The patch** (`KIT_CHANGE_HOOKS` and `KIT_PICK` in `patch_026g.py`; `kit_change_026g.asm` at `.srp`+EC0h, 319 bytes):
  - the tick's `push ebp` / `mov ebp,esp` / `sub esp,34h` (0x316820) become `jmp kit_change` and a nop. With the state 1 or 2, each place of the match (up to the end of the core's places, +1845Ch, as `active_player_ptr` 0x2D0AB0 checks: their buffer holds 20 and the entries past a match's places are as memory had them, an earlier match's dangling players among them) whose next kit is another (under 3, with a player), whose player is alive and in the world (a respawn time is set only for a dead player and an entering one is not in the world: none is due to spawn) and whose record is all zero is respawned: out of the world (vtable+24h, 1), then the spawn (rule vtable+5Ch) with a point on the stack: +8 the feet, +14h the yaw, +20h what is left of its invulnerability (+32Ch less now; when it is -1 or not after now, -1 less now, which the spawn adds to now: -1, not invulnerable, and +330h 0. A protection of 0 makes the spawn write neither and leaves the new kit's damage model with what an earlier life of that kit gave it, which a game that loaded a world since does not have: the world holds the kit in use's player alone, so the worlds' hashes would part). Then the three instructions and back to 0x316826;
  - `push 1` / `call 0x1F8200` at 0x26794D become `call kit_view` and two nops: the player camera when the network client's +1F1C60h is 3, else `switch_to_warmup_camera` (edx = the game world), as 0x27B1C8 decides;
  - `call 0x23A1A0` / `push 0` at 0x23B7DA (the transition to alive) become `jmp ui_alive` and two nops: the call, then 0x2383B0 with 1 when the network client's +1F1C60h (`[[[hud+18h]+9Ch]+53ACh]`, the client 0x23B74F reads) is not 3, else 0, then 0x23B7FC;
  - `lea eax,[ebp+0D0h]` at 0x23B7FC (every update) becomes `call ui_start` and a nop: a live local player gets 0x2383B0 with 1 while that state is not 3 and with 0 when it is (0x2383B0 returns at once when the kits are as asked);
  - `push 0` / `mov eax,ebx` / `call 0x2383B0` at 0x233F28 (the `profile_changed` callback, after it queued the pick through 0x1F8070) become nine nops (`KIT_PICK`). The original hid the kits after every pick and the hud's cursor with them (0x2383B0 → 0x23A930 with 0); with the second build the switch's own change of the local player then showed them again (0x2383B0 → 0x23A930 with 1, which puts the cursor at the centre of the screen: the only place the hud sets it, besides a key at 0x25CF08): the second game test (d8acf39), "clicking on a new set resets cursor". Now the kits stay shown and the cursor where it is, for another pick, before the start and on the death screen alike; they are hidden when the player becomes alive in play, as before (0x23B7DA).
  - No site holds an address; nothing branches into one (the checks read every rel32 and rel8 of `.text` and every relocated pointer).
- **The camera stood still before the start** (PROVEN; the owner, 2026-10-18: "once we added the ability to switch kits at start up, it is no longer possible to move the camera around"; then, of the first fix, which let every move turn the camera: "it should rotate when the left button is pressed, just like in the lobby", "and scrolling for putting the camera further, just like in the lobby"). The warmup camera turns by the mouse: the player's input handler (game world+4D58h, vtable 0xA04048, `input_priority` 10) adds each move up in its `on_mouse_move` (0x240200: +338h, the wheel into +348h), and its end of the frame (0x241170) plays mode 3 as `process_warmup_mode` (0x242200): the distance +354h plus the wheel of the frame (0x242219, stored with no limit; 1.0 from the constructor, 0x23FDE7), the yaw +34Ch and the pitch +350h plus the turn (0x24225E, no limit either); the player's input gets no turn (it is built in mode 0 alone, 0x241250). The input world gives a move to its handlers in their priority's order, lowest first (`add_handler` 0x3B7D60 inserts by vtable+10h with a lower bound, 0x3B8010), and stops at the first that answers 1 (0x3B9F10..0x3B9F32; the move is the mouse's +4, +8, +0Ch, read again for each handler; the mouse is the world's +28h, 0x3B7FB0, the buttons held its +10h, the left one bit 0, 0x3B9610). The game world's own handler (game world+1F8h, vtable 0x9FC588, priority 7: before the player's) moves the hud's cursor in its `on_mouse_move` (0x25D0E0: the system's cursor, [handler+4B70h] vtable+0, then the hud's pointer, game world vtable+30h = 0x25D160, which keeps it at game world+8Ch, +90h) and answers whether the cursor is shown (hud+2DCh, the hud being game world+1FCh). The kits show and hide the cursor with them (0x2383B0 → `show_cursor` 0x23A930; the kits at hud+2DFh), so the kits patch 31 shows before the start gave every move to the cursor and the warmup camera none.
  - **The lobby's character view** (`lobby_camera`, vtable 0xA09EB4, priority 10, before the lobby menu's 100, 0x21E9A0; `on_mouse_move` 0x283D30): the wheel moves its distance by 0.001 a unit (0.12 a notch, nearer when it turns forward); while a button of mask 52h is held (the mouse's buttons 2, 5 and 7: the right one, not the left, which is the menu's) a move turns the camera and is not the menu's, so the cursor stays; the first move after the release puts the system's cursor back where the drag began (0x29A680). Its tick (0x283EF0) keeps the distance within 1.5 (0xA7AFA4) and 4.6 (0xA2DB0C) and the pitch within ±60° (0xA2DB08, 0x9C56C0).
  - **The patch.** `WARMUP_LOOK_HOOK`: the first four instructions of 0x25D0E0 (ten bytes) jump to `warmup_look` (`warmup_look_026g.asm` at `.srp`+D40h, 184 bytes, after the weapon preview's draw, before the shell_32.dll check; its state, 12 bytes, at the late join's state page +E20h, after the weapon preview's, found from its own address). While the kits are shown (hud+2DFh; the cursor with them), the player's input handler exists (game world+4D58h, 0 while no local player is bound, 0x242CEE) and is in mode 3 (set by `switch_to_warmup_camera` 0x1F8190 alone; the warmup camera is the pre-start's, 0x27B1C8, and kit_view's), at every move:
    - a button of 52h held: a drag at once; the left button held: the moves since it went down add up (|x| + |y|), and past 8 it is a drag; before that the move is the cursor's, so a click stays the selector's. A drag begins by keeping the hud's pointer (game world+8Ch, +90h) and moving the pointer to (-128, -128) (vtable+30h): a press on a kit is let go outside it (the release is handled before the move, 0x3B9E50, at the pointer's place) and picks nothing. In a drag every move answers 0: it goes on to the player's handler, which turns the camera (and moves it by the wheel), and the cursor stays;
    - no button held: a drag ends (`drag_end`, `warmup_limits_026g.asm` at `.srp`+A98h, after the seek code) with the pointer and the system's cursor back where it began (game world vtable+3Ch = 0x25D130, as the lobby puts its cursor back); a move of the wheel then goes on to the player's handler with the mouse's x and y of the frame made 0 (the wheel alone: nearer or further, no turn, the lobby's step); any other move is the original's (the cursor's, 1).
    Any other time the ten bytes run as they were (then 0x25D0EA).
  - `WARMUP_KEYS_HOOK`, a button held from before the start (PROVEN; the owner, 2026-10-19: "players will shoot immediately once match starts"). `vostok::input::platform::mouse::process` (0x3B9D90; the buttons held now at the mouse's +10h, the frame before at +20h) tells the handlers (vtable+8: the input world, the code, the kind; until one answers 1) of each button gone down (kind 0, then 2), let go (1) and still held (2, at every frame); the codes are 151h + the button's bit (0x3B9CA0), the left one 151h. The game world's `on_mouse_key_action` (0x25CF60, priority 7) takes them (1) while the cursor is shown (handler+2E0h): the kits before the start, the death screen. The player's `on_mouse_key_action` (0x23FF50) keeps each kind as the action's state (handler+98h, 0x242580) and `action_present` (0x242460) answers for an action with any kind queued; the play step (0x24128A..0x2421B0) asks it of 35 actions and of only three for a press, so a drag still held when the kits went at the start came to the player's handler as kind 2 at the next frame and fired the weapon, and as kind 1 at its release and fired once more (aimed, with the right button; a pick held through a respawn the same). The owner, 2026-10-19, on the first writing, which gave the release on: "when mouse is released one shot still happens". The first five instructions of 0x25CF60 (ten bytes, no absolute address under them) jump to `warmup_keys` (`warmup_keys_026g.asm` at `.srp`+9A8h, 88 bytes, after the suicide key, up to the seek code; the buttons marked in a dword at the late join's state page +E30h, after the warmup look's): a mouse button's kind 0 while the cursor is shown marks it, its kind 1 unmarks it; while the cursor is not shown a marked button's kind 2 is taken there (`inc eax; ret 0Ch`: al is the button + 1, not 0, and the input world tests `al` only; the player's handler not told), its kind 1 unmarks it and is taken the same, and its kind 0 (a release missed) unmarks it and runs on; anything else runs the ten bytes and goes on at 0x25CF6A. The player's handler only misses the held states and the release of a press it never had: nothing a match computes changes.
  - `WARMUP_LIMITS_HOOK`: `movss [esi+350h],xmm0` at 0x24225E (eight bytes) becomes `call warmup_limits` and three nops: the pitch stored within ±60°, the distance within 1.5 and 4.6, as integers (a positive float's bits order as signed integers, any negative one is below, a not-a-number is past the limit); eax and edx are written after it before they are read. The warmup camera so starts at 1.5 (the stock 1.0 is nearer than the lobby's nearest).
  - The death screen (the player's handler in mode 0 or 2), a replay's cursor without the kits, or no local player: the original's. Nothing a match computes: the warmup mode gives the player's input no turn.
- **The order of a tick** (PROVEN). The world's tick (0x2D1E20) goes through seven tick lists from core+18840h in steps of 10h (0x2D1E3F..0x2D1E66), each sorted by its nodes' keys (0x2D1D20); a key is the core's counter (`[core+18FB0h]`) at registration. The places' nodes (place+10h, the tick 0x321790) go into list 0 when a place enters (0x2D28F6..0x2D2900), keyed at the slot's bind (0x321877); the respawn rule's node (rule+11Ch) into list 0, keyed when the rule is given the core (0x316A3A..0x316A5A); the time rule's (rule+110h) into list 1 (0x318070..0x31807A). The core binds its places (the loop at 0x2D3880, its counter 0 from 0x2D385A) before it gives the rules the core (0x2D3B2B..0x2D3B47) in one function: in the original exe the places' keys come first. In the builds with the late join (every build this patch is in) the bind is the late join's `bind_slot_reserved`, which binds each place with a counter of its own from (place+1) << 16 and gives the core's back after: the places' keys are (place+1) << 16 + n, the rules' come from the core's counter, from 0. So in each tick of the build: the respawn rule (this patch's pass, then the tick's spawns), then the places, which take the tick's kit choices, then the time rule. Hence:
  - a choice for a tick before play is the place's next kit from that tick on and switches at the next tick;
  - a choice for the last tick before play switches in the tick whose time rule begins play, before the change: the view gives the warmup (the camera's state is still the countdown's), then the time rule's change of that tick, first played, gives play's camera like everyone's;
  - a choice for the tick that begins play, or a later one, is the next life's kit (state 3 when the respawn rule runs next);
  - on the death screen a respawn at a tick takes the last choice for a tick before it; a choice for the respawn's own tick is the life after's;
  - every game keys its places and rules alike (the late join keys each place by its number, whenever it is bound), so every game has this order;
  - a game that gets a choice late plays the ticks again from a world before it (a rollback) and switches at the tick the choice is for, as every other game; a choice the server moved (0xF4) or discarded (0xF5) is moved or dropped in its owner's game too (`game.rs::profile_input`), so every game has the same list;
  - the camera follows the state of the newest tick first played: a rollback that plays a switch again after play began leaves the player camera (`kit_view` reads +1F1C60h, which only a first play changes), and one that plays the start again does not change the camera (0x267AD2). No order of the two can leave a player in the warmup in play.
- **The hud and the start.** The selector is shown or hidden by the same state as the camera, for a live player at every update: shown while it is not 3 (after a pick too), hidden at the next update after it is 3. A pick in the last frames is for the game's current tick: before the start tick it switches (and the start then releases the player), from it on it is the next life's kit.
- **Late joiners.** A newcomer comes into a match in play (the server takes players in only then): its slot is bound with its first kit (the lowest the match loaded) current and next (0x32182D), it spawns in it, the state is 3 at its first spawn, the hud does not show the kits and the pass does nothing; a choice of its is for its next life. The same on `main`.
- **Why every game does the same.** All the pass reads is in the world or follows from it at that tick: the state, the places' kits, the alive and in-world flags, the statistics, the transform and the damage model. Patches 18 and 20 give the new kit's weapons their spawn state. The camera and the hud are no part of a world.
- **Decisions.** The cutoff is the match's start (state 3; the countdown is 20 s in every mode, after the wait for four fifths of the roster), the same for every place. Not after a shot, a hit, a kill or any event, and not after damage taken from a player, so a switch never heals or refills a player who fought; several switches are possible while nothing has happened, each by a pick in the selector, which stays open. Damage from the world (a fall, an anomaly) is not in the record [accepted: before the start only]. The look up or down is level after a switch.
- **The server** (`match-server`): `TimelimitRule::before_play` (a tick before the start's) and `Game::note_kit_choice` count each kit choice relayed for a tick before play (a player's 0xDE, a bot's) into `PlayerResult::kit_changes`; the rewards take each as a life more for what a match is taken to have used of a player's stacks (`autobuy::used`, `respawns`). The server's bots pick a kit only once play has begun.
- **Replays** recorded before this patch play differently in a game with it where a live player chose a kit before the start: the change is the `next` row of `session/src/v026g/simulation_changes.tsv`, so a game of the release that ships it is not given them (`session::v026g::replays`).
- **Checked:** `selftest_026g.py` check 32 (the four sites, the tick, the spawn, the view, the order of a tick and the camera's state byte for byte, the code's calls and exits; the mouse move's, the mouse key's and the warmup mode's sites, the two handlers' vtables and priorities, the input world's order and its mouse, the mouse's kinds and codes and the player's kept states, the lobby camera's buttons, step and limits, the warmup mode's stores and the hud's flags); `check_kit_change_026g.py` (Unicorn): the rules' cases, the ticks around the start with the places' own tick in the build's order, the view before play, in play and after a rollback over the start, the hud, the pick, a death screen's respawn (a pick, a re-pick, a pick for the respawn's tick), a late joiner, a match of six places with an earlier match's entries past them, a new kit whose damage model an earlier life left protected and fading, mouse moves through the input world's loop and the game world's handler (moves, a click with a little movement, a left drag, a right drag, the wheel, the wheel in a drag, the death screen, a replay's cursor, no local player, no cursor), the mouse's buttons through the input world's loop and the game world's handler (a left or right drag held into the start, a pick held through a respawn, a click let go before the start, a press in play: the original tells the player's handler of a held button at the frame after the start, the build only of its release) and the warmup mode's step with its limits; the original and nine broken builds fail it. **Run in a game** (2026-10-18, the owner): the first warmup look (every move turned the camera): "not very good, it should rotate when the left button is pressed, just like in the lobby". **Not run in a game: the drag, the wheel and the limits.** **Run in a game** (2026-10-17, the owner, two games): 3417c05, the build before the last two checks: a switch before the start in place with the warmup's camera and the cursor kept, re-picks, re-picks on the death screen, the start's release. **Not run in a game: this build**, which adds the end of the places and the protection when none is left: a switch of a place of the match plays as in 3417c05 (with no protection left the new kit is not invulnerable in either; in the tick its protection ends it now is not). The first build in a game (packets of match 0x8d9935): the player sent 0xDE for kits 1 and 0 at 2.95 s and 4.5 s of a countdown that began at 0.4 s; its world at 4.55 s has kit 0 current and next, the last of its two choices.

### 3.30 A weapon's upgrade window shows the weapon (written 2026-10-17, README patch 32, the next release's revision) — PROVEN in the code, the handlers, `setup_profile`'s entry, the camera's clamps and the decal pose run with Unicorn; the first build run in a game

The owner's decision (2026-10-17): the upgrade window of a weapon (the scope slot, "Оптика") shows the weapon in the lobby's 3D view instead of the character's chest.

**What the stock lobby does** (read in the exe; the class names from the 0.21d matches in `tools/re-kit/v026g/inferred.tsv`):

- **One 3D subject.** The lobby menu has three `survarium::lobby_character` objects (ctor 0x284730, 0xD558 bytes): its own at +694h and two squad panels at +698h/+69Ch (`social.md`, the squad window). A character keeps three copies of a profile (0x4634 bytes each at +18h; the current one's index at +D2B4h), the kit it shows at +D2B5h, its player at +D2B8h, the lobby menu at +D2BCh. `setup_profile` 0x284B10 (eax = a profile, then the character and the kit on the stack, `ret 8`) writes the kit to +D2B5h, returns at once when that kit's id and revision are those shown and nothing is pending, and otherwise copies the profile into the next copy and queries the player's resources; `on_player_ready` 0x284F20 makes the new player and, when another call came meanwhile, calls `setup_profile` again (0x2850C5). Its callers are the lobby's refresh (0x222A42: the account's profile, lobby menu+6A0h = lobby client+1E6344h, and its chosen kit, profile+4632h), the squad panels (0x223029) and that re-call: nothing in the stock game shows an item on its own. Of the 112 movie callbacks (names at 0x9C56C8) none does.
- **What the player holds.** A kit is 23 slots `{u16 item index, u16 amount}` at kit+40h (`lobby.md` §2.5); slot 7 is weapon 1, slot 10 weapon 2 (the server's `WEAPON_SLOTS`), slot 4 the legs armour. The lobby reads the same "slot 7, or slot 10 when 7 is empty" for the squad window's player type (0x22248A, of the first kit). That the lobby's player holds that weapon is LIKELY (the player is the match's own class, spawned with the kit; not traced to the weapon's attach).
- **The window.** `start_item_upgrade` is the delegate 0x29A870 (callback 5, registered at 0x281843 in the order of the names, as `drop_upgrade_item`'s at 0x2818FA): esi = the lobby ui's character (+694h), edi = the item, then 0x265DE0, which sets the upgrade mode (+D515h = 1; set nowhere else; the ctor's 0x265B40 clears it) and calls the camera's setter 0x2845C0 on the camera (lobby menu+10Ch; ctor 0x283BC0, tick 0x283EF0) with the look-at height in xmm0 (1.3, or 0.8 when the item is the shown kit's slot 4), the side angle 0.37 on the stack and the distance 1.5 in xmm1; the setter keeps the distance it replaces at 0x1F1D9E4 and sets the speeds that move the camera there. Then the input focus, the scene's decal texture and the decal markers (0x265F80, slot 3 skipped). `exit_item_upgrade` (0x29A890 -> 0x265F10) clears the mode and calls the setter with 1.2, 0 and the kept distance. The camera's tick clamps its distance to 1.5..4.6 at three loads of the float at 0xA7AFA4 (1.5, shared with other code): the wheel (0x284081, before a `ja` on the flags of the comparison before it), the step towards the target (0x28428C) and the last clamp (0x284316); the camera's other functions do not read it.
- **The decal pose** (found after the first build's game run, 2026-10-17: camera in, the weapon's kit shown, but a T-pose and no weapon). The character's update (0x2849F0, every frame) reads its upgrade mode (+D515h, read nowhere else, 0x2849F8) and gives it to its player at +F49Ch (0x284A33; the player's ctor clears it at 0x1F1BFB; nothing else writes it). `player::mt_draw` (0x2474A0) then puts the skeleton's bone matrices in their bind pose (0x2476F8: `[[player+F290h]+108h]` vtable+38h with the matrices and their count: the T-pose) and draws the held item (+128h) with a transform 10 m down, (0, −10, 0) (0x24778F); `player::render_model` (0x1F3070; its test of +F49Ch at 0x1F30E2) takes the transform at +F4A0h instead of +40Ch. That is the decal editor's presentation: the decal markers are placed on the base character's collision model (+D504h, `base_character.model/collision`, made at 0x265741 and put into the collision scene +D2C0h by the start), in its bind pose.

**The patch** (`WEAPON_PREVIEW_HOOKS`, `weapon_preview_026g.asm` at `.srp`+2E50h = 0xA427E50, 431 bytes, after the late join's code (it ends at +2E4Eh) and before `.srpd` (+3000h), which stays where the late join was built for; its state at `.srpd`+E00h = 0xA428E00, after the patches' mount's (+800h..+D07h): the mode, the window's item, the least's choice):

| site | original | patched | code |
|---|---|---|---|
| 0x265E73 | `call 2845C0h` | `call 0xA427E50` | `start_cam`: the first kit (below the profile's count) whose slot 7, or slot 10 with an empty 7, indexes an item of the table (below its count) with the window's id: the mode 1, `setup_profile(profile, character, chosen kit)` (the hook gives it that kit), the camera's height 1.05 and distance 0.85, the least 0.6. None: the mode 0; if a weapon was shown before (a window opened over another), `setup_profile` with the chosen kit; the original's values. xmm0, xmm1, xmm3 (read after the call) and every register kept |
| 0x265F44 | `call 2845C0h` | `call 0xA427EBD` | `exit_cam`: after a weapon, the mode 0 and `setup_profile` with the chosen kit; the original's values, the kept distance at least 1.5 while the least is 0.6 |
| 0x284B10 | `push ebp / mov ebp,esp / and esp,-8` | `jmp 0xA427EFD` + nop | `setup_hook`: in the mode 1 and for a character whose +D515h is set, the kit argument becomes the weapon's kit; then the three instructions and a jump to 0x284B16. Every register kept |
| 0x284081, 0x28428C | `movss xmm1,[0A7AFA4h]` | `call 0xA427F36` + 3 nops | `min_step`: xmm1 = 1.5, or 0.6; no flag changed |
| 0x284316 | `movss xmm0,[0A7AFA4h]` | `call 0xA427F4C` + 3 nops | `min_final`: as `min_step` into xmm0, and once the mode is 0 and the clamped distance (xmm1) is 1.49 or more, the least is 1.5 again |
| 0x284A33 | `mov [ecx+0F49Ch],al` | `call 0xA425D20` + nop | `player_mode` (`weapon_draw_026g.asm` at `.srp`+D20h, 32 bytes, after the forward effect's scrolling and before the shell_32.dll check): the decal pose 0 while the mode is 1, the window's mode otherwise; every register kept, and what follows reads no flag before setting it |

- **Relocations:** the three loads held the address 0xA7AFA4; their base relocations (0x284085, 0x284290, 0x28431A) are disabled. No other site holds an address, nothing aims inside one. The code holds no absolute address: it finds its state with `call`/`pop` and `lea`, so a rebased image works (run so).
- **What it leaves alone:** the kit the lobby plays with (profile+4632h) and everything sent to the server; the decal markers (0x265F80 runs as before; a weapon's scope is slot 3, which it skips); the squad panels (their +D515h is never set); armour windows and weapons no kit holds (byte for byte the original's calls and values, PROVEN by the run below). A match is not touched: the lobby character and camera are not in the world.
- **A weapon no kit holds** (written 2026-10-21, the owner: "the weapon should move to character hands", "it shouldn't replace what the character has", weapons only, not armour; PROVEN with Unicorn, `check_weapon_stash_026g.py`; not yet run in a game): a weapon only in the stash, or a weapon 2 behind a weapon 1, is shown in the hands of the kit chosen in the lobby, from a scratch copy of the account's profile; the account's profile is never written. The two `call find_kit` (start_cam, setup_hook) call `find_kit_or_show` (`weapon_stash_026g.asm` at `.srpw`+360h = 0xA42A360, after the camouflage's code, 408 bytes; `-DFIND` of `weapon_preview_026g.asm`): find_kit's answer when a kit holds the item; otherwise, for the account's profile only (its inventory vector follows it: profile+4634h {begin, end, allocator = [0x1F1D9C4], storage end}; a character's own copy and a squad mate's temporary one have none), the item is found in the inventory (`find_item_by_id` 0x277AA0), must be a weapon (`item_by_id` 0x1F0090 on `[[profile−C84h]+53A4h]`, the dictionary, and its `item_category`, u8 +228h, 8 or 13..17, the movie's `isWeaponCategory`), and then: a scratch profile (allocated once from the game's allocator, 4634h bytes, built by `player_profile`'s ctor 0x2F73F0; its pointer at patch 32's state +0Ch) is made the account's by its copy-assign 0x284D10 (a deep copy: an item record's two buffer_vectors point into the record itself), the weapon's record is the table's own or the inventory's appended after the last (0x270390, the record copy-assign; the table holds 69: a full one shows nothing new), the chosen kit's weapon 1 is that record, and the chosen kit's revision is `0x80000000 | n` (state +10h), a new one per scratch: `setup_profile`'s early return compares the kit's id and revision with the character's copy (0x284B1D..0x284B83), so the character is rebuilt from the scratch, and from the account's profile again at the close. setup_hook then gives `setup_profile` the scratch and the chosen kit; start_cam the weapon's camera. `setup_profile` keeps no pointer to the profile it is given (it deep-copies it into the character's own copies; on_player_ready's re-call passes the character's copy). A refresh while the window is open (the weapon's camouflage or scope attached) makes a new scratch with the weapon's new record. What the player holds depends on the slot's item index alone (inventory_cook::translate_query 0x2C7250, inventory::setup_from_profile 0x2FCB70: neither reads the amount, the count or the revision). The lobby movie now asks `start_item_upgrade` for every item again.
- **Armour the chosen kit does not wear** (written 2026-10-21, the owner: the appearance window of body armour "is still tposing, if it is not equipped"; chosen: "wear it, display only"; PROVEN with Unicorn, not yet run in a game): shown worn, in the decal pose the window gives the character, from the same scratch: its first armour slot (0..6) that `items_dictionary::can_move_item_to_slot` 0x2CA910 (stdcall dictionary, item_category, slot; al; `ret 0Ch`) allows for its category (1..7), in the chosen kit. Patch 32's start (0x265E73), exit (0x265F44) and `setup_profile` (0x284B10) sites now go to `weapon_stash_026g.asm`'s entries (+0, +5, +0Ah: `armour_start`, `armour_exit`, `armour_setup`), which go on to patch 32's start_cam, exit_cam and setup_hook (`-DPREVIEW`): armour_start, for armour the account's chosen kit does not wear (any slot), sets the state's ARMOUR (+14h) and calls `setup_profile` with the chosen kit, which armour_setup, for the character with its window open, gives the scratch; armour_exit clears it and calls `setup_profile` again (the account's profile, rebuilt: the scratch's revision differs). The camera and the decal pose are the original's. Patch 32's find_kit_or_show moved to +0Fh (`-DFIND=0xA42A36F`).
- **Limits:** the two camera values are first guesses; no game has been run with them.
- **Since patch 45** (section 3.42, 2026-10-21): start_cam's and exit_cam's jumps to the setter go to `weapon_table_026g.asm`'s camera (`-DCAMERA`), which in the mode 1 flies the camera to the workbench and has mt_draw draw the held weapon there; the two values above then give way to the bench's. Without `-DCAMERA` the code assembles to this section's bytes.
- **Since patch 48** (section 3.45, 2026-10-21): the two `call FIND` go to `upgrade_preview_026g.asm`'s find (`-DFIND=0xA42C00F`), which calls the stash's find_kit_or_show and, for a weapon an upgrade was dropped on in this window, gives the scratch with the change applied.
- **Builds:** without a server sha256 `74c0f7f4cc761c8895b3e2ad9752c65bdaa2e2bf78921ec46396fb18fac8dbc9`, with `--server=skhid.link:1234` `a5af932beb634b60b585e22a5a8e765d2bf194d9795af293cfc172ecc630c379` (12 907 128 bytes each, the revision byte REVISION's). Against the builds of `main` 5fba57f (`fdc03b41…f35f`, `786f42aa…7e68`) they differ in the PE checksum (file 0x170, 2 bytes), `.srp`'s virtual size (file 0x330, 2 bytes: 0x2E4E -> 0x2FFF), the seven sites (files 0x255273, 0x255344, 0x273481, 0x27368C, 0x273716, 0x273F10, 0x273E33: 4, 4, 8, 8, 8, 6 and 6 bytes), three relocation entries (3 bytes), the draw at file 0xC4B720 (32 bytes) and the code at file 0xC4D850 (431 bytes), and in nothing else (514 bytes; compared byte by byte). The first build, without the draw, was `c4d557f9…0fd3` / `3217cb81…d8ef`.
- **Checked:** `selftest_026g.py` check 33 and the late join's layout and relocation checks. `check_weapon_preview_026g.py` (Unicorn 2.1.4) runs the original's and the build's handlers 0x29A870 and 0x29A890 with the camera's own setter (the decals, the scene's two calls, the input focus and `setup_profile`'s body stubbed), `setup_profile`'s entry, and the camera tick's blocks 0x284020..0x2840C5, 0x284222..0x2842C6 and 0x28430E..0x28433B, as is and rebased: armour, legs armour (0.8), a stash weapon, a weapon 2 behind a weapon 1, an index past the table, a kit past the count and item 0 leave the camera, the character, the globals and the stubs' calls the original's; the AK (chosen kit), the SVD (kit 2) and a lone pistol (kit 1) are shown with their kit and the build's camera, and the close shows the chosen kit; a vest's window over the SVD's brings the chosen kit back and keeps no distance under 1.5; the hook changes the kit only in the mode 1 for a character with its window open and keeps every register and the frame; the three blocks give the original's distances, registers and flags in 500 cases each with no weapon's window, and the least is 0.6 from one until the camera reaches 1.49; the decal pose's write gives the window's mode as the original with no weapon shown and 0 with one, keeping every register. **Run in a game:** the first build (2026-10-17, round 4c data): the camera moved in and the weapon's kit was shown, but in the decal pose (a T-pose, no weapon), which this build's draw takes away. **Not run:** this build.

### 3.31 The order of the archive reads is a strict weak ordering (written 2026-10-17, README patch 33, the next release's revision) — PROVEN in the code, the predicate and the game's sort run with Unicorn; not run in a game

**What crashed.** A lobby with the scope round 4d data (2026-10-17 14:10, dump `SRP-crash-20261017-141046-017-p44536-t46012-0.dmp`; the scope UI session's analysis): an access violation at 0x10BCCE reading `[0+0xA4]` in the predicate, called with the 0 that lies just before a 58-slot array on the stack. The data are valid; the batch read the kit weapons' new sounds from `resources.db.patch_14` beside stock ones from `resources.db`.

**The stock code** (names from 0.21d, which has the same predicate, `hdd_manager_sorting_predicate::operator()` 0xCD023, and sort; PROVEN by the listings):

- `hdd_manager::grab_sorted_queries` (0x10BE80, slot 2 of the hdd_manager vtable): the pending `query_result`s (linked by +270h, taken from +21A8h) go into an array of `alloca` (0x424CA0) and are sorted by std::sort: the introsort loop 0x10BF70 (called there, 0x10BF13, and by itself, 0x10C025), then the final insertion sort 0x10C060 (called there alone, 0x10BF1E): a guarded insertion of the first 16 (0x10C120) and an unguarded one of the rest (0x10C280: back while the predicate says the value is before the previous one, with no check of the start). The partition (0x10C0B0) has two unguarded loops too. The fifteen calls of the predicate are all in these helpers (0x10BF70..0x10C3ED).
- The predicate (0x10BCC0; eax = A, [esp+4] = B, `ret 4`, al = A before B):
  1. a query whose iterator node (+A4h) is 0 before one whose node is set; two such by address;
  2. if +158h (the parent: `query_result_for_cook`'s argument, 0x104527) is the same: +2B8h (`query_result`'s argument, 0x10460C; LIKELY the priority) descending, when they differ;
  3. if both file nodes (+A8h, else +A4h) have bit 4 of +30h (in an archive, `vfs_iterator::is_archive` in 0.21d) and both iterators' physical paths (0x4BC10, `get_physical_path`) are equal by `strcmp_s` (0x3B5A0): the file offsets (0x47160, `get_file_offs`), A's below B's;
  4. else the parent, or the query itself when it has none: A's below B's.
- Not a strict weak ordering: two reads of one archive are ordered by offset, a read of another archive by step 4, so A < C by offset with C < B < A by address is a cycle; the priority of step 2 between queries of one parent can also cross the offsets of others. With a cycle the unguarded loops step past the array. With `resources.db` alone there was one archive; patch 27 mounts every `resources.db.patch_<n>` over it.

**The patch** (`READ_ORDER_*`, `read_order_026g.asm`, assembled at 0x10BCC0, 0x1A0 bytes = the body to the next function 0x10BE60, int3 after the code; in the builds with the late join only): the body is replaced in place, with the same entry and convention, by a lexicographic order:

| key | as |
|---|---|
| the iterator node set | the original's 1 (nulls first, by address) |
| +2B8h descending | the original's 2 |
| the file node in an archive | archive reads first |
| archive reads: the physical path (`strcmp_s`), then the file offset | the original's 3 |
| others: +158h, or the query | the original's 4 |

It uses the same three helpers as the original (`get_physical_path` into two buffers of its 0x250-byte frame, `strcmp_s`, `get_file_offs`), keeps ebx, esi, edi and ebp, returns al. The body held no address (no base relocation), nothing outside it aims inside it, so the in-place replacement touches nothing else. A batch of one archive (or of files in none) in which queries of different priorities share their parent is answered exactly as before; reads of one archive stay in file order within a priority.

- **Nothing a match computes:** the order in which files are read. A game with it and one without play together.
- **Builds:** without a server sha256 `88899b9143e07f6f1478ad41aeac3d48d188ec4f9a00524946224ca434e55a8c`, with `--server=skhid.link:1234` `274a912a8cb3d93cf5bf5d27f1f114163ca97b74a31c654b191882ba4d534bd2`. Against the builds of `main` 8511083 (`1d7be23b…1227`, `69866b5a…e9f4`) they differ in the PE checksum (file 0x170, 2 bytes) and the predicate (file 0xFB0C0, 395 bytes), and in nothing else (397 bytes; compared byte by byte).
- **Checked:** `selftest_026g.py` check 34. `check_read_order_026g.py` (Unicorn 2.1.4) on made-up queries (archive nodes with the flags 4 | 2000h, their offset beside them, their mount's path at +28h), as is and rebased: on 120 random sets of 3 to 12 queries over two and three archives, loose files and null iterators the build's predicate is irreflexive, asymmetric, transitive and its incomparability transitive, the original's not on most; the game's sort (0x10BF70 and 0x10C060 as grab_sorted_queries calls them, a 0 before the array) with the build's predicate compares only the array's queries and leaves 400 random batches of 17 to 58 sorted, while the original's leaves the array on some, and on a fixed batch of 26 reads of two archives (no parents, one priority) it calls the predicate with the 0 before the array, as in the dump; on 160 sets of one archive, or of loose files, whose queries of different priorities share their parent, the two predicates answer alike for every pair. **Not run:** a game.

### 3.32 The commit_suicide key kills one's own player (written 2026-10-17, README patch 34, the next release's revision) — PROVEN in the code, the builder's last call run with Unicorn; not run in a game

The owner's wish: a player can kill their own character in a match, to respawn and pick another kit quickly (the local weapon and scope tests too).

- **What `commit_suicide` is** (PROVEN). A game action, not a console command or a message: the action table 0xA74AF0..0xA74FB4 (20-byte entries `{name, action, kind, toggle, default key}`) has `commit_suicide` at 0xA74D20, action 1Fh, kind 5, default key `kK`; no other action has K by default. A key bound to an action reaches `player_input_handler::on_keyboard_action` (0x23FE00), which asks `key_binder::get_binded_action` (0x207D50) and pushes `{action, state}` into the handler's event buffer (+98h: the write and read indexes, then 65 pairs; push_back 0x242580); key down is state 0 (0x23FEA4), a repeat 1, up 2. So K puts action 1Fh in the buffer in the original.
- **Why nothing happened** (PROVEN). `player_input_handler::process_first_person_mode` (0x241250) builds the input's action mask (handler+33Ch, the `actions_mask` the relay carries) by asking `action_present` (0x242460: `(handler, action, &state)`, `ret 0Ch`; true for an action in the buffer, with its state, or held, state 2) for 35 actions, one bit each (the table in `drive.rs::key`). Action 1Fh is not asked, and bit 24 (1000000h) is the one bit of 0..28 it never sets.
- **What bit 24 does** (PROVEN). `base_player::process_quick_slots` (0x2D8BB0, called only from the input apply 0x2D86E0 at 0x2D8777, which every game runs for every player's input) begins with `test dword [edi+4],1000000h` (0x2D8BC1): with the bit it builds the bone name "brain" (0xA1067C), pushes two floats 1.0 and calls the player's hit receiver (+118h, vtable+20h = `base_player::hit` 0x2D9AE0, which calls `hit_impl` 0x2D9B90), the attacker the player itself (+110h); then it stops if the player is dead (+33Dh). `hit_impl` returns at once for a dead player. `on_player_killed` (0x2F4EB0) counts a kill whose killer is the victim (0x2F4F38) as a death (event 2) and a suicide (event 3), no kill; Team Deathmatch charges it one ticket (0x31614E, `rules.rs::tdm_death_costs_ticket`); the score weighs a suicide 0.
- **The patch** (the Rust patch `suicide_key`, `rust/patches/src/suicide_key.rs` and its `suicide_key.toml`, in the arena's block `patches.code`, the Rust framework's example, `rust_patches.md`; its hook at the site `input_builder.spot_query`, `sites_026g.tsv`. It was 40 bytes of NASM at `.srp`+980h, then the crate `rust/suicide_key` behind `suicide_key_026g.asm`'s `RUST_HOOK` entry: both gone): the builder's last call, `call 0x242460` for spot (0x242196; ebx the handler, action 22h and &state, the builder's [esp+44h], pushed), becomes a call of its hook, `suicide_key::on_spot`. The code asks `action_present` for 1Fh with the same handler and state, sets bit 24 when it is there with state 0 (the key went down: one input, as spot), and then makes the spot query the site wanted and returns its answer. With spot in the buffer that call writes the state again; without it (al = 0) the builder reads no state (0x24219D `jz 0x2421B0`). `action_present` only looks (`find` in the buffer and the held vector), so asking twice changes nothing.
- **Why every game does the same.** The bit is an ordinary input bit: the owner's game applies the input at once and the server relays it unchecked (0xDC/0xDD → 0xEB), as the fire or grenade bit; every game, of any revision, applies it through 0x2D86E0 → 0x2D8BC1 at the input's tick, from what the world holds. A game without the patch cannot send the bit but plays it from the others, so no revision is needed for the match to agree. The server must not take the bit out of a relayed input: the owner has applied it already (as §20 of `match.md` says for any bit).
- **Replays and recordings.** What a match computes does not change (the simulation is the original's; only the input a key makes does): no row in `simulation_changes.tsv`. The server's bots never send bit 24 (`drive.rs::key::NEVER`).
- **Rules.** A suicide is a death in the statistics and in Team Deathmatch a ticket, and no one's kill, in the game's own counting; the respawn time is a death's. No server guard: the server cannot drop the bit without parting the worlds, and the game already charges it.
- **Checked:** `selftest_026g.py` check 35 (the action table's entry, the builder's 35 actions without 1Fh and without bit 24, the consumer at 0x2D8BC1 and its one caller, the site, the code's calls and exits, no relocation under the site and nothing aiming inside it); `check_suicide_key_026g.py` (Unicorn): the game's own push_back and `action_present` with made-up buffers: K down sets bit 24 alone of the mask, K repeated, released or held does not, spot's answer and state are the original's, the buffer is untouched, the registers and the stack are as the call leaves them; the original never sets the bit. **Not run in a game**: that the 1.0 hit on "brain" always kills (a helmet could take some of it), the respawn and the kit pick after it, the options screen's listing of the key.

### 3.33 A baked camouflage texture missing from the baker's list is baked again (written 2026-10-17, README patch 35, the next release's revision) — PROVEN in the code and in the dump, the list run with Unicorn; not run in a game

A player's game (revision 16: the dump's PE checksum 0x00C5BE7F is that of the revision 16 build with `--server=skhid.link:1234`, sha256 `b937e86f…3ad0`; the builds of 30/31 have others) stopped while it loaded Rudnya: `int3` at 0x131C72 after the fatal assertion "Saved baked texture user_data/streamed_textures/edge_researcher_03_legs_s3d.dds not found" (`camouflage_decal_texture_type_baker_cook.cpp`, line 1482), main thread, from `resources_manager::dispatch_callbacks` → `on_query_finished` → `on_baked_texture_loaded`. The baker is not in the 0.10b source; the names below are the target's own diagnostics (`target-diagnostic-inferred.json`), the rest read from the code.

- **The list** (PROVEN). The baker cook is a static at 0xA264E80 (the dump: `ebx`); `buffer_vector<baked_texture_data>` at +230h (begin, end, capacity end; 1024 records of 124h inline): the path as a `buffer_string` (+0 begin, +4 end, +8 capacity end, +0Ch the text, 104h), +114h the CRC of the file's bytes (0x3C0F70 over the loaded resource; process_compression's CRC of what it baked), +118h size, +11Ch age (the counter 0x2260920, ++ at each record and each good load), +120h "a load is under way". +4923Ch the bytes of all records.
- **Its uses** (PROVEN). translate_query (0x12D1D0) makes `user_data/streamed_textures/<name>.dds` and calls 0x131ED0 (the first record of that path: marks it loading, true); then it queries the file with on_baked_texture_loaded (0x12DB40) as the callback; else it bakes (0x12DEE0 → on_textures_loaded 0x12E510 → process_compression 0x12EC40). process_compression gives the query the bytes to save (`save_generated_resource`: the resources manager writes them later on its device thread and only then hot-mounts the file, 0.10b `resources_manager_helper.cpp` / `resources_device_manager.cpp`), **push_backs a record at once** (0x132640, +4923Ch += size) and calls remove_unwanted_files (0x131F90). on_baked_texture_loaded, for a query that read the file, calls check_loaded_baked_texture (0x131B40, `ret 0Ch`: the baker, the resource, the path): the first record of the path; its CRC equal: age renewed, the loading mark cleared, true (the texture is made of the file); another CRC: the record is erased (0x132E40, the size taken off, "erase %s, id = %u"), false; **no record: the fatal assertion** (`cmp byte [226091Dh],0` / `jnz 131C73h`, then 0x113450 and `int3`). On false on_baked_texture_loaded logs "Texture %s is corrupted!" and finishes with `result_requery` (4; 0.10b `cook_base::result_enum`): the query is made again, finds no record and bakes. A query whose load failed finishes with `result_error` and keeps its loading mark.
- **remove_unwanted_files** (PROVEN, not this crash). It removes the oldest records not loading, and their files, while the records' bytes are over 1 GiB, or over 350 MB / 50 MB when the disk has less than 50 MB free. The dump's records hold 504 MB (304 records), so it removed none at its last bake (with less than 50 MB free it would have gone down to 50 MB). Its loop keeps the vector's end of before the first erase and steps over the record after each erased one: a latent fault when it removes many. Patch 70 replaces the function whole since 2026-11-12 (`bake.trim`, README "The folder holds 3 GiB"): the oldest first, the list's bytes over 3 GiB or the list full when no pages could be had for it (a full list moves into pages of the patch's own twice its room: the baker's 1024 records, then 2048, ...).
- **The dump** (PROVEN). No record of `edge_researcher_03_legs_s3` (d, n or s); 163 paths in 304 records, 141 of them a second to fifth record of a path (identical CRC and size: the bakes are the same bytes; two characters wearing one item, both looked up before either was baked). Behind the end, six stale copies of the last record: the list was six records longer once, as six erases leave it (check_loaded's, most likely: the 1 GiB limit was not reached). The game's last log line, at the same millisecond (13:52:02.023): "Texture user_data/streamed_textures/edge_researcher_03_legs_s3s.dds is corrupted!". So the s3 textures were each recorded twice and all loads of them read bytes of another CRC: two erases each, and the third load of s3d found none. 18 records are marked loading (the match's other kits).
- **Why the bytes differed** (NOT PROVEN: the dump holds neither the heap with the log nor the files). The read is of `user_data/streamed_textures/<name>.dds` as the resources manager has it: before this game's own save has been written and mounted, the file of an earlier game. Such a file can be other bytes when another game wrote it: Skhid's "Watch replay" starts a second `survarium_skhid.exe` (`-match_replay`, the single-instance check is patch 2) with the same Documents folder, which bakes and writes the same names. The player had watched two replays before.

**The patch** (`BAKED_TEXTURE_MISSING`, the builds with the late join): 0x131C1E `75 53` (jnz) → `EB 53` (jmp): with no record the function takes its own path for the assertion's "ignore" flag (0x131C73: the resource let go, `xor al,al`, `ret 0Ch`), the path every "ignore" of that assertion took. on_baked_texture_loaded then answers as for another CRC: "Texture %s is corrupted!", `result_requery`, a new bake. Nothing is erased (there is no record); the cmp before it stays and is unused; no relocation under the byte, no branch into it.

- **Nothing a match computes:** textures only.
- **Builds:** without a server sha256 `fb90f2b837dcd9998be940f353b478f45a69b112c8bae05dfc41a6c0d5cd3f63`, with `--server=skhid.link:1234` `0910f74aa46d888b1a3876a385948321b876c4dfe8f191abe4aaeb526a4f0652` (the revision byte REVISION's, 17; with patch 33). Against the builds of `main` d51efa1 without it, the default build differs in file 0x12101E (75h → EBh) and the PE checksum, and in nothing else; `--no-late-join` gives the revision 4 exe as before.
- **Checked:** `selftest_026g.py` check 36. `check_baked_texture_026g.py` (Unicorn 2.1.4) runs 0x131ED0, 0x132640 and 0x131B40 (with the game's erase and record copy; the CRC, the log filter, the assertion and IsDebuggerPresent stubs): two bakes of one path and three loads of other bytes stop the original at the assertion on the third load with the list as in the dump; the build makes all three again and bakes the path; a good load and one load of other bytes are the original's in both. **Not run:** a game.

### 3.34 The memory arena "ai" is 4 MiB (written 2026-10-17, README patch 36, the next release's revision) — PROVEN in the code and in three live dumps; not run in a game

A player's game stopped on 2026-10-17 at 14:24 UTC in a 20-player match: the fatal "not enough memory for arena [ai]" (`memory_doug_lea_allocator.cpp`, line 53; out_of_memory_with_crash 0xE4D70, `int3` at 0xE4EA5) on the cooker thread, from `weapon_core_cook::query_weapon_states` → the weapon's state machine setup (0x2DF780) → `ai::fsm::append_transition` (0x38C970). Two analyses of the original exe (sha256 `ac33d993…f153`) and three live crash dumps were read.

- **The arena's size** (PROVEN). A static initializer (0x1E8B50 .. `ret` at 0x1E8D9B) makes the doug_lea arena 0xA967D8 (vtable 0x9E68DC stored at 0x1E8C60; the global pointer to it is 0x1F1DA44) and registers it with 0xE21C0 (`vostok::memory::register_allocator`, an inferred name) in the arenas' list at [0xA808FC]: on its stack {allocator, ?, size as a u64, base, name}, the size `mov dword [esp+18h],40000h` at 0x1E8CCB (bytes C7 44 24 18 00 00 04 00; the imm32 at 0x1E8CCF, RVA 0x1D8CCF, file 0x1D80CF): **256 KiB**, the name `mov dword [esp+24h],9FA4E0h` ("ai", named in the code there alone). No option or setting is read in the initializer, so no command line or config can change it; no base relocation is under the immediate.
- **Its user** (PROVEN). Only `ai::fsm` allocates from the arena: `append_transition` (0x38C970, 0x28 bytes a transition), `pop_state`, `generalized_action`. Every weapon of every player object sets up its state machine there (0x2DF780).
- **Why Skhid fills it** (INFERRED from the dumps and the kit change): a match has one player object for each usable kit, three a player since #148, so a 20-player match has some 60 player objects' weapon state machines in the arena; the crash came when one more was set up. How much one machine takes was not measured; 256 KiB was enough for the matches before #148.
- **The room for it** (PROVEN): the other arenas reserve about 1835 MiB together and the exe is large-address-aware; 3.75 MiB more is negligible to the address space.

**The patch** (`AI_ARENA`, the builds with the late join): 0x1E8CCB `C7 44 24 18 00 00 04 00` → `C7 44 24 18 00 00 40 00`, the size 400000h (4 MiB, sixteen times the original): one byte, file 0x1D80D1, 04h → 40h. The rest of the initializer is the original's.

- **Nothing a match computes:** the arena's size only; a game with it and one without play together.
- **Builds:** without a server sha256 `bbcf9a8506336d4d436cb0f7f6b5bfa8bbeee2f58ca00bece022746b7748f6de`, with `--server=skhid.link:1234` `eb6e25277348bb3fc0fd9fdc338126e04f386692ae154dfe1b02763a16420363` (the revision byte REVISION's, 17). Against the builds of `main` 838cce1 without it (`fb90f2b8…3f63`, `0910f74a…0652`), they differ in file 0x1D80D1 (04h → 40h) and the PE checksum, and in nothing else (compared byte by byte; also with `--revision=18`); `--no-late-join`, `--cave=hash-mismatch` and `--cert-only` give the exes of before.
- **Checked:** `selftest_026g.py` check 37. **Not run:** a game.

### 3.35 Spotting: no cooldown, a battery's body spots it (written 2026-10-19, README patch 38, the next release's revision; the rules: `spotting.md`) — PROVEN in the code, the input apply run with Unicorn; not run in a game

The owner's report: "battery marking sometimes works, sometimes doesn't"; the decision: no spot cooldown at all, and a hit on a battery's body counts.

- **The spot input** (PROVEN). The input builder sets bit 28 of the action mask when action 22h (spot) is in the event buffer with state 0, the key going down (0x24219F `cmp dword [esp+44h],0`, 0x2421A6 `or dword [ebx+33Ch],10000000h`); a repeat (1) or a held key (2) sets nothing. One press is one input with the bit. `base_player::apply_new_input` (0x2D86E0, thiscall `(tick, &input)`, `ret 8`) returns at once for an input whose actions and mouse moves are those it applied last (0x2D86FB..0x2D8741).
- **The spot** (PROVEN). With bit 28 and the spotter's `m_time_left_to_try_spot_in_ms` (+34Ch, the name of base_player::serialize's field at 0x2DB34D) at 0: the wait is set to 3000 (0x2D87C1 `mov dword [edi+34Ch],0BB8h`) before the ray is cast, so a miss waits too; the ray: the collision world (+350h) slot 13h (`(eye +47Ch, direction +46Ch, 100.0 [0xA710D0], &hits, 0FFFFh, 80Ah)`, `ret 18h`). The hits (28h bytes each, +1Ch the hit object) are walked in order with their groups or-ed into [esp+10h]: a group with 800h (spottable) asks the object's owner (+0Ch) for a player (slot 2): its spottable interface (+11Ch, vtable 0xA10B64: `set_spotted` 0x2DC0B0 puts 10000 into +348h, `can_be_spotted_by` 0x2DC0C0 says yes for another team) is asked and spotted (0x2D8862..0x2D888D); no player: at 0x2D8A0F the owner's slot 1, a geometry whose first spottable (0x2DC390 with 0x2DD760) is asked and spotted the same way (0x2D8A50..0x2D8A65). Not spotted: 800h out of the mask (0x2D8A8F), the next hit. A hit without 800h ends the walk when the mask has both 2h (walkable) and 8h (hittable) (0x2D8A9D). The end 0x2D888F frees the hits.
- **The wait** (PROVEN). The player's tick counts it down by the tick's time, to 0 at the least (0x2DAB44..0x2DAB69); a spawn sets it to 0 (0x2DAE6B); base_player::serialize saves it (0x2DB34D → 0x1F48A0) and the read puts it back (0x2DB95C). It is part of every game's world.
- **The battery** (PROVEN). `victory_item_core` (RTTI) has the spottable interface at +54h (vtable 0xA13EE0: `set_spotted` 0x301C40 ors the spotter's team bit, 1 or 2 by [spotter+6B8h]+45ECh, into +1A4h and calls the match's listener ([world+18FA8h], slot 3, `(place, kit, 4, item)`); `can_be_spotted_by` 0x301CA0 is `mov al,1`) and at +58h the owner of its rigid body (0x301CC0 puts item+58h at body+0Ch; vtable 0xA13EEC, stored by the two constructors alone, 0x30011D and 0x3004EA; slots 1 and 2 are both 0x300040 `xor eax,eax; ret`). The body's group is 0A18h with filter 418h (0x301CF5): 800h | 200h | 10h | 8h, spottable and hittable. Its use box `!victory_item_collision!` (group 880h) has an owner whose slot 1 is a geometry with the battery's +54h. So a ray that meets the body first finds no player and no geometry, spots nothing, leaves 8h in the mask, and a floor (2h) behind it ends the walk before the use box.
- **What listens to a spot of a battery** (PROVEN). [world+18FA8h] is set only by the statistics handler's start_match (0x26D8E7; base_game_statistics_handler and the class after it, slot 3 0x26DAA0 → 0x2F5570 → 0x334AC0). For event 4: when the battery's record has no spotter (+FCh = FFh) it awards the spotter (0x2E55B0, type 13h, at 0x334B32) and records them; then the battery's progress marks (0x334810: each team's farthest point along the line between the bases, the gain added to the (place, kit) of the event). A battery lying still gains nothing; nothing else is done with the event.
- **The patch** (`SPOT_COOLDOWN`, `SPOT_HOOK`, `spot_026g.asm` at `.srp`+7C0h, 50 bytes, after the shared upgrades' code, before the pickup code; the builds with the late join): 0x2D87C1 `mov dword [edi+34Ch],0BB8h` → `...,0` (two bytes, file 0x2C7BC7): the wait is 0 at every tick, in every game and snapshot, and every press casts the ray. 0x2D8A0F `mov ecx,[esi]; mov ecx,[ecx+0Ch]` → `jmp body`: the code does those two, and for an owner with the vtable 0xA13EEC takes the interface at owner−4 (item+54h), asks `can_be_spotted_by` and calls `set_spotted` through its vtable with the spotter, as 0x2D8A50..0x2D8A65 do for the use box, and ends the walk at 0x2D888F (not spotted: 0x2D8A8F); any other owner goes on at 0x2D8A14 with ecx the owner. esi is free on both ways out and kept by the calls. One absolute value (the vtable's): a rebased image would not match it and plays the original there. No relocation under either site, nothing aims inside them.
- **Pressing again.** A battery one's team already sees: its bit stays, the event is raised again (as the stock game after its 3 s; the award only for the first spotter). An enemy: 10 s again. No guard against a spot again was added: it awards nothing and marks nothing new.
- **Revisions.** Every game runs every player's spot, and the wait is in the world: a game with the patch and one without part at the first spot. `simulation_changes.tsv` has its `next` row; a server asks for the release's revision.
- **Builds:** without a server sha256 `af70c0edde39a2e63ddc1da0ff9ebdd74741ef2bafc163ba88add1b901b06242`, with `--server=skhid.link:1234` `7d887d1a3ee794550a1263f4308cb0dbf5f6f9bd8a0c4ff630485d98b0de2b36` (the revision byte REVISION's, 23). Against the builds of `main` 7cb1e45 (revision 23's `bccb7d7b…a9b2`, `d4154dbe…186e`) they differ in file 0x2C7BC7..0x2C7BC8, 0x2C7E0F..0x2C7E13, 0xC4B1C0..0xC4B1F1 and the PE checksum, and in nothing else (59 bytes; compared byte by byte).
- **Checked:** `selftest_026g.py` check 38; `check_spot_026g.py` (Unicorn 2.1.4) runs 0x2D86E0 to 0x2D8991 and the countdown with the game's own 0x2DC0B0, 0x2DC0C0, 0x301C40, 0x301CA0 and 0x300040 on made-up hits, the original and the build. **Not run:** a game; which hits the real collision world returns for a battery, and in what order.

### 3.36 The Tab list shows the places in the match, none whose player left (written 2026-10-19, README patch 39, the next release's revision; the rules: `tab-list-left-places.md`) — PROVEN in the code, the rows and the lists made again run with Unicorn; not run in a game

Seen live since the rooms (#203): a player who left a running match (Leave match, 0xE0) and came back into it as a new place had two rows in the others' scoreboard, the left one greyed. The owner: "once they leave their previous entry should be removed".

- **How a leave reaches the other games** (PROVEN, the server's code and the exe): `Game::leave` (match-server `game.rs`; for the leaver's 0xE0, a closed link, `SRP_MATCH_CLIENT_TIMEOUT_SECONDS` of silence, 10 s by default, or a new connection for the place) sends every other live game 0xEA `{tick, place}` for a tick 300 ms ahead (`roster_change`, `ROSTER_LEAD_MS`; a game in a resync gets it with its replay). The client's 0xEA handler (`network_client::process_player_left_match` 0x27C690) gives it to `game_world_core::leave_match` 0x2D18A0, and at that tick `game_world_core::on_player_left_match` 0x2D2040 calls slot +24h of every rule of the core (the vector at core+18824h..+18828h, 0x2D2119..0x2D2148); `kd_stats_rule::on_player_left_match` 0x323A00 clears the place's `online` (rule+114h + 8 × place; vtable 0xA177D4, whose +20h, on_player_entered_match 0x3239F0, sets it on 0xE9). It is in the world (snapshot_rules.md §2.7), so a late joiner or a resynced game has it too, and every game has it at the same tick. `kd_stats_rule::fill_match_hud_state` 0x323980 (+44h) copies kills, deaths and `online` of every place into the hud's state at +98h + 8 × place, the state being hud+24h..+2D8h (`update_ui` hashes it, 0x23B2D2): `online` of place i is hud+0C0h + 8i. A lost link and a leave look the same to the other games: one 0xEA, after 10 s of silence or at once; a lost game that comes back to its place is entered again (0xE9) and `online` is set again. A game started anew that connects to its place before the server saw the old one go replaces the old link: its leave is sent first, its entry at a later tick (the match server's test `a_new_connection_for_a_live_place_is_its_leave_then_its_entry`). The place reaches slot +24h (and +20h) as a dword whose upper three bytes are not the place's (`process_events` 0x2D2180 keeps the place in the low byte of an argument's stack slot, 0x2D218B, and pushes the dword, 0x2D2194): a rule reads its low byte, as kd stats' `movzx` does (Artifact Hunt, patch 171, "The place of slots 8 and 9").
- **What the stock game did with it** (PROVEN): `game_world_ui::initialize_match` 0x234880 (once at the match's start, again after a late join's install, §3.13) puts a row for every place below the count into the scoreboard's array by SetElement (the value interface's vtable+34h, index = the place, 0x23537A..0x23538A), and nothing ever takes one out. `update_ui` 0x23B200 (the name LIKELY: 0.10b's `game_world_ui::update_ui` loops over the places while `m_players_list_visible` and calls `set_player_online_status`, as this does; 0.10b's `initialize_match` skipped places of no team and put the rest in at a running index; the label is new in `tools/re-kit/v026g/inferred.tsv`), while the list is shown (hud+0BAh) and the state changed, calls `set_player_online_status` 0x23A7F0 (`root.set_online_player(name, online)`) and `set_player_stats_info` 0x236D30 (`root.list_update_player`) for every place below the count (0x23B42C..0x23B475). In the movie (`hud.swf`, `PlayerList.set_online_player`, `PlayerListRenderer.updateData`) a row whose `online` is false gets the name colour 0x999999: a left place stayed as a grey row, and a place not yet entered too. `set_online_player` finds the row by its name, so with two places of one name the old place's call set the new place's row (the first of that name) and the new place's call set it back.
- **The patch** (`TAB_LIST_HOOKS`, `TAB_LIST_LOOP`, the builds with the late join; its code in `late_join_026g.asm`, with no C change, so `late_join_026g.section.bin` differs in its first 4096 bytes alone, assembled by NASM 2.16.03, the C part kept):
  - `tab_row` (late-join page +2480): 0x23537A's 16 bytes (`lea eax,[esp+58h]` / `push eax` / `mov eax,[esp+138h]` / `push ebx` / `push eax` / `call edx`) become a call of it and nops. It appends the row (PushBack, vtable+3Ch, the call the enemies' ids already use at 0x234F2D; the interface's order is Scaleform's `Value::ObjectInterface`: +34h SetElement, +38h VisitElements, +3Ch PushBack) when the place's hud byte is not 0, so the array is dense and in place order; and it sets the state dword (`.srpd`+0E40h, `TAB_LIST_STATE_OFFSET`) to -1 at every row: a list was made.
  - `tab_shown` (+3600): 0x23B421's `cmp byte [edi+0BAh],0` becomes a call of it and two nops; the `jz 0x23b477` after it stays and takes the flags it leaves. While the list is shown it makes the mask of the places in the match (the hud's bytes, for the count the loop after it reads, at most 20) and, when the mask is not the dword, calls `rebuild_lists` (§3.13) with the hud and the hud's own options (hud+1Ch) and stores the mask after it. `lists_hook` (+3456) ends a run of the lists whose return address is install_context's or tab_shown's.
  - The loop's body 0x23B447..0x23B476 is rewritten in place (48 bytes, the same calls): a place whose hud byte is 0 is skipped, no `set_online_player` and no `list_update_player` for it; list_update_player gets the place by `push ebx` (it reads the low byte alone, `movzx esi,byte [esp+44h]`, the byte the original stored at [esp+14h] and pushed as a dword).
  - No site holds an address, no base relocation is under them, and the code finds the state page from its own address.
- **What changes for a player** (the spec has the list): a left place's row goes; a place not yet in (loading at the start, a newcomer being prepared) has no row until it enters; a lost player is listed until the server's timeout, then not, and again if it comes back to its place. The second list (the replay bar, `root.set_players_list`), the enemies' ids and the results screen keep every place. Nothing a match computes: games with and without the patch play together, and no server rule asks for it.
- **Not done: a lost player greyed for the rooms' ~90 s.** The games cannot tell a lost link from a leave: both are one 0xEA, and nothing a game has says that the server keeps the seat. It would take a UI-only message from the server (a mask of the places away with a seat kept, sent at each change and with every sync), a hook in `on_match_packet_received` for it (the dispatcher skips an unknown id, 0x27A5AB, so stock games ignore it), the mask in `.srpd`, and `tab_row`, `tab_shown` and the loop listing those places too (the stock `set_online_player` greys them). Not built.
- **Builds:** without a server sha256 `c7ce9fdf778c67b1c417bbb86ef79ddbb6cc17e3112836ab76bb60ae6fe6e3ff`, with `--server=skhid.link:1234` `d5820608283c2f520f4af87f50e3ffb407bfe366bdeaf16f7072fb0c506d4d6d` (the tool's REVISION, 23). Against the build of `main` 7cb1e45, 67 bytes more differ before `.srp` (942 in 92 ranges, against 875 in 89); `.srp` differs in the late join's assembly.
- **Checked:** `selftest_026g.py` check 39 (all 1496 checks pass, NASM 2.16.03); `check_tab_list_026g.py` (Unicorn 2.1.4) runs 0x23B421..0x23B477 with the game's own 0x234880 list code on made-up huds, the build and the original; `check_revision6_026g.py` (the lists made again, now with every place in the match) and `check_late_join_026g.py` (the late-join code from the sources) pass. **Not run:** a game.

### 3.37 A model's LOD and screen factor at a wider field of view are the original's (written 2026-10-19, README patch 40, the next release's revision; the note: `fov_lod.md`) — PROVEN in the code and the data, the projection, select_lod and the screen factor run with Unicorn; not run in a game

The report: "with a high FOV some models disappear" (patch 22's `uro_fov`, 50 to 100).

- **The frustums** (PROVEN). `camera_director::apply` (0x243440) takes the camera's slot 0 (0x242900, `fov_projection` in the build) and gives it to `scene_renderer::set_projection_matrix` (0x21B50) and the render world (0x118300, scene+42Ch); `renderer_context::set_scene_view` (0x149A90) makes p (+4F58h) and vp (+5098h) of it (`set_p` 0x14A6F0). `stage_visibility::frustum_culling` (0x1B74D0), the portal sectors (0x1C5F20), the grass, the particles and the HiZ occlusion (0x1D7AA0 copies v, p and vp) all use that vp: nothing is cut at the screen's edges. The 65-degree constant 0xA2D9EC has one reader, 0x24293A.
- **The LOD** (PROVEN; the 0.10b source is `render_model_static.cpp`, the same code). `select_lod` (0x16EEC0, `(instance, vp)`, eax the eye, `ret 8`): no LOD1, no choice; type 0 compares the distance with param0..2 (default 20/40/240, 0xA7A808); type 1 transforms the box's eight corners by vp and compares half the larger NDC extent (`mulss xmm0,[0x927A44]`, 0.5, at 0x16F2A4) with param2, param1, param0 (default 0.4/0.2/0.001): under param2 it returns 3, and `get_surfaces` (0x16F390) gives no surfaces for 3 (0x16F46A). In retail `resources.db`: 952 of 1532 static models have LOD1, 281 of type 1, 20 with a param2 of 0.01 to 0.2 (README patch 40 names them). London (patch 14): 110 of type 1 with param0 0.2 to 0.9, whose LOD1 meshes drop whole surfaces: the case the owner saw (2026-10-20), the LOD0 -> LOD1 switch, fixed by the select_lod correction alone (`fov_lod.md`). LIKELY: LOD 3 usually draws LOD 2 or 1 after all (`get_surfaces` 0x16F3E6 falls back while a LOD's count is 0; LOD 3's count is never written by the cooker, in memory dlmalloc does not zero).
- **The screen factor** (PROVEN). `calculate_screen_factor` (0x158D80, esi the surface, edi the eye, `[esp+4]` p; called only by `scene::calculate_screen_factors` from `stage_visibility::execute_stage` 0x1B6B99 with p) projects the box through a look-at and p and stores the share of the screen it covers (at most 1) times 100 (`fmul dword [0xA710D0]` at 0x1590AF) at +58h (x 6 for some materials). Read by the shader LOD (0x158D20, inlined at 0x177449: 0.75/0.5/0.25), the sun's casters (0x176340 from 0x1752B8, per-cascade thresholds), spot shadows (0x190E49), rain occluders (under 10, 0x17C7ED) and LPV.
- **Stock** (PROVEN). The stock angle is 65 x z, z at most 1 (0x1F3480): the thresholds never met a wider view. At 65 the build's matrices are the original's.
- **The patch** (`FOV_LOD_HOOKS`, `FOV_LOD_STATE_OFFSET`; the builds with the late join): `fov_projection` keeps k = max(1, tan(A/2) / tan(65 z/2)) at the state page's +E50h (after the Tab list's dword at +E40h, §3.36; two `fptan`, the clamp `fcmovbe`, the store, before the matrix builder's call; the angle it passes is bit for bit patch 22's). 0x16F2A4 (8 bytes) and 0x1590AF (6) become `call` + nops to `fov_lod_scale` (late join +6E0h) and `fov_screen_scale` (+700h): the original instruction, then by k when k is not 0, `ret`. Their relocations (0x16F2A8, 0x1590B1) are disabled.
- **Revisions.** Rendering only: no match computation reads a LOD or a screen factor. No `simulation_changes.tsv` row; games with and without it play together.
- **Builds:** without a server sha256 `19ac89832023349fc20688c8b9b3635364298c5056da54af310c68af0f189ceb`, with `--server=skhid.link:1234` `4e9babea7d2b4e3c9ac08bc656a69805b5354d4833e071b0aa96498424c86548` (the revision byte REVISION's, 24). Against the builds of `main` bee9dc3 (`13084277…566c`, `0384d1ec…063c`) they differ in file 0x1484AF..0x1484B4 and 0x15E6A4..0x15E6AB (the two sites), 0xB71E47 and 0xB728AD (the two relocation entries), 0xC4BC60..0xC4BCED (fov_projection) and 0xC4C0E0..0xC4C115 (the two scales) and the PE checksum, and in nothing else (compared byte by byte).
- **Checked:** `selftest_026g.py` check 40 (and checks 15 and 23); `check_fov_lod_026g.py` (Unicorn) runs the projection (k at 50 to 100 and five zooms), select_lod on a Kamaz-sized box (out at 113.7 m at 65 in the original, at every setting in the build; 87.4 m at 80 and 62.5 m at 100 with k zeroed) and the screen factor (equal to the original's at 20, 60 and 150 m). **Not run:** a game.

### 3.40 The player's own row in the Tab list is gold (written 2026-10-20, README patch 43, the next release's revision; the rule: `tab-list-left-places.md`) — PROVEN in the code and the movie, on_activate's end run with Unicorn; not run in a game

The owner: "when pressing tab in game, your own character should be gold", "just like when you kill or get killed in a kill list top right".

- **The colour** (PROVEN, `flash_movies/hud.swf` of `resources.db.patch_22`, the last patch with the movie, decompiled with FFDec 25.1.3). `survarium.constants.Colors`: `PLAYER = YELLOW = 15852869` (0xF1E545), `PLAYER_ST = "#F1E545"`; the lobby movie's `Colors` is the same. The kill list: `CombatLogItem._colorCode = [OTHER_PLAYER, ENEMY, PLAYER]`, indexed by `who_team` / `victim_team`; `game_world_ui::on_player_killed` (0x237C70) sends 2 for the player's own place (`cmp [esp+13h],cl` / `mov esi,2`, 0x237EAA and 0x237FE2), else 1 for the other team and 0 for one's own (`[+45ECh]`). The Tab list: `PlayerListRenderer.updateData` sets the name's colour `Colors.PLAYER` when the row's `isLocal` is set (in both branches, with and without a squad icon) and puts a white 15 % background behind it; `PlayerList.addPlayersList` and `set_local_name` set `isLocal` on the row whose `name` is the name `HUD.set_local_player` gave (and select it). The same colour as the kill list's, from the same constant.
- **Who gives the name** (PROVEN). `root.set_local_player` (0x9FE534) has one caller, `chat_handler::set_local_player_name` (0x209AC0), which invokes it on the chat handler's movie. Its callers: the lobby client's 0x8F (`lobby_client::on_message_received` 0x274A00, table 0x275138; the account's name, lobby client +1E55D0h), sent at the sign-in (lobby.md section 2.15), when the chat handler's movie is the lobby's (LIKELY), and `game_world::on_activate` (0x1F9340) after `chat_handler::set_mode` (0x209430) has given the chat handler the game world's movie (world+204h, `root.chat`), the hud. on_activate does it when the game's network client's vtable 0x9FFB14 +20h says so (0x372420, `mov al,1`, one body that identical-code folding shares with other functions; what the slot means is not established), with the lobby client (+3Ch, 0x219960, network client +1E0h): "[%s] %s" (0x9FB140) of its clan (+1E5650h, at most 14 characters) and name, or the name (0x1F53D0), as `initialize_match` makes a row's name from the place's clan (+48h) and name (+8) (0x23506F..0x2350D8). Both come from the server's one account (`wire::account_body`, `play::match_profile`: name and `clan_tag`).
- **Why no row was gold** (PROVEN). The call at 0x1F9498 is under `mov eax,[0A8394Ch]` / `test eax,eax` / `jz 1F949Dh` / `mov ecx,[0A83948h]` / `cmp dword [ecx],1` / `jnz 1F949Dh`: the journal's flag, set by journaling's start (0xEB310, `xchg` at 0xEB37C) for a use other than 0, and its use (1 record, 2 replay; §3.10). The stock default recorded, so the hud had the name; patch 14 (revision 4, 2026-10-13) made the default "0": since then `PlayerList._playerName` is "" in every match and no row is `isLocal`.
- **The patch** (`TAB_SELF`, every full build: with and without the late join and over on_hash_mismatch, as patch 14's default): 0x1F9478 `85 C0` → `EB 0D`, `jmp short 1F9487h`. The two addresses (relocations at 0x1F9474 and 0x1F947E) are not under it, nothing aims at 0x1F9479. The movie is not changed.
- **What changes:** in a match the hud's PlayerList and chat get the player's name at on_activate, as with the journal on: the own row's name gold (0xF1E545) on a lighter background and selected, in both teams' lists, also after the lists are made again (patch 39, late joins: `addPlayersList` marks it by the kept name). The match chat's `GameChat` styles lines whose name is that name as the player's own (which name its lines carry was not checked). Rendering only; no simulation change.
- **Builds:** without a server sha256 `2ac4a26b2dbc286f41f95fcea2a24e8827d802bf448778b19c7d6b280f4380fa`, with `--server=skhid.link:1234` `6c6dfe49fb3e74f9824ca2991454752205469b76f983ef7458c7fd5d7c7fd659` (the revision byte REVISION's, 25). Against the build of `main` b97133d (`12006dd9…a8b4`, revision 25's) the first differs in file 0x1E8878..0x1E8879 and the PE checksum, and in nothing else (compared byte by byte).
- **Checked:** `selftest_026g.py` check 43 (all 1584 checks pass, NASM 2.16.03); `check_tab_self_026g.py` (Unicorn 2.1.4) runs 0x1F9395..0x1F949D with the game's network client (+20h, lobby_client), lengths, memcpy and 0x1F53D0 (stubs: _snprintf, set_mode, set_local_player_name): journal off, the original gives no name and the build "[SRP] sheep" / "sheep"; recording, both "[SRP] sheep"; played back, the build alone; +20h saying no, neither calls; the builds with and without the late join and over on_hash_mismatch give the same; the stack balanced. **Not run:** a game.

### 3.41 A weapon wears the camouflage its item holds (written 2026-10-20, README patch 44, the next release's revision; the rules: `weapon-camo.md`) — PROVEN in the code, the site and the code run with Unicorn; run in a game (the lobby), not in a match

The owner's request: the armour camouflages on the regular weapons, painted where the premium weapons are.

- **Why weapons stay plain** (PROVEN). Only three places make a camouflage_decal_cook_parameters (`type_to_int<P*>` 0x119590 has three producers): the profile's visual for the character's seven parts (0x204560: `parameters/camo_available` and `data/camouflage` of the part's merged config, then 0x129830 asks for a class-6Ch bake per flagged part), the lobby's decal editor (0x2641A0, one part of a model on screen, callback 0x2648E0) and skeleton_model_instance_cook's bake (0x1268C0), dead: the variant type it tests is never set. weapon_cook (0x24A920 → 0x24ACF0) queries `object/model` as class 10h with no user data and asks for no bake. The weapon's merged config (0x30A880 → 0x2F14C0) holds its upgrades as for armour.
- **What a bake needs** (PROVEN). The baker (0x12D1D0) takes surface `[P+794h]` of `get_all_surfaces([P+790h])` (0x159700) and its gbuffer material's textures; the camouflage layer is P+520h/+5ACh/+6C4h (diffuse, `_nmap`, `_smap`; fresnel never), its scale P+798h (4.0, [0x9E4EB4]); the `<diffuse>_aoac` layer must load or the type is refused, silently (0x12E8E9). The baked files are `user_data/streamed_textures/<P+7A4h><d|n|f|s>.dds`. P+7A0h is 1 in the editor only.
- **A camouflage's data** (PROVEN). The camouflage item's modification is a type-3 modifier at path `data` (`camouflage`, `<texture>`); 0x2F1430 finds the path in the host config or drops the modifier: a weapon config needs a `data` table (the data patch adds one).
- **The patch** (`WEAPON_CAMO_HOOK`, `weapon_camo_026g.asm` in `.srpw` at 0xA42A000, 739 bytes since patch 47, which looks up and fills what is painted: section 3.44): at 0x24B0D2 (the model loaded, `[esp+20h]`, the merged config `[esp+3Ch]`) `call weapon_ready`, which asks for the editor's bake for each surface (at most 8) with the weapon's camouflage, `data/camo_scale` or 4.0, the name `srpw1_` and 16 hex digits that the Rust patch weapon_camo writes through `call [bake_name]` (entry `weapon_camo.bake_name`; the FNV-1a 64 of the model, surface, scale and the layers that have a texture (an empty layer's matrix is never written: not read); until 2026-11-12 `srpw1_<camouflage>_<object/model>_<surface>` and the decals' parts, too long for a Windows path under a long Documents folder: a player's crash), the game's allocator and no parent query; `bake_done` (through boost's bind invoker 0x127700, manager 0x9ED148) releases the render instance (0x11540) and frees P (0x1539D0), as 0x2648E0. Details: README patch 44.
- **Checked:** selftest check 44; `check_weapon_camo_026g.py`. In a game (2026-10-20, local): an AK-12 and an Uzi with the City camouflage in slot 2 baked their three textures and showed them in the lobby. **Not seen:** a match, a replay; the cost of many bakes at a match's start.
- **The camouflage's relief left out** (2026-11-11; the owner: "for weapons we use skins from equipment and it has this \"cloth\" pattern", "can it be removed?"; the rule: `weapon-camo.md`) — PROVEN in the code and the shader, the site run with Unicorn; not run in a game.
  - **Where the weave was** (PROVEN). Every camouflage has three textures (`<camo>`, `_nmap`, `_smap`); the `_nmap` is a cloth weave (a twill in the premium ones, whose colours are flat). The bake's shader (`bake_decal_composition.ps`, a permutation with `t_camouflage_normal`) adds it to the surface's normal as a detail and keeps it by the `_aoac` mask, when `camouflage_texture_use_flags.y` > 0; otherwise the surface's normal passes through.
  - **The type bake** (PROVEN). on_base_texture_loaded (0x12DEE0) asks, in one class-5 query, for each decal layer's diffuse and its texture of the bake's type, then for the camouflage layer's of the type (0x12E0DB; the fresnel type skips it, 0x12E0EA) and `<diffuse>_aoac` with it. A camouflage name that is empty is first made the surface's own (0x12E124: `<diffuse>` + `_camo`, `_camo_nmap`, `_camo_fmap` or `_camo_smap`, 0x9EDD60..), a character part's default camouflage. With nothing to ask for the query ends with an error at once (0x12E25A, `[ebp-8]` 0). on_textures_loaded (0x12E510) takes each result that succeeded (0x12E632: no error type and not result_error) and bakes when one texture loaded and, with a camouflage texture, the `_aoac` (0x12E8E9); else it ends with an error. The class-6Ch baker's callback (0x134450) ends with an error only when all four types did: a type that bakes nothing leaves the surface's texture of that type.
  - **The change.** Patch 47's fill names the camouflage's diffuse and `_smap` and no `_nmap`. The Rust patch `weapon_camo` (`rust/patches/src/weapon_camo.rs`, patch 44's part in the baker; `bake.own_camouflage`, a lohook of 0x12E124's `mov edx,[ebp+eax*4-4Ch] / mov edi,[ebp+10h]`, seven bytes, no relocation) sends a weapon's bake with no name for the type to 0x12E25A's side (no camouflage texture, no `_aoac` asked for), and leaves any other bake as it was. A weapon's bake is one whose files' name (+7A8h) begins `srpw` (`vostok::baker::Asker`): patch 44's own name. So a painted weapon's `n` bake asks for nothing and fails as its `f` does (two "cook of '' [class 107] failed" a surface), and its normal is the model's; with a decal the `n` bake is the decal's alone.
  - **A weapon's own `_camo` files.** Without the hook an empty name on a weapon would take `<diffuse>_camo...`, which some weapons have as other things (the premium paints, `sks_camo_nmap`: `weapon-camo.md`): a weapon with a decal and no camouflage did so until this change (all three names empty).
  - **The baked folder.** Bake format 2 (`bake_cache.rs`): every folder is deleted once, so no `srpw1_*n.dds` with the weave is loaded in place of a bake.
  - **Checked:** `check_weapon_camo_026g.py` (the names; the site from 0x12E11B on a weapon's and a character's d, n and s bake with no name, a null name and a name, the original and the build: the weapon's without a name at 0x12E25A with the registers, flags and stack as at the test, every other case the original's), `check_weapon_decals_026g.py`, `check_bake_cache_026g.py`, `check_hooks_026g.py`, `cargo test`.

### 3.42 A weapon's upgrade window shows the weapon in the air above the workbench (written 2026-10-21, README patch 45, the next release's revision) — PROVEN in the code and the scene's data, the handlers, the camera's tick and mt_draw's two sites run with Unicorn; not run in a game

The owner's request (2026-10-21): "instead of focusing on players the camera would flow to the working table and the 3d model of the weapon would have been there", "that would allow you to rotate it etc", "with weapon in the air". Patch 32 (section 3.30) still decides what is shown and has the character hold it; this draws that held weapon on its own above the workbench and flies the camera there.

**The lobby's scene** (read 2026-10-21 from `resources.db`; PROVEN unless tagged):

- The lobby menu loads the project `lobby_scene/day`: its resources query (0x21E450, the list at 0x21E594..0x21E5C5 given to query_resources 0xE5B60 at 0x21E5ED) asks `sound_scene`, `lobby_scene/day` (class 40h), cursor.swf, lobby_menu.swf, `default.player` and `static_game_parameters.options`; `projects/lobby_scene/day/client_project` and `.lua` are in the stock db, in no patch. Its static models are `level/lobby/{base,door,electric1,pipes,celling,earth}` at the origin and about 90 props. There is no table object of its own: the **workbench** is the surface `bench_gi_s` of `models/level/lobby/door.model` (mesh `|door|vis|bench|benchShape`, texture `blackout/lobby/bench_gi`), read from its `converted_model` (u32 3, u32, u32 vertex count, 28-byte vertices with the position first, then u32 4, u32 bytes, u32 index count, u16 indices): its top at y 0.90..0.91, x 3.75..4.88, z 1.70..4.60 (a long bench along the right wall, x ≈ 5.1), legs at both ends; on it a drill press (`electric1.model` surface `drill_s`, x 3.82..4.64, z 1.89..2.40, up to y 1.94) and a vice and tools (z 3.5..4.6, up to y 1.19); the weapon lockers (`door.model` `wp_locker_s1`) at z −1.5..1.23 beside it. A bayonet `weapons/6x5` lies at (3.04, 0.73, 1.56) in front of it. Between the drill press and the vice (z 2.5..3.5) the bench's top holds only flat things (y ≤ 0.95).
- The lobby's own character (lobby menu+694h) is made at (0, 0, 0), yaw π (0x21CCD2 → 0x284730: position from eax, yaw +14h = π); the squad panels' at (1, 0, 0.5) and (−1, 0, 0.5) (0x21CD33, 0x21CD94).

**The lobby camera** (lobby_camera, lobby menu+10Ch; PROVEN, emulated):

- Fields, from the camera: +98h side angle target, +9Ch height target, the **point it looks at** +A0h/+A4h/+A8h (x, the current height, z), +ACh current side angle, +B8h yaw, +BCh pitch (clamped ±1.047 by the tick, 0x2840C5), +C0h distance target, +C4h current distance, +C8h the wheel's move, +CCh and +D0h the drag's yaw and pitch of the frame, +E0h..+E8h the speeds the setter sets (|new − current| · 1.111 per second). The ctor 0x283BC0 (eax = camera, ecx = the lobby menu (+88h, +B4h), [esp+4] = the collision scene (+B0h), `ret 4`) writes +A0h and +A8h (0); nothing else writes them (every `[reg+0A0h]`/`[reg+0A8h]` write of 0x260000..0x2A0000: the tick's are of ebx = camera+4, the height and the side angle). So the stock camera always looks at (0, height, 0): the character.
- The tick 0x283EF0 (vtable 0xA09ED8 slot 4, ecx = camera+4): dt = the lobby menu's time ([+9Ch]+584Ch, ms) minus the last (0x2260AEC), at most 0.1 s, kept at [esp+10h]; height and side angle stepped to their targets (stopping within 0.001); 0x284020 adds +CCh to the yaw and +D0h to the pitch; the wheel moves the distance target (1.5..4.6); the camera's world matrix (+48h, rows right, up, forward, eye; the game's matrices are row-vector, v · M; rotY 0x15AE50 and rotX 0x1BE3A0 with esi = the out matrix and the angle on the stack, the affine product 0xEE700 out = edx · ecx) has the eye = point − distance · forward with forward = (−sin yaw · cos pitch, sin pitch, cos yaw · cos pitch) (emulated: yaw 0.5 → eye (0.94, 1.2, −1.72) from the point (0, 1.2, 0) at 1.96), shortened by a collision ray from the point (0x2844D0, the collision scene's vtable+48h); the side angle turns only the view (emulated: 0.37 turns the view by −0.37 about y, the subject left of the screen's middle). Then 0x21DF00 (eax = the lobby menu) projects the character's feet and head to the screen for the movie's `root.set_player_region` (the drop region over the character, `dragRegion`, which the upgrade window disables).
- The drag (on_mouse_move 0x283D30, vtable 0xA09EB4 slot 3, priority 10): while a button of 52h is held, −dx·(π/180)·0.1·[0xA74AEC] to +CCh and −dy·… to +D0h; the wheel −0.001 a unit to +C8h unless the lobby menu's vtable+24h answers true. 0x283EB0 (slot 5) zeroes the three at the input's end of the frame. The character's input handlers (vtable 0xA09F6C) act only in the decal editing mode (+D514h), so they leave the drag to the camera in an upgrade window. **The camera can look at any world point**: write +A0h and +A8h (and the height by the setter); the yaw and pitch set the side it is seen from.

**A lone weapon at a transform** (PROVEN): the stock lobby never shows an item on its own (section 3.30), and a new render instance would need the scene's add_model (0x21CD0), a weapon_cook query and its release. It is not needed: the character's player draws its held item every frame in player::mt_draw (0x2474A0; called by lobby_character's update 0x2849F0 at 0x284A7E, return 0x284A83, and by the match's 0x1F7DCE alone) with a transform it computes: at 0x2477C8 eax = the transform, then the item's vtable+48h — for a weapon `weapon::draw` 0x244E10 ([ebp+8] the transform, kept at +9BCh; its two locators by calculate_locator 0x243BC0 at +620h/+660h; scene_renderer::update_model 0x22280 for the model and the scope, +1808h, at the locator; update_skeleton 0x22490 with the bone matrices). The transform is the hand's (0x247763: the "weapon" bone of the skeleton times the player's +40Ch, [ebp−0A8h]) or, in the decal pose (+F49Ch), translate(0, −10, 0) built by 0x573C0 in [ebp−0E8h] (that buffer used nowhere else in mt_draw). So any transform there draws the weapon there, scope and camouflage with it; the weapon's model is placed nowhere else (update_model's callers for a weapon: weapon::draw and weapon::on_culled_player_draw 0x245250 alone). One catch: a player not seen last frame (+F4E2h, [model+110h] below the renderer's frame) and not the world's own ([ebp−1]) with +12Ch set takes the culled path (0x24757C → 0x247811: on_culled_player_draw puts the weapon at the player's root); the camera at the bench does not see the character, so the patch sends its player to the draw path.

**The movie's calls** (PROVEN, section 3.30 and `LobbyMenu.as`): the upgrade window's open calls `start_item_upgrade(itemId)` (ExternalInterface, callback 5 → 0x29A870 → 0x265DE0 → the setter at 0x265E73, patch 32's start_cam) and its close `exit_item_upgrade` (callback 6 → 0x29A890 → 0x265F10 → 0x265F44, exit_cam); patch 32's refresh after an attach (a scope, a camouflage) rebuilds the character's player, whose held weapon is drawn by the same mt_draw, so the bench shows the new weapon without a call of its own.

**The patch** (`WEAPON_TABLE_HOOKS`, `weapon_table_026g.asm` at `.srpw`+800h = 0xA42A800, 812 bytes, after the stash code (+360h, 408 bytes; room left for it to grow); its state, 40 bytes, at `.srpd`+F00h = 0xA428F00: the table, the flight, the targets x, z, yaw, pitch, the camera's yaw and pitch kept, the weapon's spin and tilt). It begins with four `jmp near`, its entries (a fifth, `left`, in round 2 below):

| site | original | patched | code |
|---|---|---|---|
| patch 32's start_cam and exit_cam ends (`.srp`+2EB8h, +2EF8h) | `jmp 2845C0h` | `jmp 0xA42A800` (`-DCAMERA`) | `camera`: patch 32's mode 1: the table on, the targets (BENCH x and z, −π/2 the nearest turn to the camera's yaw, pitch −0.25), the camera's yaw and pitch kept unless already flying, the spin and tilt 0, xmm0 1.30 and xmm1 1.2; mode 0 with the table on: off, the targets the origin and the kept yaw and pitch; then the setter |
| 0x284020 | `movss xmm0,[ebx+0C8h]` | `call 0xA42A805` + 3 nops | `tick`: on: the drag's +CCh/+D0h of the frame to the spin and the tilt (±1.2), taken from the camera; flying: x, z, yaw, pitch 5·dt of the way, set to the targets once all are within 0.001, the flight over when off; then the load. Every register but xmm0 kept |
| 0x247576 | `cmp byte [ebp-1],0` / `jne 247592h` | `call 0xA42A80A` + nop | `cull`: the table's player to 0x247592 (the draw path); else the original's two ways |
| 0x24778F | `cmp byte [ebx+0F49Ch],0` / `je 2477C2h` | `call 0xA42A80F` + 4 nops | `matrix`: the table's player: eax = [ebp−0E8h] = rotY(spin) · rotZ(tilt) with (0, 0, −0.18) of the model at BENCH, on at 0x2477C8; else 0x247798 (the decal pose) or 0x2477C2 (the hand) as the original. Every register kept but eax |

- **The table's player:** the table on, mt_draw's return address 0x284A83 (the lobby character's update), its character (the update's ebx, [ebp−0F0h] after mt_draw's `push ebp / mov ebp,esp / sub esp,0ECh / push ebx`) holding it at +D2B8h and its upgrade window open (+D515h). The squad panels' characters and every match player fail it.
- **BENCH** (4.25, 1.30, 3.05): 0.39 m above the bench's top, in the clear part between the drill press and the vice, 0.85 m from the wall; a rifle's 0.95 m along z fits z 2.58..3.52 and its spin keeps within x 3.75..4.75. The camera at the distance 1.2 and pitch −0.25 then stands at (3.09, 1.60, 3.05), in the room in front of the bench (emulated, `check_weapon_table_026g.py`), looking along +x (yaw −π/2) with the stock side angle 0.37. **GUESS:** that this is a good view, that nothing of the bench's stands in front of the eye, that the room's lights light the weapon there, and the drag's direction (the stock camera's sign turns the weapon).
- **CENTRE_Z** (−0.18; **wrong, corrected in round 2 below**: the box is rotY(π) of the mesh, and the pose moves some): the weapons' models have their grip at the origin and the muzzle along −z (the render `export_properties` bounding boxes: AK-12 z −0.673..0.265, SVD −0.937..0.284, PM −0.124..0.034); −0.18 is a rifle's middle (a pistol turns about a point 0.13 m in front of its own). **GUESS** that the weapon's model is level with an identity transform (the boxes are thin in x and y).
- **What it leaves alone:** patch 32's choice and builds, the decal pose (patch 32 keeps it 0), the least distance (0.6 while patch 32's window is open), the wheel, armour windows (the original's camera as before), the squad panels, a match (the lobby character is not drawn there; the table's player test fails for a match's players). With patch 45's code missing or the table off, every site is the original's code and patch 32 is as it was (its two jumps go to the setter's own call when `-DCAMERA` is not given).
- **Failure:** while the held weapon is not there yet (the player being made, `setup_profile` → on_player_ready), nothing is at the bench and the character's hands are empty; the camera has flown anyway. A window left open into a match stays the table's until the movie's next exit_item_upgrade, as patch 32's mode does.
- **Relocations:** none under the three sites; nothing aims inside them (the jumps to 0x284020 from 0x283FB3 and 0x284004, to 0x24778F from 0x24778B, land on their first bytes). The code finds its state with call/pop and the return address it looks for from it; it calls nothing but the setter's jump.
- **Checked:** `selftest_026g.py` check 45 and check 33 (patch 32's jumps); `check_weapon_table_026g.py` (Unicorn 2.1.4, as is and rebased): 90 ticks with no weapon's window are the original's byte for byte; the AK's window: the point within 1 cm of the bench after about 1 s and exactly there after (the height within the camera's own 0.001), the eye at (3.09, 1.60, 3.05) 1.2 m from it; a drag turns the spin and the tilt, not the camera; the close back exactly at the origin and the yaw and pitch kept in about 1.6 s, then 60 ticks with a drag as the original's; windows over windows; the nearest turn for six yaws; mt_draw's two sites in 64 cases (the table's player drawn when not seen and given an orthonormal transform with the weapon's middle at the bench; every other case the original's way, every register and the x87 stack kept). `check_weapon_preview_026g.py` passes with patch 45's camera values. **Not run in a game.**
- **Builds** (this branch, 2026-10-21): without a server sha256 `860644dc46d32557034112fa6d6858fd23265b55fbfe6bdca5847add752a7f97`, with `--server=skhid.link:1234` `c37e73ae528b4d33b250daa88a3ddbbd5c67b045f47947b4d758c17eb7391ab3` (12 910 200 bytes each).

**Round 2** (2026-10-21, after the owner's game run of e93fb6f0, merged into feat/weapon-camo: the camera flew to the bench and the weapon was there; the owner: "lmb should also rotate above the crafting table", "the weapon should be centered", "now it is in the end", "sorry, I meant z axis", "the weapon should spawn first and then camera move to it (or happen at the same time)", "the lamp under the table should give more light", and of the left button: "it should only move weapon, when the cursor is currently not moving an item"). `weapon_table_026g.asm` is 1 488 bytes, its state 48h bytes (+28h READY, +2Ch HOLD, +30h the time held, +34h the left button's state, +38h the weapon's middle), and a fifth entry:

| site | original | patched | code |
|---|---|---|---|
| 0x283D81 | `test byte [eax+0Ch],52h` / `setne al` | `call 0xA42A814` + 2 nops | `left`: a button of 52h as before; at the bench (the table on, the camera there) the left button (01h) too when the lobby menu's vtable+24h (is_mouse_over_ui 0x225220, the movie's `root.get_mouse_over`: the top-most display object under the cursor is not the drag region and not the stage) answers false at its press's first move, until it is let go; true (a control, an item being dragged from the inventory) blocks it until it is let go |

- **Why the pivot was at the end** (PROVEN in the data and the code, emulated). A weapon's mesh (its `converted_model` vertices) is not in the frame of its render model's box (`render/export_properties` `bounding_box`, kept at render_model+108h by load_properties 0x1582C0): the box is rotY(π) of the mesh, the engine turns it back (skeleton_render_model_instance::update_render_matrices 0x15A590 copies the model's box to the instance's +62B8h and transforms it by rotY(π), 0x15A77F). The AK-12's mesh lies along +z (z −0.265..0.673), its box along −z (−0.673..0.265): the first round's CENTRE_Z −0.18, read from the box, was 0.38 m from the middle, by the stock's end. And a weapon is drawn posed: the bones mt_draw gives weapon::draw ([ebp−0Ch], [ebp−18h] of them; bone matrices in model space, rows, as update_render_matrices skins with the model's inverse binds +140h × each bone, 0x15A7DC..0x15A7EC) are its 3rd-view idle; bone 1 (`offset`, the body's, every weapon of the data) moves the PM's and the APS's body 20 cm along +z.
- **The middle at the bench** (PROVEN in the code; the arithmetic emulated on the AK-12's and the PM's data). The held item (player+128h), when a weapon (vtable 0xA04174, its ctor's alone), has its skeleton model at +1810h (load_weapon 0x243A9A), its render instance at +108h (skeleton_render_model_instance, vtable 0x9F0F24), the model at +62B4h: the middle = (−cx, cy, −cz) of the model's box centre × bone 1's inverse bind × bone 1's pose of the frame; row 3 of the transform = BENCH − middle × the rotation, so the weapon turns about it. A box of ±1 (the exporter's default in the model's `render/export_properties`: 14 weapon models of the data, the A-545, AK-74U, AKMN, IZh-27, both Mosins, TOZ-122, TOZ-34 and Vepr with their camo copies), anything missing or not a weapon: (0, 0, 0.2) of the model. The middles along the length (z, the posed mesh's box, from the data): AK-12 0.204, SVD 0.326, PKP 0.256, Mosin 0.221 (box ±1: 0.2 used, 2 cm off), Remington 870 0.242, KRISS 0.161, Uzi 0.085, PM 0.246, APS 0.265, MP7 −0.050, PP-2000 −0.076, P90 −0.028, ASh-12 −0.005, Magnum −0.009; a constant would have been up to 0.28 m off.
- **The weapon first, then the camera** (PROVEN in the code, emulated). A lobby character makes its player while +D2C4h holds the player's query (setup_profile 0x284CB7; −1 none: the ctor, on_player_ready 0x284F86) or +D2C8h is set (a setup_profile waiting for it, 0x284BB2). Until then the table's player's held item stays in its hand (the old player's weapon, the chosen kit's); after, it is drawn at the bench and READY is set. The window's start sets HOLD: the tick then holds the camera (the three steps' speeds +E0h, +E4h, +E8h 0, the flight not stepped) until READY, at most 2 s; then the speeds the setter gives (|target − now| · 1.111 a second) and the flight. A weapon its kit already shows needs no new player: READY at the next draw.
- **The light** (data, `../../scripts/content-edit/lobby-scene-2.json`, which replaced lobby-bench-light-1 on 2026-10-22): a point light of the bulb above the workbench (`point_light(7)` at (4.81, 3.02, 2.91), 1.81 m from BENCH, behind it seen from the camera: the ceiling lamp's `point_light` copied, its warm colour, intensity 3, range 5 m) and a second bulb made as the bench one (`level/lobby/bench_bulb`, the bench bulb's own socket and see-through glass cut out of `electric1` by the content pack lobby-bulb@1, tilted 50.7 degrees on a drop wire, a `wire_set`, from the `electric1` wire over the artefact table poster) with `point_light(8)` at its tip, (3.40, 3.17, 3.88), intensity 1.15, range 4 m, attenuation_power 2 (the poster behind it half as lit, BENCH as with 3, 5 m, 7.7), 2.22 m from BENCH on the camera's side; raising the ceiling lamp itself, the PR's first version, left the bench dark. The first version (lobby-bench-light-1, revision 27) raised the ambient fill light under the workbench's end (`client_objects[49]`, ambient_light(3)) intensity 1 → 2.5, radius 3.1 → 3.6 m; the owner saw it as a fake white light. In the content patch, not the exe.
- **Checked:** `check_weapon_table_026g.py` 28 checks (as is and rebased): the hold and the speeds given back, the 2 s limit, the character making its player (the held item in the hand, READY 0), the middle of the AK-12 and the PM at the bench and the fallbacks (a default box, not a weapon, no item), the left button (52h as the original; the left button not, but at the bench with its press off the movie; blocked when on it until let go; is_mouse_over_ui asked once a press); the round 1 cases. Selftest check 45 adds the site and the facts above (on_mouse_move reads only al after it; the weapon's, the instance's and the character's fields). **Not run in a game.**
- **Builds** (round 2): without a server sha256 `56ade5122f6438550e35222109597951104c2e6818aca474c1a8a3d263b668c6`, with `--server=skhid.link:1234` `3867f3ff8b7bdcf8f66ff2cb341d9549bc29f0934acd8c2ca642622e4775b84f` (12 910 712 bytes each).

**Round 3** (2026-10-21, after the owner's game run of round 2: "vss vintorez is not centered around the gun", "i mean rotating"; "when adding camo or scope, is it possible to not have the time where previous model disappears, empty screen is shown, and a new one appears"; and patch 47's need of the bench transform). `weapon_table_026g.asm` is 1 798 bytes (to `.srpw`+F06h), its state 90h bytes.

- **Why the VSS turned off its middle** (PROVEN in the data, emulated offline). Its render box (`render/export_properties`, x −0.296..0.021) holds a second magazine (bone 8 `magazin2`, 491 vertices) parked 28 cm beside the gun in the bind pose; the round-2 middle took the box's centre, 13 cm to the side, so the gun turned about a point beside it. The SR-3M and the Val share it (their `magazin3`), the SKS parks its stripper clip 35 cm beside (16.5 cm off), the vz. 58, the MP-153 and the Winchester others. And 14 models have the exporter's default box (±1) and fell back to (0, 0, 0.2): the AK-74U, the Vepr, the TOZ-34, the IZh-27, the AKMN, the A-545, the TOZ-122 (4 to 12 cm off); the Magnum's box holds its spare rounds; the RPD's and the Mosin's bodies are off the axis.
- **The fix.** The box's centre is taken with its x 0 (parts are parked beside the gun, not along it), then through bone 1 as before. The weapons this does not put within 1 cm of their middle are in a table MIDDLES (26 entries of 8 bytes: the items_dict id, the posed gun's middle in the model's space in mm, the parts parked beside it left out), keyed by the items_dict id of the record the character's player was built from (round 3b below; round 3 read weapon+25Ch, which crashed). The survey (every weapon of `items_dict`, 83, its config's `object/model`, all its surfaces' vertices posed by the 3rd-view idle, parts more than 10 cm beside bone 1's body left out) before and after:

| weapon (items_dict id) | model | round 2 | now | how |
|---|---|---|---|---|
| sks (109) | `weapons/sks` | 16.5 cm | 0.7 cm | box |
| sks_premium (2246) | `weapons/sks_camo/sks_camo` | 16.5 cm | 0.7 cm | box |
| sks_premium_2 (2247) | `weapons/sks_camo/sks_camo_st` | 16.5 cm | 0.7 cm | box |
| vss (308) | `weapons/vss/vss` | 13.0 cm | 0.8 cm | box |
| vss_premium (335) | `weapons/vss/vss` | 13.0 cm | 0.8 cm | box |
| sr3m (309) | `weapons/sr3m/sr3m` | 13.0 cm | 0.8 cm | box |
| sr3m_premium (336) | `weapons/sr3m/sr3m` | 13.0 cm | 0.8 cm | box |
| val (307) | `weapons/val/val` | 13.0 cm | 0.8 cm | box |
| vepr (216) | `weapons/vepr` | 12.2 cm | 0.0 cm | table |
| vepr_premium (2244) | `weapons/vepr_camo/vepr_camo` | 12.2 cm | 0.0 cm | table |
| ak_74u (13) | `weapons/ak74u` | 11.8 cm | 0.1 cm | table |
| ak_74u_premium (2243) | `weapons/aks74u_camo/ak74u_camo` | 11.8 cm | 0.1 cm | table |
| magnum (56) | `weapons/magnum/magnum` | 9.5 cm | 0.0 cm | table |
| vz58 (2213) | `weapons/vz58/vz58` | 9.0 cm | 0.6 cm | box |
| toz_34 (16) | `weapons/toz34/toz_34` | 8.4 cm | 0.1 cm | table |
| izh_27_lancaster (108) | `weapons/izh_27_lancaster/izh_27_lancaster_` | 8.2 cm | 0.0 cm | table |
| izh_27_lancaster_premium (337) | `weapons/izh_27_lancaster/izh_27_lancaster_` | 8.2 cm | 0.0 cm | table |
| izh_27_lancaster_premium_2 (2251) | `weapons/izh_27_lancaster_camo/izh_27_lancaster_camo_st` | 8.2 cm | 0.0 cm | table |
| winchester_1894 (90) | `weapons/winchester_1894` | 8.0 cm | 0.1 cm | table |
| mp_153 (110) | `weapons/mp153/mp153` | 6.5 cm | 0.1 cm | table |
| akmn (80) | `weapons/akmn/akmn` | 4.6 cm | 0.0 cm | table |
| akmn_premium (2241) | `weapons/akmn/akmn_camo` | 4.6 cm | 0.0 cm | table |
| akmn_premium_2 (2242) | `weapons/akmn/akmn_camo_st` | 4.6 cm | 0.0 cm | table |
| a_545 (220) | `weapons/a_545/a_545` | 4.3 cm | 0.1 cm | table |
| toz_122 (12) | `weapons/toz_122` | 4.1 cm | 0.1 cm | table |
| fort_17 (64) | `weapons/fort_17/fort_17` | 3.9 cm | 0.2 cm | box |
| pm (89) | `weapons/pm/pm` | 3.8 cm | 0.7 cm | box |
| aps (126) | `weapons/aps/aps` | 3.7 cm | 0.2 cm | box |

  Every other weapon was within 3 cm before and is within 1 cm now (the largest 1.0 cm); none is off by more than 1.0 cm now. A scope's model (the `_n_<scope>` variants) shares its weapon's id and so its middle.
- **No empty bench on a refresh.** An attach (a scope or a camouflage) makes the lobby build a new player (setup_profile → the query, +D2C4h, until on_player_ready). Round 2 drew the held item in the hand meanwhile, so the bench was empty until the new player came. Now, once the bench has shown a weapon in this window (READY), the current player's weapon stays at the bench through a rebuild, and the new player's is drawn there from its first frame; a weapon's window over a weapon's keeps READY too (no camera hold). **Not reachable:** keeping the old weapon until the new one's camouflage bake has landed: on_player_ready (0x284F20) puts the new player in at once and lets the old one go, so the old weapon cannot be drawn after it; the new one shows plain until its bake lands (the first time a camouflage is seen on that weapon: later ones come from the baked files' cache, faster).
- **The interface** (`WEAPON_TABLE_STAMP_OFFSET`, `WEAPON_TABLE_MATRIX_OFFSET` in patch_026g.py): every time the held weapon is drawn at the bench, the transform it is drawn with (a float4x4, rows, v · M as the game's, row 3 the translation, 64 bytes) is kept at the state's +50h (`.srpd`+F50h) and the u32 at +48h (`.srpd`+F48h) grows by 1. Valid while the state's +0 (TABLE) and +28h (READY) are 1.
- **Checked:** `check_weapon_table_026g.py` 32 checks (as is and rebased): the VSS's and the AK-74U's middles (its table) from the data at the bench within 1 cm of the gun's, the AK-12's and the PM's, the fallbacks; a rebuild after the bench was shown keeps the weapon at the bench, before it the hand; a window over a weapon's keeps READY; the transform at +50h and the stamp. The selftest as before. **Not run in a game.**
- **Builds** (round 3): without a server sha256 `901a166ea43ff19dbf17682444c14afd7b782933c9e93f3f03dcea601ee8b71d`, with `--server=skhid.link:1234` `a9f93e91d94e877db1ba3f4e8b5e13506e0635b72c65562248fcd92a225fd21f` (12911224 bytes each).

**Round 3b** (2026-10-21, the owner's crash: Optics on the VSS, ACCESS_VIOLATION at 11:18:24.004 just after the camouflage bake; the minidump `crash-vss-20261021/crashes/Survarium-#2777_261021-111824.dmp`: eip 0xA429BE3, `movzx eax,word [eax]` with eax = 2, the read at address 2). Round 3 took the held weapon's items_dict entry from weapon+25Ch (an upgrade item's dictionary pointer in weapon::draw's loop, 0x24505F); for the held weapon itself it is not a pointer (2). Now the table's key comes from inside the lobby character alone, which is_table has checked (mt_draw's caller, its +D2B8h the player): its current profile copy (+18h + 4634h × +D2B4h, the index below 3), the kit it shows (+D2B5h, below 3 and the copy's kit count +57h), that kit's slot 7 or, empty, slot 10 (patch 32's find_kit; patch 32 puts a stash weapon in the chosen kit's slot 7 of the scratch profile it is built from), the record's index below 69 and the copy's item count (+1564h), and the record's +4 (u16, the items_dict id, as the inventory's records: weapon_stash_026g.asm). Any index out of range: the box's way (the round-2 method with x 0). No pointer the code reads is unchecked: the weapon by its vtable, its model chain by the render instance's vtable and non-zero pointers (round 2's, run in the game), the rest inside the character. During a rebuild the copy may already be the next player's (the old weapon drawn with the new record's middle for those frames: the same weapon after an attach). `check_weapon_table_026g.py` 38 checks: every case with weapon+25Ch = 2 (the crash's value), the VSS, the AK-74U by its record, a copy index, a kit and a record out of range (the box's way). 1 894 bytes (to `.srpw`+F66h). Builds: without a server sha256 `69a77f17875f92559bc6f4dbed3434d5f1ec89d6d4fc3dd3667686e6c5c2b3f5`, with `--server=skhid.link:1234` `8729de50bd14c85738d8701f4b2c10939d2b279046e3e84238d6bfb4482bbf98` (12 911 224 bytes each). **Not run in a game.**

**Round 3c** (2026-10-21, the owner on e71eb9f7: "vepr is not centered it is a bit to the right"). The bench shows a weapon side on (its length along the screen), so "to the right" is along its length. The Vepr (and its premium) has the exporter's default box, so its middle came from the table, which held the middle **posed by the 3rd-view idle**. The Vepr also has an `item/stand/3rd_view/preview` animation (as the SKS, PPSh and Uzi), in which its bone 1 (`offset`) is at the origin, not 7 cm along as in the idle: the gun drawn in that pose had its middle 6.9 cm along (and 1.4 cm sideways, 2.1 cm down) from the table's. Which animation the lobby's held weapon plays is not read in the exe (GUESS: the preview where there is one; the owner's 7 cm matches it). Now the table holds each gun's middle in its **bind space** (the idle's middle through the inverse of bone 1's skinning in the idle), and the code takes it through bone 1's inverse bind and pose of the frame, as the box's: the middle is right in whatever pose the weapon plays. The same 26 entries (the values change where bone 1 moves in the idle: the Vepr, Magnum, RPD, Winchester, 9A-91). State A0h bytes (+90h the bind-space middle), 1 926 bytes (to `.srpw`+F86h). The 3D survey (all 83 weapons, each in its idle and, where it has one, its preview; error = the middle drawn minus the gun's posed middle; x sideways, y up, z along):

| weapon (id) | pose | round 3b x / y / z (cm) | now x / y / z (cm) |
|---|---|---|---|
| vepr (216) | preview | 1.4 / -2.1 / 6.9 | 0.0 / 0.0 / 0.0 |
| vepr_premium (2244) | preview | 1.4 / -2.1 / 6.9 | 0.0 / 0.0 / 0.0 |
- worst x (sideways): round 3b 1.4 cm, now 1.0 cm
- worst y (vertical): round 3b 2.1 cm, now 0.2 cm
- worst z (length): round 3b 6.9 cm, now 0.1 cm

  The Vepr-12 (another model, the box's way) is within 0.9 cm in its idle (it has no preview). `check_weapon_table_026g.py` 42 checks (the Vepr in both poses from the data). Builds: without a server sha256 `91c233ddcffccc9b548ffd54e40e1943bf601f873b1c7dcdea8942d6dc77f801`, with `--server=skhid.link:1234` `5fd38b4895bb10583f9ee752830b0fe75bfcc6a1cb646d08f34d0cbe4543be47` (12 911 224 bytes each). **Not run in a game.**

**Round 4** (2026-10-23, the owner's report on a local game of main with PR #312: "i can press attachments and then quickly esc, what happens is that the weapon I was trying to attach too, is now in my hands, even though in inventory I have a different weapon"; the screenshot: the chosen kit's weapon slot shows a Mosin carbine (its weapon 2, no weapon 1), the character holds a blue-camouflaged long rifle, the window's). PROVEN in the code, emulated:

- **The Esc path is the close's.** The movie's Esc (`close_active_window`) calls the open popup's `UpgradeWindow.closePopup`, which dispatches CLOSE (or, with the decal editor open, only leaves the editor: the window stays open); `closeModifierWindow` calls `exit_item_upgrade` whenever `_upgradeShown`, which `openModifierWindow` sets for every window it tells the game of. The screenshot agrees: the camera is back at the character (patch 45's table off), so the close ran. READY is not read by the close.
- **Why the window's weapon stayed.** `setup_profile` (0x284B10) returns early (0x284B83 → 0x284CF8) when the kit asked has the id (copy+76Ch) and revision (+4614h) of the **shown** copy (+D2B4h), the last asked id (+4) is that id and no call waits (+D2C8h); it does not look at a player being made (+D2C4h). The shown copy changes only when the player arrives (on_player_ready 0x284FAC). Patch 32's scratch (a weapon no kit holds, in the chosen kit's slot 7; armour the chosen kit does not wear) keeps the chosen kit's **id** with a revision of its own (`0x80000000 | n`). So: the window's start asks for the scratch (a new revision: a query, the copy after the shown one, +4 = the chosen kit's id); a close before that player arrives asks for the account's chosen kit, which is the shown copy's id and revision with +4 equal: the early return, nothing waits; the scratch's player arrives, is shown, and nothing makes the account's again (on_player_ready re-calls setup_profile only when +D2C8h is set, 0x285099). A weapon in another kit was not hit (+4 is that kit's id, so the close waited, as the original does for another kit). In the stock game a kit id comes back with an older revision while a newer one is being made only by such a scratch.
- **On live too.** Revisions 28 and 29 (tags `026g-rev28`, `026g-rev29`) hold the same patch 32, stash, 45 and 48 code as main (no change to those files since): the same race.
- **The fix** (patch 48's code, which already handles setup_profile while a player is being made, `again`): `early`, a seventh entry (+1Eh), at 0x284B7C `cmp byte [ebx+0D2C8h],0` (7 bytes, the early return's last test; `call 0xA42C01E` + 2 nops; only the `jz` after it reads the flags): ZF as the original's for a squad mate's character; for the lobby's own (lobby menu+694h) also only while no player is being made (+D2C4h −1). The close then goes on: `again` (the player being made is the scratch's revision, not the asked one) lets the original wait (the profile into the copy after the one being made, +D2C8h 1); the scratch's player arrives, on_player_ready's own re-call (0x2850C5) queries the account's, and the character holds the chosen kit's weapon (the scratch's player shows for the time one player takes to make). A call for what is being made still returns at `again`; once nothing is being made the early return is the original's. No base relocation under the site, nothing aims inside it (selftest check 48). Smallest: the game has no cancel of a query that shows something else after it (+D2C9h, set by 0x284AA0 and by the lobby menu letting its three characters' players go at 0x21D100.., comes with the shown player let go, and on_player_ready then shows nothing).
- **Checked:** `check_upgrade_preview_026g.py` (Unicorn, the game's own setup_profile, profile copy, the movie's start and exit handlers 0x29A870/0x29A890 with the camera's setter and patch 45's camera, and on_player_ready 0x284F20 with its players' virtual calls stubbed): a rifle only in the stash with the chosen kit's weapon 2 the SVD (the owner's case): start, close before the player arrives, the window's player arrives, the account's is queried by on_player_ready, then arrives: the character holds the SVD; with 0x284B7C the original's bytes the same run ends with the stash rifle in the hands (the report); the same for armour the chosen kit does not wear; `early` itself for both characters, waiting or not, a player being made or not (the flag, every register). The other weapon checks pass; the self-test passes.
- **Build** (local test, `--revision=30`): `survarium_skhid.esc-r30.exe` sha256 `c74062480cac6c06b9f8509ce24354b1d265a7c08a4342a890c95e0938451e5f` (12 934 776 bytes); against main's build with the same revision it differs in the PE checksum, `.srpw`'s virtual size, the site (7 bytes) and patch 48's code (+1Eh on). **Not run in a game.**

**Round 5** (2026-10-23, after the owner's game run of round 4 (#313: "it works"): the camera waited about 200 ms at a window's start, for the window's player, before it flew to the bench; asked whether the flight should start at once and the weapon appear above the bench when its player is ready (round 2's "or happen at the same time"), the owner: "yes, let's"). PROVEN in the code, emulated:

- **No wait.** The start no longer sets HOLD; the tick's hold block (the steps' speeds 0 until READY or 2 s, then the setter's speeds computed again) is gone, so the camera flies from the first tick (round 5b below: with eased speeds). `left` no longer tests HOLD: with the table on, a left-button drag off the movie turns the weapon, as before at the bench. State +2Ch and +30h (HOLD, the time held) are free (round 5b uses them); the interface (+48h, +50h) is where it was.
- **Nothing in the wrong place.** Before, the table's player's held item stayed in the hand while the character made the window's player (the camera at the character, holding). Now the camera leaves at once, so the held item of the player being replaced is drawn with the decal pose's transform (`matrix` returns to 0x247794: translate(0, -10, 0), 10 m under the floor, as the stock decal editor puts the weapon away) until the new player is made; its first draw then is at the bench (READY). A refresh after the bench showed a weapon keeps the current one there, as round 3. A weapon its kit already shows needs no new player: at the bench from the first draw.
- **What stays:** the close and the flight back, the drag and the left-button rules, the windows over windows, patch 48's preview and round 4's quick close (`check_upgrade_preview_026g.py`'s quick-Esc cases run patch 45's camera through the movie's handlers and pass).
- **Checked:** `check_weapon_table_026g.py` 40 checks (as is and rebased): at the start the targets are the bench's and the steps' speeds the setter's, and the point, yaw, pitch, height and distance move at the first tick with READY 0; the point at the bench within 1 cm; while a player is being made before READY the held item takes the decal pose's way (registers kept), and the first draw after it is made puts it at the bench (READY 1); the left button with the table on. `check_weapon_decals_026g.py` (a ray before READY misses; the matrix entry now returns to the decal pose's way) and the other weapon checks pass; the self-test passes. 1 742 bytes (to `.srpw`+ECEh).
- **Build** (local test, on #313, `--revision=30`): `survarium_skhid.camnow-r30.exe` sha256 `24735c9a873bd6ea0674ba71d71cd0b27ea2853a01823890a281b699de137a35` (12 934 776 bytes); against round 4's `esc-r30` it differs in the PE checksum and patch 45's code alone. **Not run in a game.**

**Round 5b** (2026-10-23, the owner on round 5's build: "the camera jumps a bit at the end of the transition", and "i guess it is transition from camera move to the scene"). PROVEN, emulated tick by tick (`check_weapon_table_026g.py`'s Table: the window's start through the movie's handler, the camera's whole tick 0x283EF0, READY at the 12th tick, the eye and view from the matrix the tick gives the menu):

- **The cause.** The flight had two motions. The point, yaw and pitch (this patch's) moved 5·dt of the way left each tick (an ease-out), and were snapped to their targets once all were within 0.001. The side angle, height and distance moved by the camera's own steps (0x283F62 height, 0x28412D side, 0x284222 distance) at the setter's constant speeds (|change|·1.111 a second, 0x2845C0), which reach their targets in 0.9 s and stop dead. Per 16 ms tick, the eye's and the view's move (|Δeye| + 1.2·|Δforward|) went 0.027 → 0.011 → 0.006 at 0.88 s (the distance's 0.84 m/s and the side angle's 23°/s stopping in one tick, the point still gliding). Then at 1.6 s it went 0.18 mm → 2.0 mm, the snap of the point, yaw and pitch, after creeping. No camera field changes at READY (nothing reads it there, nothing calls the setter again: its only callers are 0x265E73 and 0x265F44), and no dt is computed from the start. The hold had hidden none of this: it was there before too, just later.
- **The fix** (`weapon_table_026g.asm`, 1 994 bytes, to `.srpw`+FCAh):
  - **All seven ease out together.** While a flight eases (`camera` sets EASE +2Ch and its time +30h), the tick sets the camera's three steps' speeds to 5·|target − now| each tick, so they ease out with the point, yaw and pitch. EASE ends once those steps are within 0.001 (where they stop, 0x283FA0, 0x284253) and the point, yaw and pitch are there, or after 4 s.
  - **The point, yaw and pitch land exactly, with no snap.** Each step is 5·dt of the way plus 0.01·dt (FLOOR, m or rad a second). The step that would pass the target lands on it, so the last moves are 0.15 mm and the "there" test is within 1e-6.
  - **The bench and the wheel are unchanged.** At the bench (EASE over) the camera's steps keep their speeds (the wheel sets its own, 0x28409E). The close flies back the same way and ends exactly at the origin's point and the kept yaw and pitch.
- **Residual:** the camera's own steps stop within 0.001 of their targets (the side angle 0.369 of 0.37, the distance 1.201 of 1.2), as the stock camera's do. The first tick is the flight's fastest (0.45 there, 0.74 back, an ease-out).
- **Checked:** `check_weapon_table_026g.py` 42 checks (as is and rebased):
  - the new flight case: there (READY mid-flight) and back, every tick's move is at most 1.01× the tick before (+0.2 mm) and at least 3/4 of it while above 2 mm; the last move is under 0.5 mm, and the easing is over at the bench;
  - the start's speeds are 5× the way left;
  - the bench within the steps' 0.001;
  - run against round 5's bytes, the same measure fails at 0.88 s (two ticks) and at 1.6 s (the snap).

  The other weapon checks and the self-test pass.
- **Build** (local test, `--revision=30`): `survarium_skhid.camnow-r30.exe` sha256 `5d4e83b863cbf48c2b671869ec77d859719afba30bcbeb8100bd477cdbf5de44` (12 934 776 bytes; round 5's was `24735c9a…7a35`). **Not run in a game.**

**Round 5c** (2026-10-23, the owner on round 5b: "still the same problem", "same jump", "it is camera transition jump", "happens for every weapon"). PROVEN in the game's own log, then emulated.

- **The debug build.** A local debug exe (branch `debug/camlog`, not for release) logged the camera each frame for 3 s after a window's start or close (`srp camlog` lines). The owner's run (01:35:10):
  - frames 1–25 are the smooth flight, the distance's current value coming down 1.96 → 1.34 toward 1.2;
  - the window's player is made between frames 25 and 26 ("made in 334 ms"; the player pointer changes);
  - on frame 26 the current distance is **0.60**, the floor patch 32 gives the tick's last clamp, and the eye moves **0.80 m** in one frame: the jump;
  - from frame 38 the distance creeps back, but only to **1.0924** of 1.2, and stays there.
  - On the close (01:35:20) the second frame is cut to 0.60 again, and the cut stops once the camera has left the bench.
- **The cause.** The tick casts a collision ray from its point back toward the eye (0x284309 → 0x2844D0, through the lobby's collision scene at menu+3104h). At a hit it overwrites the current distance (+C4h) with the hit's, and 0x284316 clamps that to the least (0.6). The Unicorn checks stub that ray, so they never saw it.
- **What the ray hits.** Not identified by its object; what is known:
  - it appears in the ray's way the frame the window's player is made and goes when that player is replaced;
  - its hit points while the camera rests lie about 0.1 m in front of the bench's eye (the eye at (3.19, 1.57, 3.05) where (3.09, 1.60, 3.05) is meant);
  - so it is something the window's player brings near the bench, not the room;
  - no frame before that player had a hit.
- **Why only now.** With round 2's hold the camera flew only after READY, so it came onto the bench with that object already there. The cut grew smoothly as it approached, and nobody noticed a 1.09 instead of 1.2. Flying at once (round 5), the object appears mid-flight, already within reach of the ray: the cut is one frame.
- **The fix** (`weapon_table_026g.asm`, 1 870 bytes, to `.srpw`+F4Eh; a sixth entry `ray`, +19h):
  - **No ray while the camera is the table's.** 0x284309's `call 2844D0h` is `call ray`, which returns at once (`ret 4`, as the ray) while FLY is set: flying there, at the bench, flying back. The bench's view is made with nothing between its eye and the bench. Every other time it jumps to the game's ray. Declared CALLEE in `INSTALLS`.
  - **The steps are moved by the flight itself.** While a flight eases, the flight moves the camera's own side angle, height and distance the way it moves the point, yaw and pitch: 5·dt of the way plus 0.01·dt, landing exactly. The three steps' speeds are 0 meanwhile, as round 2's hold had them. So all seven end together and the bench's distance is exactly 1.2 (round 5b's per-tick speeds left them within the steps' 0.001).
  - **Simpler code.** One routine (`glide`) for both tables. No snap threshold, no time cap.
- **Checked:**
  - **`check_weapon_table_026g.py`: 44 checks (as is and rebased).**
    - New case: the ray stub reports a hit at 0.6 from READY on. No ray is cast while the camera is the table's, the flight is as smooth, and it rests at exactly 1.2, 1.3 and 0.37 with the eye 1.2 m from the bench.
    - Once the stock camera is back, its ray is cast and cuts the distance as the original's.
    - Round 5b's bytes under the same hit: an eye move of 0.77 m in one frame (the owner's log: 0.80 m) and a rest at 0.6.
    - The flight case: speeds 0 meanwhile.
  - The self-test, check 45, has the new site.
  - The other weapon checks pass.
- **Build** (local test, `--revision=30`): `survarium_skhid.camnow-r30.exe` sha256 `ef9b3a2dd438c5677766f77338c5f3bb4396089e4a31e5a0b59a0fd9603b99a0` (12 934 776 bytes). **Not run in a game.**

**Round 5d** (2026-10-23, the owner on 5c: "yes, it is smooth", then "the weapon is a bit too far, and is a bit off center to the right", "people go into that menu to interact with a weapon, so it should be front and center (also it seems we are centered from left to inventory, while there is still appearance tab)", "one problem is with fov", "i was on high fov (100) and that's why it was far too", "maybe we should not have fov affect weapon preview in lobby under bench?", "just like we did with scopes"). PROVEN in the code and the movie's source, emulated:

- **The measured point.** The owner's screenshot (5c, uro_fov 100, 1280 x 720): the PPSh's middle at x ≈ 520, about 230 px long. The camera then looked at BENCH from 1.2 m with the stock side angle 0.37, which turns the view (rotY of the matrix): BENCH sits 20.5 degrees off the view's axis, to the left. At a vertical 100 degrees (patch 22: the lobby camera follows uro_fov, `fov_projection` on lobby_camera's vtable slot 0, its zoom at camera+94h) that projects to x = 640 − 640 tan 20.5° / (tan 50° · 16/9) = 527, and a 0.91 m model to 233 px. The maths agree with the picture. The appearance window's left edge is at 692 and the inventory at 820, so "to the right" is relative to the part left of the appearance window (centre ≈ 346), not the screen.
- **The field of view, as a scope's.** A full scope's view is the original's whatever uro_fov because patch 22's angle `65 z + (uro_fov − 65) max(0, (z − 1/4) / (3/4))` drops the setting's term there. The bench uses the same projection and the same zoom field: `camera` sets TARGET_ZOOM (state +4Ch) to the z with that angle = 65, z = (uro_fov + 130) / (4 uro_fov − 65): 1.333 at 50, 1 at 65, 0.687 at 100. The flight glides camera+94h there with the rest (the field of view eases over the flight), and the close glides it back to 1, landing exactly: the player's field of view again. No second projection path. At uro_fov 65 nothing changes.
- **Centre and size, once, at the original's 65 degrees.**
  - **The free part's centre.** The lobby movie lays itself out on 1920 x 1080, scaled by the width below an aspect of 1.85 and by the height above (`LobbyMenu.onStageResize`). The inventory is right-aligned (`layoutData` −112, 580 wide), and the upgrade window's panel is 190 left of it (`UpgradeWindow` `container.x = inventory_list.x − x − 190`). So the free part ends 882 units from the right edge, and its middle is fx = 1/2 − 441 / (1080 a') of the width (a' the aspect from 1.85 on, else 16:9): 0.270 at 16:9 and 16:10, 0.329 at 21:9.
  - **Centring.** The side angle is now 0 (`camera` passes 0 to the setter). The camera looks at a point k = (1 − 2 fx) d T along its right of BENCH (TARGET_Z = 3.05 − k), T = tan(65/2) · a. The weapon's middle (drawn at BENCH) lands at fx across and at the middle in height.
  - **Distance.** An end at r = L/2 from the middle stays 2% in from the left edge at any spin while d ≥ L sqrt(1/T² + 0.96²) / (4 (fx − 0.02)), and that is d, at least 0.3 m. L is the window's weapon's render box along its length (`middle` measures it once; a default box counts as 1 m). Until the weapon is drawn the view is a 1 m weapon's; the frame it is, `tick` frames it for its own length and the flight eases there (EASE again).
  - **Patch 32's NEAR_MIN** (its least distance while a weapon's window is open) is 0.3, was 0.6, so a pistol can come that near.
- **What it gives** (check_weapon_table_026g.py, the same at uro_fov 50, 65 and 100), of the free part's width at rest:

  | screen | AK-12 (0.94 m) | SVD (1.22 m) | PM (0.16 m) |
  |---|---|---|---|
  | 16:9 | 63% at 1.22 m | 63% at 1.59 m | 43% at 0.30 m |
  | 16:10 | 66% at 1.29 m | 66% at 1.67 m | 48% at 0.30 m |
  | 21:9 | 52% at 0.90 m | 52% at 1.17 m | 26% at 0.30 m |
  | 32:9 | 30% at 0.90 m | 30% at 1.17 m | 15% at 0.30 m |

  The rifles are below the asked 70% because their ends must stay on the screen at any spin: a turned rifle's near end swings left toward the screen's edge (the middle sits at 0.27 of the width).
- **The review's two fixes** (5d's review, 2026-10-23):
  - **A window over a weapon's window kept the first weapon's distance.** `camera` reset LENGTH but the bench kept the old weapon (READY) through the ~0.3 s rebuild. `middle` measured that old weapon, and the new one was never measured: a pistol over the SVD stayed at 1.59 m, and a rifle over a pistol at 0.3 m with its ends off the screen. Now `middle` measures only when the character makes no player (+D2C4h −1, +D2C8h 0). Patch 32's start calls setup_profile at once, which sets them when a new player is to be made. So the old weapon drawn through the rebuild is not measured, and the window's weapon is measured on its first frame.
  - **Ultra-wide screens put the tilted ends off the top and bottom.** frame_view took only the width's distance, so at 32:9 (3840 x 1080, 5120 x 1440), with the tilt ±1.2 over a full spin, the AK-12's and the SVD's ends went from −0.24 to 1.09 of the height. Now d is also at least TILT_ROOM · L = 0.962 L: the ends stay 2% in from the top and the bottom at any spin and tilt at the original's 65 degrees (the pitch's −0.25 included, emulated). That binds beyond 16:10. At 21:9 the tilted ends had come within 0.8% of the edge, so 21:9 moves a little further too (0.88 → 0.90 m for the AK-12); 16:9 and 16:10 are unchanged.
- **Room.** The code grew to 2 230 bytes (2 266 with the review's fixes) and moved from `.srpw`+800h to +6B0h (the stash ends at +6A5h), so patch 32's two `jmp CAMERA` are reassembled for 0xA42A6B0.
- **Checked:**
  - **`check_weapon_table_026g.py` 48 checks (as is and rebased).** For 1280 x 720, 1920 x 1200, 3440 x 1440, 3840 x 1080 and 5120 x 1440 (viewport set), uro_fov 50, 65 and 100, and the AK-12, an SVD box and the PM:
    - the zoom gives 65 degrees;
    - the middle projects to fx and the height's middle within 0.0002;
    - the distance is the formula's for the measured length;
    - over a full spin at tilts 0 and ±1.2 the ends stay within the 2% margin across and up and down (and in front of the near plane);
    - the results do not depend on uro_fov;
    - after the close the zoom is exactly 1.
  - **A pistol's window over the SVD's**, the SVD drawn at the bench through the rebuild: the length is not measured then, and the pistol is framed for itself (1.59 m, then 0.30 m).
  - The other cases now have their targets from frame() (the side angle 0, every value landing exactly).
  - `check_weapon_preview_026g.py` (the side angle 0, the distance the 1 m weapon's, NEAR_MIN 0.3).
  - The self-test and the other weapon checks pass.
- **Build** (local test, `--revision=30`): `survarium_skhid.camnow-r30.exe` sha256 `4eb7c0dfc13a0fb27212863282755974fd1f99137f12b08355247110a0fb935b` (12 934 776 bytes; with the review's fixes). **Not run in a game.**

**Round 5e** (2026-10-23, the owner on 4c45c7a7 at 2560 x 1440: "a bit too much to the left", and "when scrolling the wheel to move the camera closer, it is not focused on the center of the weapon"). PROVEN in the code and the movie's layout, emulated:

- **Where it sat.** In the owner's screenshot the Mosin spans 0.115..0.445 of the width (its middle 0.28; the model's middle, drawn at BENCH, at 5d's 0.270). The Squad strip ends at 0.046 and the Attachments window begins at 0.54, so the part a player sees free is 0.046..0.54 and 0.27 read as left-heavy.
- **The new place.** The weapon's middle goes FRAME_SHIFT = 365 lobby-movie units left of the screen's middle: fx = 1/2 − 365 / (1080 a'). That is 0.310 at 16:9 and 16:10, 0.359 at 21:9 and 0.405 at 32:9. The free part's own middle, between the Squad strip's right edge (88 units, left-aligned) and the window's edge, is 397 units left; the 32 units more to the right are the owner's "a little more to the right". FRAME_SHIFT is the one constant to retune (`weapon_table_026g.asm`, `frame_shift`).
- **Clear of the window too.** frame_view takes the largest of three distances:
  - **the screen's left edge:** d ≥ L sqrt(1/T² + (1 − 2m)²) / (4 (1/2 − s − m));
  - **the upgrade window's left edge:** d ≥ L sqrt(1/T² + (1 − 2m − 2p)²) / (4 (1/2 − p − m + s)), with p = 882 / (1080 a');
  - **the height's:** 0.962 L, as in 5d.

  With the middle at 0.31 the left edge binds at 16:9 and 16:10, the height beyond.
- **The wheel zooms into the weapon.** 5d looked at a point beside the bench, so the stock wheel (the distance along the view, the point kept) slid the weapon across the screen.
  - **Looking at the weapon.** The camera now looks at BENCH, the weapon's middle, and its side angle turns the view so that the middle is at fx: σ = atan(t cos P) + asin(t sin²P / (cos P sqrt(1 + t² cos²P))), with t = 2 s T and P = −0.25, the view's pitch. The asin's argument is below 0.03 and is taken as the angle (5e-6 rad).
  - **Why the middle stays put.** The view's direction no longer depends on the distance, so the middle stays where it is on the screen at any distance. The distance becomes d sqrt(1 + t²): the middle is on the eye's line, not beside it.
  - **Limits.** The wheel goes from NEAR_MIN (0.3) to the larger of 1.25 times the framed distance and the framed distance plus 0.5 m (a pistol framed at 0.3 m goes out to 0.8 m). `ray` clamps the target while the table is on, after the tick's wheel and step, and the distance itself only once the flight's easing is over. LENGTH holds the weapon's length negated until it is framed, then that farthest distance.
  - **The close.** It flies back from wherever the wheel left the camera.
- **The vertical.** The side angle turns the pitched view about the vertical, so the middle sits about 2% of the height below the middle (accepted; the owner found the height right).
- **Room.** frame_view, the camera and the tick read their constants from a register (ebx or ebp, FC), and MIDDLES packs its x and y into bytes (6 bytes a weapon, all within 4 cm of the axis). The code is 2 378 bytes, ending at `.srpw`+FFAh of the page's 1000h.
- **Checked:**
  - **`check_weapon_table_026g.py` 50 checks (as is and rebased).** The bench's view at uro_fov 50/65/100 and 16:9, 16:10, 21:9, 32:9, for the AK-12, an SVD box and the PM:
    - the middle within 0.0001 of fx;
    - the distance and side angle frame()'s;
    - over a full spin at tilts 0 and ±1.2 the ends 2% clear of the screen's left edge, the window's left edge, the top and the bottom.
  - **The wheel at the bench:** in to 0.30 m, out to 1.25 of the framed distance and in again; the middle's projection moves at most 3e-7. The close then glides back to the stock camera, the zoom 1 and the yaw and pitch kept.
  - The other cases as before (with the side angle frame()'s). `check_weapon_preview_026g.py` (the side angle at the start), the other weapon checks and the self-test pass.
- **At rest**, of the part between the Squad strip and the window:

  | screen | AK-12 | SVD | PM |
  |---|---|---|---|
  | 16:9 | 89% at 1.15 m | 89% at 1.50 m | 56% at 0.30 m |
  | 16:10 | 92% at 1.19 m | 92% at 1.55 m | 60% at 0.30 m |
  | 21:9 | 62% at 0.98 m | 62% at 1.28 m | 33% at 0.30 m |
  | 32:9 | 35% at 0.98 m | 35% at 1.28 m | 19% at 0.30 m |

  The spin margin (2% of the width) sets these; a larger FRAME_MARGIN gives a smaller resting weapon.
- **The review's fix** (5e's review, 2026-10-23). `ray` clamped the current distance as well as its target to the wheel's farthest from the tick the weapon was framed, while the flight's glide was still bringing the distance in. A pistol framed on a settled view went 1.22 → 0.375 m in one frame (85 cm), a pistol over a rifle 1.27 → 0.375, a weapon drawn early in the flight 1.75 → 0.375. Now `ray` clamps the distance itself only once EASE is 0; while the flight eases, the glide brings it there. The farthest is now max(1.25 d, d + 0.5 m), set when framed (a pistol at 0.3 m could only reach 0.375 m). Checked with weapons drawn, not READY poked (`check_weapon_table_026g.py` 52 checks): a pistol and a rifle drawn at the flight's third frame, a pistol drawn after it settled, a pistol's window over a rifle's, and the wheel scrolled out before the framing. Every frame's distance step is within the glide's own (5 dt of the way left plus 0.01 dt) or the wheel's: 7.4 cm at most for the settled pistol, where 5e's bytes snap 85 cm. 2 382 bytes, to +FFEh.
- **Build** (local test, `--revision=30`): `survarium_skhid.camnow-r30.exe` sha256 `bbec605718fd1ffec45a2bf47132d581428dcda10de2d5021b46a1b55d935364`. **Not run in a game.**

**Round 6** (2026-10-29, the lobby scenes: players choose the scene behind the lobby menu, patch 81 and `lobby-scenes.md`; each scene has its own table). PROVEN in the code, emulated:

- **The spot is the scene's data.** BENCH (4.25, 1.30, 3.05) and VIEW_YAW (−π/2) were constants of the code, right for the classic lobby alone. Now `camera`, when patch 32's mode 1 turns the table on, reads them from the lobby's project: the lobby menu (the camera's +88h), its project (+114h, set by on_render_scenes_ready at 0x220E01), its config `[[project+17Ch]+108h]`, as the engine reads `camera/position` at 0x221975..0x2219A1; there `srp_lobby` (a named table), its `weapon` (a float3: its value's +0 points to the three floats) and `weapon_view` (a float, or an int; radians). Each key is asked with has_key (0xF6C00) before child (0xF6B10), which has no end check; each value's type (+14h) is checked. The classic lobby's values come from the content edit `lobby-scenes-1.json` (the old constants).
- **No spot, no table.** No project, no `srp_lobby`, no `weapon` or `weapon_view`, or a value of another type: the window is treated as an armour's. The table stays off, the stock setter takes patch 32's values, and the weapon stays in the character's hands. Nothing is read out of bounds and nothing is shown at a made-up place.
- **The turn.** A scene's table may stand along any wall. The bench's transform is the classic's turned about the vertical by R = weapon_view + π/2: rows rotY(spin) · rotZ(tilt) · rotY(R), with rotY in the spin's convention (rows (cos, 0, sin), (0, 1, 0), (−sin, 0, cos)). The camera then looks along (−sin view, 0, cos view), and the weapon lies across that view, level, tilting about its own length. R is 0 in the classic (−π/2 and π/2 are both float32 1.5707964, so their sum is exactly 0), and then the product is skipped: the classic's transform is bit for bit what round 5e drew. The camera's targets are the spot's x and z, its height (the setter's xmm0) is the spot's y, and its yaw is the nearest turn of weapon_view.
- **The state:** 0xBC bytes (A0h before). +A0h SPOT (x, y, z, 1), +B0h VIEW, +B4h/+B8h cos R and sin R. They are written only when all the keys are found, before TABLE is set, so they are valid whenever TABLE is 1. Patch 47's state (the left button's press) moves from +FA0h to +FC0h of the page.
- **Room.** The code is 2 779 bytes (2 382 before: `spot`, `find`, `turn`, the three keys and π/2), past the end of `.srpw`'s first page. Patch 47's code moves from `.srpw`+1000h to +1200h (0xA42B200; patch 44's `-DDECALS` with it); it still ends before the upgrade preview's page (+2000h). Patch 45's own address and entries are unchanged (patch 32's `-DCAMERA` is the same).
- **Checked:** `check_weapon_table_026g.py` 56 checks (28 as is and 28 rebased). Its lobby menu now has a project and a real binary config, laid out in emulated memory as the engine keeps one (24-byte records, offsets as pointers), holding the classic's `srp_lobby`; check_weapon_preview's lobby has the same, and its camera's +88h is its menu. Every earlier case passes unchanged with it. New:
  - **another lobby's spot:** four spots seen at 0, π, 3 (an int) and 0.7. The camera's point lands exactly on the spot, its yaw is the nearest turn of the view, and the eye is at the bench's distance along the view's forward. The weapon's middle is drawn at the spot with rows rotY(spin) rotZ(tilt) rotY(R), orthonormal; unspun, its length is level and across the view.
  - **no spot:** eight refusals (no project, no srp_lobby, srp_lobby not a table, no weapon, no weapon_view, a float or a float2 weapon, a text weapon_view). In each there is no flight (the point stays at the origin, the yaw and zoom as they were), the held item is drawn with the hand's transform, and the state's spot is untouched.
  - `check_weapon_decals_026g.py`, `check_weapon_preview_026g.py` (40), `check_upgrade_preview_026g.py`, `check_weapon_camo_026g.py` and the self-test's checks 44, 45 and 47 pass. Check 45 adds the engine's read of the project's config and the two config functions as the code's only calls outside itself.
- **Not run in a game.**

**Round 7** (2026-10-30, the lobby audit: the owner, of the new lobbies, "camera movement for weapon upgrade table"; `lobby-scenes.md`, "The lobby camera"). The flight is the Rust patch `weapon_flight` (`rust/patches/src/weapon_flight.rs`, one lohook, `lobby_camera.view` 0x2840F2); patch 45's NASM keeps the weapon at the bench. PROVEN in the code, emulated with the game's tick:

- **What was wrong.** The flight (rounds 5..6) glided the point, the yaw, the pitch and the distance 5·dt of the way left a tick, with no collision ray (round 5c): an ease-out from full speed that landed after about 1.5 s. Back, it glided the distance to the wheel's *target* (up to 4.6 m), out through the walls of a small room, and the first stock tick's ray snapped it back: up to 2.6 m in the classic (through the floor, a pitch of 0.6), 3.1 m in the camp and the bunker (the static audit, 72 starting poses a lobby). There, the eye's path crossed a wall or a prop in 5..27 of them.
- **The flight now.** One enum, `Flight` (stock, to the bench, at the bench, home, landed), one transition function `Flight::step` over two events (a request, a tick):
  - the eye moves on a straight line from where it is to where it goes, the yaw (its nearest turn), the pitch, the distance, the side angle and patch 22's zoom with it, by one smoothstep over 0.45 s (`DURATION`): no cut, no start or stop at full speed; the point is where that view looks from that eye. Where the line comes within 0.9 m (across the floor) of a character's spot (the own at the origin, the squad's at (+-1, 0, 0.5)) the eye rises smoothly over the head, to 2.25 m (`lift`, none at either end): the camp's spot is behind the character and the first game capture of this round flew straight through it. Both ends' eyes are in the room; a straight line between them crosses nothing where nothing stands between them (the audit: from the poses whose eye is clear, the line back crossed a surface in 4..21 of 144 starts where the glide's path did in 4..67);
  - back, it goes to where the stock camera will be: the origin's point and the yaw and pitch kept, the distance its wheel's target cut by the camera's own ray there (`engine_lobby_camera_ray`, 0x2844D0, cast once at the request) and clamped to 1.5..4.6 as the tick's last clamp does; it lands there, holds one tick more with no ray (`Landed`: patch 32's min_final sees the distance at the stock's least and gives 1.5 back), then gives the camera its steps again (speeds 1, 1, 3): the stock ray then cuts it where the flight put it, no snap;
  - at the bench the distance follows its target (the weapon's framing, the wheel) by patch 45's glide (5·dt of the way and 0.01·dt).
- **The interface** (patch 45's state, `fields_026g.tsv` `skhid::weapon_table` at its STATE, `.srpd`+F00h, now an `::image` row: the image range takes `.srpd`): the NASM writes TABLE, the targets (TARGET_X/Z/YAW/PITCH/ZOOM) and REQUEST (+2Ch, until round 6 EASE: +1 at each `camera` request, the table on, again or off); the flight writes FLIGHT (+4, until round 6 FLY: 0 the stock camera, 1 moving, 2 resting), which the NASM's `camera` (the yaw and pitch kept only from the stock camera), `tick` (the drag and the framing only with the table on) and `ray` (no ray while not 0; the wheel's farthest on the target) read. The NASM's glide, its tables and constants are gone (2 515 bytes, 2 779 before); its `ray` no longer clamps the distance itself (the flight's glide follows the clamped target: the review of 5e's snap cannot come back).
- **Checked:** `cargo test` (`weapon_flight/tests.rs`: the straight line, eased at both ends and exactly there; back exactly at the stock pose, a tick held, then released; a request mid-flight from where the camera is; the bench's distance by the glide, a framing mid-flight without a jump; the home goal's ray and clamp; every sequence of seven events of four kinds finite, `Leave` only from the stock camera); `check_weapon_table_026g.py` 29 checks, as is only (the flight is the arena's, linked at its addresses: the exe is never rebased): the round 6 cases with the new timing (the bench within 1 cm after 0.43 s, exactly at 0.45; back in 30 ticks of 16 ms), the eased moves there and back, the ray's hit at 0.6 (no ray but the flight's one at the close), the wheel and the framing glides, and new: **the close in a room** (the wheel at 4.6, a wall 2.2 m behind the point: the flight back lands 2.2 m from the point, and no tick after the landing moves the eye). Selftest check 45 (round 7's code to its data) and the new `test_weapon_flight` (the site's bytes, the frame's time at ESP+10h, the interface row at patch 45's STATE).
- **The captures' camera sweep** (`camera_sweep.rs`, the site's chain after the flight): a diagnostics build (`--ragdoll-trace`) with `srp_camera_sweep.txt` in the user data folder puts the camera at a script's poses (`hold yaw pitch distance` a line), each start a line of `srp_camera_sweep.csv`; never a release's (the switch off in every build, as patch 76's). A line `empty` (2026-10-31, the lobby window's pictures) has the lobby's three characters (the menu's +694h, +698h, +69Ch) drop their players with the game's own release_player 0x284AA0 (ESI the character, a byte at ESP+4, `ret 4`: the player's vtable+24h(1) and +28h, the reference released, +D2B8h 0; the byte 1 sets +D2C9h, so on_player_ready lets a player being made go too, 0x284F90), so nobody is drawn; the camera and the light are the scene's as ever.
- **Not run in a game** with input (the drag and the window's open by the movie): the flight's game captures are the sweep's poses.

**Round 8** (2026-10-31, the owner's test of #778: "in room camera does a jump when going to a table, most likely because it hits a character"). Round 7's eye rose over a character in a bump, `(2.25 - y) * near^2 * min(1, 6 s (1 - s))` with `near` from the eye's distance to the character across the floor: where the line passes the character (the Room's, 0.2 m off), that bump went up to 0.8 m and back within about a tenth of a second at the flight's fastest, the eye's vertical speed changing by 0.3 m a frame (at 60 frames a second): the jump. Not the ray (patch 45 casts none while the camera flies) nor the 1.5 m clamp (the flight sets the distance). Now `weapon_flight::arc_height`: one arc over the whole flight, `height * 4 s (1 - s)`, its height the least that still takes the eye over every character the line passes (the bump's rise at the line's nearest point, divided by the arc's share there, at least a quarter), capped so the arc's top stays under 2.5 m: 0.03 m a frame at most. PROVEN in the code; `weapon_flight` tests: the four lobbies' spots, twelve starts round the orbit, there and back, every tick's change of velocity within the smoothstep's own and 3.5 cm, over the heads on the way. A diagnostics build (`--ragdoll-trace`) writes every pose the flight gives the camera to `srp_weapon_flight.csv` (the tick, the eye, the point, yaw, pitch, distance, the state). Game captures: lobby-scenes.md.


### 3.43 On the death screen a drag turns the camera; the wheel does nothing (written 2026-10-21, README patch 46, the next release's revision; the rules: `death-camera.md`) — PROVEN in the code, the mouse moves and the view's update run with Unicorn; the first build run in a game

The owner: "when player dies they can still move camera around, with holding a mouse button? Scroll shouldn't work though".

- **The camera after a death** (PROVEN). `player::on_player_death` (0x1F28E0: remove_alive 0x2D99C0, +33Eh/+33Dh, the effects, the actions queue) sets no mode of the player's input handler. The handler's mode (+358h) is written by its constructor (0x23FDBD) and the game world's switches alone: `switch_to_warmup_camera` 0x1F8190 (3), `switch_to_player_camera` 0x1F8200 (0 for 1, 2 for 0), `switch_to_free_fly_camera` 0x1F8270 (1) and 0x1F8360 (4, `switch_to_spectator_camera`, called by the network clients' `spectate_next_player` 0x242D50 and `spectate_previous_player` 0x242F00, vtable+64h/+68h). The calls with 0 (third person) are base_local_network_client's and replay_network_client's (vtables 0xA074BC, 0x9FF344, +80h..+8Ch: 0x26DEB0, 0x26DF70, 0x26E010, 0x26E0D0). So a death in play leaves mode 0. `player::update_camera` (0x1F3480, from `player::mt_draw` 0x247847, ebx = the player) gives modes 0 and 4 the eyes' transform (player+44Ch) and the others the body's (+40Ch) raised by 1.4 × its up; then `update_inverted_view` (0x2422B0: the handler and the transform on the stack, `ret 8`) copies the transform to the view (+48h) in modes 0 and 4, and otherwise takes its third-person step (0x2422DE): the transform × a rotation about the world's up by the yaw (+34Ch; 0x15AE50, the product 0xEE700), × a rotation about the new right (0xEF370) by the pitch (+350h) (both shown by `check_death_camera_026g.py`'s geometry runs), the place moved by the distance (+354h) along −forward + 0.2 right; it reads nothing else of the handler and writes the view and +35Ch alone. The death camera is the corpse's eyes, first person.
- **The input after a death** (PROVEN). The hud shows the kits and the cursor when the local player turns dead (0x2383B0, `show_cursor` 0x23A930) until the respawn (8 s in every mode's options, `static_info.md`). The game world's input handler (priority 7) answers 1 for every mouse move while the cursor is shown (0x25D0E0, §3.29), so the player's handler (priority 10, 0x240200) gets no move and no wheel; in mode 0 it would add the wheel to +348h, which only the third-person and warmup steps use (0x242200). `game_world::tick` builds the local player's input from the handler (+338h, +33Ch) and sends it only while the player is alive (`cmp byte [eax+33Ch],0` / `jz` at 0x1F7883): a dead player sends no input.
- **The patch** (`DEATH_CAMERA_*` and `DEATH_VIEW_HOOK` in `patch_026g.py`; `death_camera_026g.asm`, 860 bytes, the section `.srpc` at 0xA429000, the page after the late join's state page; its turn, a yaw and a pitch, at the state page +E60h, after the FOV LOD scale's). The `.srp` page has no room left (61 and 60 bytes free between its pieces): a section of its own, as #225 and #244 add theirs (`add_code_section`, the same helper).
  - `WARMUP_LOOK_HOOK`'s jump goes to `death_look` (`.srpc`+0) instead of warmup_look. With the kits shown (game world+4DBh, hud+2DFh), the handler (game world+4D58h) in mode 0 and the local player (game world+9Ch → the game, +53ACh → the network client, +4) dead (+33Ch = 0; every pointer tested for null), a mouse button held is a drag as warmup_look's, with warmup_look's own state (+E20h: the moves of the left button, the pointer at the start) and its end (`drag_end`, warmup_limits+0): the lobby's buttons (52h) at once, the left one past 8 units; the pointer off the screen (game world vtable+30h, −128, −128) and back at the end (vtable+3Ch). A drag's move: the yaw −= x × s, the pitch −= y × s × h / w × 0.95492965 (h / w the render window's before patch 112; since it, section 3.70, 16:9's 0.5625 while "Lock vertical sensitivity" is ticked, and unticked the pitch −= y × the yaw's step at the vertical sensitivity, patch 112's entry mouse.death_pitch) (×−1 with the option mouse_invertion, 0x1F1D9D3), s = the option sensitivity (0xA74AEC) × 0.1 × π/180, the player's look's (0x24026C..0x240353); the yaw within ±70°, the pitch within 60° up and 40° down (`minss`/`maxss` with the limits: a not-a-number becomes the limit); answers 1. A move without a button (the wheel's too) ends a drag and goes on to warmup_look, which gives it to the original (mode 0): the cursor's. Every other move goes on to warmup_look as before (`jmp` 0xA425D40).
  - update_camera's `call 0x2422B0` at 0x1F364B (five bytes, no address under it, nothing aims inside) becomes `call death_view` (`.srpc`+200h). While the player (ebx) is dead, the handler in mode 0, the kits shown (handler+334h → the game world, +4DBh) and the turn not 0 (−0.0 counts as 0): it keeps the handler's +34Ch, +350h, +354h on the stack, writes the turn's yaw and pitch and a distance 0, runs the update's own start (`sub esp,0D4h` … `push edi`) on the identity (`.srpc`'s own) and jumps to its third-person step (0x2422DE), which writes the turn L to the view (+48h), then puts the three back; then each of L's three rows becomes x E.i + y E.j + z E.k (`shufps`/`mulps`/`addps`, E the eyes' transform) and the place E's. A live player: the turn is cleared, then the original update; any other case the original update.
- **The turn follows the head's pose** (the owner after the first game test, 2026-10-21: "sometimes you can see inside of models"; "still orbit around eyes but take a pose into consideration"). The first build ran the step on the eyes' transform itself: the yaw about the world's up, which with a rolled or lying head swung the look into the corpse. E (player+44Ch) is base_player's character head transform, every frame the head bone's matrix times the body's (0.10b `animation::calculated_head_matrix`, called by the active object, `weapon_core.cpp`, `empty_hands.cpp`; in 0.26g detect_usable_object's ray starts at its place +47Ch along its forward +46Ch, §3.23). L × E turns the look about the head's own up, then its turned right: in the head's frame the look is (−sin yaw cos pitch, sin pitch, cos yaw cos pitch) (`check_death_camera_026g.py`; the game's step turns a positive yaw left and a positive pitch up), so the limits hold a cone in front of the face whatever the pose, with no table of poses: 70° to either side, 60° up, 40° down (the chest's front is about 70° below the eyes' forward; to be tuned in the game). The head is not drawn: mt_draw (0x24781E..0x247841) gives the local player's `set_head_visibility` (0x1F37A0) 0 in modes 0 and 4 every frame, dead too (its models 0, 5, 6, 7 get 2, not 3), so the eyes do not see the face from inside and the eye point is not moved. An orbit was considered (the lobby camera's wall test, `lobby_camera::process_collision` 0x2844D0 with `bullet_physics_world::ray_test` 0x75E20, the physics world at player+350h) and dropped by the owner.
- **Nothing a match computes:** the handler's input is untouched (a drag's moves never reach it; a dead player's input is not sent anyway), the view is the camera's alone; the warmup fields are the warmup camera's, put back in the same call, and in mode 0 nothing else reads them (process_warmup_mode 0x242200 runs in mode 3 alone, or in mode 2 with Alt held). No row in `simulation_changes.tsv`; replays unchanged.
- **Builds:** without a server sha256 `d824139f7a9a07f99dcd4a6a9f36b05d3cb70ba112883d2d05661dd1b791cbe4`, with `--server=skhid.link:1234` `9bf3c262260a32eb9d7f6e46de2b330bf87f03fea9533592ca64ad58f2059c6b`, with `--revision=27` `f50a062bf26ea919103d2e0b3e5ab6fbe61f18ab15e3955eab89eb44dd7309e7` (12 908 152 bytes, the revision byte REVISION's). Against the build of `main` ecb9916 (`f02c1534…1d2c`) the first differs in the headers (the section count, SizeOfCode, SizeOfImage, the checksum, the certificate's offset, the tenth section entry), the two sites (file 0x1E2A4C..0x1E2A4F, 0x24C4E1..0x24C4E2) and the new section's 1 024 bytes before the certificate, which moved behind them (compared byte by byte).
- **Checked:** `selftest_026g.py` check 46 and check 15's layout (`.srpc` after `.srpd`, then `.srpw`: eleven sections), check 32 (the jump to death_look); `check_death_camera_026g.py` (Unicorn): 122 runs, eight broken builds fail. **Run in a game** (the first build, world-up turn, 2026-10-21): the drag worked, the look reached into the corpse at some poses. **Not run:** this build (the head-relative cone, its limits).

### 3.44 A weapon wears a decal, placed on it above the workbench (written 2026-10-21, README patch 47, the next release's revision; the rules: `weapon-camo.md`) — PROVEN in the code and the data, the bake, the editor's five sites and the start's index run with Unicorn (with patch 45's own transform); not run in a game

The owner's request (2026-10-21): "implement and allow put two decals on weapons" (before: "it should be nice if I could put a decal on the weapon too"); then the server gives a weapon one decal slot (0): the client keeps three upgrade records an item, and a scoped weapon holds its scope and camouflage besides (the owner, 2026-10-21: "let's remove one decal instead for now"); the code bakes up to two, as written (`weapon-camo.md`).

**How armour's decals work** (read 2026-10-21; PROVEN unless tagged):

- **The record and the config.** A decal is an upgrade record in slot 0 or 1 (items.md §2) whose u64 is the editor's value. The decal item's modification (`gameplay/items/upgrades/decals/char_decal_*.options`: modification 200101, type 3, path `data/decals`, value `[-1, {texture, "<low_param>", "<high_param>"}]`) appends an entry to the host config's `data/decals` (armour configs have an empty `data/decals`); the config merge puts the record's u64 halves, as integers, where the two texts were (0x3584E0: 0x35854C..0x3585D5, type 1, count 4); the merged config's name holds a CRC of the item's three records' u64s (0x2F14C0, `_%d`).
- **The u64** (pack 0x263B60, unpack 0x263D00; their round trip run with Unicorn): bits 0-9 yaw ((a + pi/2) * 162.97), 10-19 pitch ((a + pi) * 162.97), 20-26 roll (* 20.37), 27-30 size (* 32; unpacked / 32, clamped 0.05..0.5), 31-41 x ((x + 1.5) * 682.67), 42-52 y (* 1024), 53-63 z as x. The float4x4 (rows, v * M): right * size, up * size, forward * 1.5, the point - 0.75 * forward: a projector box 0.75 m either side of the point, up the world's up for a level forward; u64 0 unpacks as 0x76961E1C98074123 (a place on the chest).
- **The bake.** camouflage_decal_cook_parameters (P, ctor 0x119760): two decal layers of 270h at P+0 and P+270h, the camouflage's at P+4E0h (each a float4x4, then buffer_strings 8Ch apart: the diffuse +40h, `_nmap` +CCh, `_fmap` +158h, `_smap` +1E4h); P+750h is the model's transform for the bake: rotY(pi) for each of the profile's visual's parts (0x2045C6..0x20460D, the matches' bake), rotY(the lobby character's yaw, pi) in the editor (0x2646F3). So a decal's place is in the model's space turned by pi about y: the vertices as the `converted_model` files hold them with x and z negated (the `export_properties` bounding boxes are the vertices' mirrored in x and z: AK-12 vertices z -0.265..0.673, export -0.673..0.265). The baker's occlusion (0x1307B0) renders a 256x256 depth map along each decal's matrix (an orthographic view the size of its axes) with the model drawn at P+750h (0x12F5B0), and sets `decal_transform` and `local_to_occlusion` (baker+49274h, +49278h, 0x130C3C): a decal paints the first surface its projector sees. The textures pass (0x12E510) needs the `_aoac` only with a camouflage (0x12E8E9); decals alone bake on any surface. A match's character bakes its decals from its merged config (0x204560 fills the layers, 0x2050E5 unpacks), on every game.
- **The editor.** The movie's start_decal_edit (UpgradeWindow's "change" on a decal slot) -> 0x29A830 -> start 0x2636B0 (eax = the host): the edit on (+D514h), the host +D520h, the decal +D524h, its record's u64 +D548h (and +D550h for the cancel), its index among the host's records not in slot 3 (+D52Ch: its entry of `data/decals`) and its record's index (+D52Dh), these three only when the host's records hold the decal (else the last edit's stay: the crash below), the size from the decal's `default_size` (+D518h, clamped 0.05..0.4), the roll 0 (+D51Ch); then 0x264CF0 queries the host's merged config (callback 0x264EA0: +D528h, then 0x264F80 queries `data/decals[+D52Ch]`'s four textures for the preview, with no bounds check, and 0x2641A0 bakes the host without the edited decal). Each frame (the character's update, 0x284A8E) 0x265980 picks (0x264960: the mouse's ray 0x26D130 against the character's collision model, mask 20h; the point +D530h, the normal +D53Ch), packs (0x264A10, the direction the normal reversed), unpacks and shows the box as a scene decal (0x265860, id 999; taken away on a miss). The wheel with a modifier key (0x265CB0) changes the size by 0.05 (0.05..0.4) or the roll by 0.1 (wrapped). The click (key 151h, 0x265C20): 0x2641A0(1, 0, 0) picks again, keeps the u64 (+D548h) and bakes; its callback (0x2648E0) accepts (0x263950: the record's u64 in the inventory's copy, `46 05`, the markers) and calls the movie's `root.exit_decal_edit`. The cancel (cancel_decal_edit -> 0x29A850 -> 0x263A70): the record's old u64 back and baked again.
- **The server answers no `46 05`**, and the client writes only the inventory's copy (profile+4634h), not the kits' item table (profile+1568h) the lobby's character is built from: an armour shows its new place by the editor's own bake.

**What a weapon lacked**: `decal_available` and `data/decals` in its config (the data patch); a bake of decals (patch 44 baked a camouflage only); a place to pick (weapons have no collision model: a weapon's `.skinned_model` holds its render surfaces, bind pose and skeleton only), and the editor's bake goes to the character's model (its player's +F290h, surface +D52Eh); its index (+D52Ch) counts a weapon's camouflage record (slot 2) as a decal, which would read past `data/decals`.

**The patch** (`weapon_decals_026g.asm` at `.srpw`+1000h = 0xA42B000, 3145 bytes, the section's second page (+1200h = 0xA42B200 since patch 45's round 6, 2026-10-29); its state, 12 bytes, at `.srpd`+FA0h = 0xA428FA0 (+FC0h since then), after patch 45's: the left button's press; it reads patch 32's mode and item and patch 45's table, READY and published transform). It begins with seven `jmp near` (eight since 2026-11-26, `textures` +23h):

| site | original | patched | code |
|---|---|---|---|
| patch 44's bake_weapon | its camouflage lookup | `call 0xA42B000` | `lookup`: `data/camouflage` (non-empty text, else "") and `data/decals` (an indexed or named table, at most 2): eax 0 when neither |
| patch 44's bake_surface | its camouflage strings | `call 0xA42B005` (after the name) | `fill`: the camouflage's layer; for each of the first two entries {texture, low, high} with a non-empty texture, the layer P + i*270h: its four names and the float4x4 of its u64 (`weapon_matrix`: 0x263D00, the point 1.0 lower, the two sides halved), and `_<texture>_<high><low>` (hex) after the name; a u64 0 or a value no integer: the decal's default |
| 0x265999 | `call 0x264960` | `call 0xA42B00A` | `pick`: for the weapon above the bench (below), the mouse's ray (0x26D130) in the weapon model's space (the inverse, by cofactors, of `weapon_transform`: bone 1's skinning of the frame times the transform patch 45 drew the weapon with; none until patch 45 has: a miss); the ray's point nearest the model's z axis, if in front of the eye, within 0.25 m of the axis and at z -0.6..1.4: the point (y + 1.0) and the normal (the ray reversed), al 1, `ret 14h`; else al 0 and nothing written. Otherwise the original |
| 0x2659B2 | `call 0x263D00` | `call 0xA42B00F` | `decode`: for the weapon, the preview's box is `weapon_matrix` times `weapon_transform`; otherwise the original |
| 0x265C20 | `push ebp / mov ebp,esp / and esp,-8` | `jmp 0xA42B01E` + nop | `click`: the character's mouse key handler (input vtable 0xA09F6C slot 2; ecx = the character, the code, the kind; `ret 0Ch`), which bakes the edit's place on the left button's release (151h, kind 1; 0 is the press, 2 held). In a weapon's edit: the press keeps the cursor (lobby menu +8Ch, +90h); the release goes on to the original (the place) only within 5 pixels of it, else al 0 and nothing placed (the drag turned the weapon: patch 45's left button); a release with no press seen (the movie's "change") places nothing. Otherwise the original |
| 0x2641A0 | `push ebp / mov ebp,esp / and esp,-8` | `jmp 0xA42B014` + nop | `bake`: for the weapon, the click (1, 0) picks, packs (0x264A10) into +D548h, accepts (0x263950 with the host and the decal) and calls `root.exit_decal_edit` (0x511600), al 1; a miss al 0 (the edit stays on); the start's and the cancel's calls nothing, al 1; `ret 10h`. Otherwise the three instructions and on at 0x2641A6 |
| 0x263938 | `call 0x264CF0` | `call 0xA42B019` | `start`, for every host (since 2026-11-26): the record at +D52Dh must be the edited decal's (id +D524h) in a decal's slot (a weapon's 0 or 1, armour's not 3), else the edit off, `root.exit_decal_edit` and no query; for the weapon, +D52Ch = the records of slots 0 and 1 before the edited one (the decals' order in `data/decals`); then 0x264CF0 |
| 0x264F4D | `call 0x264F80` | `call 0xA42B023` | `textures` (2026-11-26), for every host: 0x264F80 only when `data/decals[+D52Ch]` of the merged config (+D528h) is there, a table whose first value is a text; else the edit off, `root.exit_decal_edit`, and back at 0x264F68 past the callback's bake of the host |

- **The weapon's transform** (`weapon_transform`, PROVEN in the code, emulated): patch 45 publishes the transform it draws the held weapon with at its state's +50h (rows, v * M; a stamp at +48h), valid while +0 (TABLE) and +28h (READY) are 1. The drawn weapon is skinned: a vertex goes through invbind_i * pose_i of its bone, then that transform (update_render_matrices 0x15A590: 0xEE700 multiplies the model's inverse bind +140h by the bone of the frame, 0x58B70 transposes it into the render instance's +229Ch, 0x15A7EC..0x15A810). The decal is baked on the bind pose's vertices, so the vertices' space is reached through bone 1 (`offset`, the body's in every weapon of the data; the PM's idle moves it 20 cm): out = S1 * W, S1 read back from +229Ch + 40h (transposed) of the held weapon's render instance (player +128h, a `weapon` (vtable 0xA04174), +1810h, +108h, vtable 0x9F0F24), the identity when any of them is not there. Inverted for the pick by cofactors (no rigidity assumed).
- **The weapon above the bench:** patch 45's table on, patch 32's weapon shown, the character's upgrade window open (+D515h) and the edit's host (+D520h) the window's item (patch 32's state +4). Armour, the squad panels, a weapon window without patch 45's table: every site is the original's code.
- **A weapon's decal space** [srp]: the weapon's vertices' own space (P+750h the identity, as patch 44 leaves it; muzzle towards +z, grip at the origin), y + 1.0 in the u64 (its range 0..2; a weapon's -1..1), the size halved (0.025..0.25 m; the editor's start size 0.15 gives 0.0625). A decal never placed (u64 0): the first on the left of the receiver ((0, 0.05, 0.12) looked at from -x: the side the bench shows), the second on the right, both upright (0x8A30CE0020080000, 0x8A30CE0020080200, packed by 0x264A10 with Unicorn).
- **The pick is no hit test** [srp]: the point is on the ray where it passes the weapon's long axis; the decal's projector (0.75 m either side along the ray) and its occlusion put it on the first surface the ray meets. A click in the air within 0.25 m of the axis places a decal that paints whatever its box reaches (maybe nothing).
- **The new place on screen:** the weapon's bake is not done by the click; the server sends the account after a weapon's `46 05` (`lobby-server` items.rs), its kits' revisions changed: the lobby's refresh rebuilds the character (patch 32's kit or scratch profile), weapon_cook runs and patch 44 bakes the decals with the new u64. Until then the weapon shows its old decals (the accept takes the preview's scene decal, id 999, away: 0x263950); a game whose server does not send the account shows the new place at its next refresh.
- **A decal dragged from one slot to the other** (found 2026-10-21 in the owner's game, a Mosin, `weapon-camo-27/runtime/packets`: "move the same decal into another slot ... it doesn't appear any longer"; PROVEN in the packets and the movie, not in the exe): the movie sent `46 01` (the new slot) and `46 02` (the slot it left) in one datagram, in that order (CLIK's DragManager: the target's handleDropEvent, then the source's handleDragEndEvent, whose dropSlot gives UpgradeWindow.onItemUpdated a drop_upgrade_item); the server moved the decal and then took it off the weapon; every later bake had no decal. Neither patch 47 nor patch 48 is in this: the same happens to armour's decals. Fixed in the movie (onItemUpdated sends no drop for a cosmetic another slot of the window holds) and the server (a move to another slot of the host keeps the record's u64, its place, and answers it in `83 46 01`; the client's record takes the value from the answer). `check_weapon_decals_026g.py` adds the start's index for a decal moved to slot 1 (its record last); `items_tests.rs` the sequence.
- **A "change" before the server's answer: the editor's stale index** (the owner's crash of 2026-11-26, revision 74, "when I was putting decal on pants"; PROVEN in the full-memory dump and replayed in it with Unicorn). The movie shows a dropped decal in its slot at once (`UpgradeWindow.put`, the stock's `onItemDropped`) and its "change" calls start_decal_edit (0x2636B0) at once; the server's `46 01` answer, which puts the record on the client's copy of the item, came 70..420 ms after a drop that evening. The start writes +D52Ch, +D52Dh and +D548h only when a record of the host has the decal's id (0x2637C0..0x26382E); with none they are the last edit's. The dump: trousers 826 (dict 940, scav_legs_9) holding only the camouflage 1775 (dict 3184, camo_atlas_teal_pixel) in slot 3, the decal 1505 (dict 1897, Snufkin sitting) in no record, +D52Ch 1 and +D52Dh 2 from the jacket's (763) Fumo edit before; the merged config's `data/decals` empty, its entries' pointer `sounds`' (the next table); 0x264F80 read entry 1, `sounds[1]`, whose first value is the integer 102h, as the texture's address (0x26517A, EAX 102h). A host with no decal crashed at index 0 too; one with decals could preview another decal's textures. The stock's (patch 47's `start` passed armour through unchanged); it needs a "change" in the round trip (or after a refused attach). Since then `start` checks the record at +D52Dh for every host and `textures` bounds the read; a refused start ends the edit in the movie (`root.exit_decal_edit`) and a "change" after the answer edits. The weapon's own `start` used +D52Dh without the id check: a stale one could count another decal's index, and a record of another slot ended the edit without the movie's exit (its controls stayed locked).
- **A click places, a drag turns** (the owner's left-button drag of patch 45 round 2): see `click`; the press and the release are the input world's mouse kinds (0x3B9D90, section 3.29's warmup keys). Armour's edit is the original's (its release places, as before).
- **Relocations:** none under the five sites; nothing aims inside them (the bake's three callers 0x263B46, 0x264F63, 0x265C4C call its first byte; the key handler is reached through its vtable alone). The code holds absolute addresses (the states, its constants, the game's strings), as patch 44's (the exe is never rebased).
- **GUESS:** that the body of every weapon is bone 1's alone (a part on another bone, a magazine, takes a click by the body's pose: off by what its own pose moves it). That the scene's decal (the preview) draws on a weapon. That the bake's occlusion and accumulation use P+750h alike (the identity here).
- **Limits:** a surface without `_aoac` of a weapon with a camouflage takes neither (the baker refuses the type); without a camouflage decals go on any surface.
- **Checked:** `selftest_026g.py` check 47 (the five sites in the original and the build without the late join, nothing aiming inside them, no relocation; since 2026-11-26 the sixth, textures', and its way back past the host's bake in the original and the build; the preview's, the start's and the key handler's code around them, the handler's vtable; the bake's three callers; the code's calls and jumps; the two pages of `.srpw`), check 44 (patch 44's calls include lookup and fill) and both `.section.bin` current; `check_weapon_decals_026g.py` (Unicorn, 233 checks since 2026-11-26, the start's record check and the textures' bound with the owner's crash among them; patch 45's own `matrix` run to publish the transform, a held weapon whose bone 1 is turned and moved 25 cm; the cases in its header); `check_weapon_camo_026g.py` (a camouflage alone as before) and patch 45's, 32's and the stash's checks on the merged branch (feat/weapon-camo e71eb9f7). **Not run in a game.**

### 3.45 An upgrade dropped on a weapon in its window is shown at once (written 2026-10-21, README patch 48, the next release's revision) — PROVEN in the code, the six sites run with Unicorn with the game's own setup_profile, profile copy and config lookups; not run in a game

The owner (2026-10-21): "can equipments in general be more responsive? I want the scope to be equipped and see the results a few frames after? Or camo?", "the server can be in the background".

**Where the time went** (measured offline: the local test's packet logs and the game's own log, `private/local-clients/weapon-camo-27/runtime/`; the static reads below):

| step | time | evidence |
|---|---|---|
| the request waits for the lobby client's send tick | 0..505 ms, ~250 ms on average | every client packet of the nine lobby sessions logged on 2026-10-21 comes ~500-510 ms after the one before (some 9 400 packets: their intervals are 0.5 s or 1 s steps, and immediate acks); a request carrying a message leaves at the next tick: the drop's `46 0E` at 08:51:37.974 came 508 ms after the client's previous packet (37.466) |
| the server | 2-3 ms (local; a network's round trip live) | `46 0E` in at .974, `83 20 46 01`, the inventory 0x89 (9 parts) and the account 0x87 out at .976-.978 |
| the character's player made again | not logged by the game | setup_profile 0x284B10 → query of `default.player` (class 54h) → on_player_ready 0x284F20; patch 48 now writes "srp: lobby character's player made in <n> ms" |
| a camouflage's bake (the first time a weapon wears a camouflage) | ~40 ms of work, ~150 ms from request to the last texture | the game's lines "camouflage/decal cook [ bake 15.4 ms, compress 4.2 ms, 2048x2048, diffuse ]", normal 3.0 + 4.4, smoothness 2.8 + 3.7, a second surface's three at 1024x1024 ~1.4 + 1.7 each (11:18:23.914..23.978, after the request at .831); later the files are read from `streamed_textures` |
| "cook of '' [quid n][class 107] failed" | none | class 107 = 6Bh is `camouflage_decal_texture_type_baker_cook`: the class-6Ch baker (`camouflage_decal_baker_cook::translate_query` 0x134020) asks four of them per surface, one per type d, n, f, s (the names at 0x9EE7A4, the class at 0x1342E8); one fails per baked surface, at once, before the surface's three lines and without a retry: f (fresnel: no bake has a camouflage layer for it, 0x12E0EA, and with no decal it asks for nothing, 0x12E25A); since 2026-11-11 a painted weapon's n fails the same way (section 3.41), two a surface |

So of what the game logs, the dominant wait is the client's own send tick (a quarter to a half second), then the round trip; the bake is not. The player's rebuild was not measurable from the logs (no line); the new log line gives it at the next game run.

**The patch** (`UPGRADE_PREVIEW_HOOKS`, `upgrade_preview_026g.asm` at `.srpw`+2000h = 0xA42C000, 1576 bytes, the section's third page; its state, A0h bytes, at `.srpd`+D60h = 0xA428D60, after the patches' mount's and before patch 32's):

| site | original | patched | code |
|---|---|---|---|
| 0x29A9B2 (relocate_upgrade_item's handler 0x29A8B0) | `mov edx,[esi+4620h]` | `call 0xA42C000` + nop | `relocate`: edi the host, ebx the upgrade, cl the slot, esi the account's profile, the handler's [esp+10h] the lobby menu; then the original's load. Before `46 01` is written (0x2707C0) |
| 0x29AACF (drop_upgrade_item's handler 0x29A9D0) | `mov ecx,[esi+4620h]` | `call 0xA42C005` + nop | `drop`: edi the upgrade, the host [[ebp+8]+8]+8 (as patch 30 reads it); eax kept for patch 30's `46 02` |
| 0x270313 (the 0x87 reader 0x270260, called from 0x274B3F alone) | `call 0x270320` | `call 0xA42C00A` | `account`: the oldest queued change leaves the queue; then 0x270320 |
| patch 32's two `call FIND` | (stash +0Fh) | `call 0xA42C00F` | `find`: the stash's find_kit_or_show, then the queue applied (below) |
| 0x284B89 (setup_profile past its early return) | `cmp dword [ebx+0D2C4h],-1` | `call 0xA42C014` + 2 nops | `again` (below); the original's comparison for its `je` |
| 0x284F7F (on_player_ready) | `cmp byte [ebx+0D2C9h],0` | `call 0xA42C019` + 2 nops | `made`: the log line, then the original's comparison (read by the `jnz` after a `mov`) |
| 0x284B7C (setup_profile's early return, added 2026-10-23) | `cmp byte [ebx+0D2C8h],0` | `call 0xA42C01E` + 2 nops | `early`: the flag for `jz 284CF8h`: the original's, but for the lobby's own character the early return only while no player is being made (section 3.42, round 4) |

- **The preview.** For the window's weapon (patch 32's mode 1, its item the host, the menu's own character +D515h): the change is queued (five at most: {upgrade id, the record's dict id, slot 0..3 or FFh "take off"}), a line "srp: upgrade preview: item <host>, upgrade <id>, slot <n>" is logged (the game's logger 0x111ED0 on channel "game", info, as 0x27B326 calls it) and setup_profile(the account's profile, the character, the chosen kit) is called. setup_hook gives it the weapon's kit and `find` the profile: for the item a change was queued on and the account's profile given (its inventory behind it), the stash's scratch (allocated once, as the stash's make_scratch, if a kit weapon never needed it), the account's profile copied into it unless the stash just did, the queue applied to the weapon's record in order as `items_rules::attach_upgrade_in` / `detach_upgrade` do (a put of the same id, slot and dict id leaves it with its value; else the id and whatever is in the slot come off and {id, dict id, 0, slot} is added when the record has room; a take-off takes the id off), and the kit's revision: the last given (state +08h) while the kit and the record's upgrades (17 bytes each: id, dict id, value, slot) are those it was given for, else the next `0x80000000 | n` of patch 32's serial. Once a change was queued on the item, the character is built so (the queue empty or not) until another item's window queues one.
- **A scope's record** holds the variant made for that weapon (srp's `ScopeFits`, `weapon_scopes.md`): the dictionary's entries (3A0h each from [dictionary+130h], their count +134h, by dict id) are read in order; the first of category 22 whose config ([entry+114h]+108h, a binary config: +0 the children, +16h their count, 18h each, sorted by the crc32 of their names at +10h; `value_exists` 0x0F6C00 and `operator[]` 0x0F6B10) has `srp_scope_fit` with `scope` naming the scope item and `weapons` naming the weapon (a string: the entry's name at +4; an integer: its dict id) is the record's dict id. None: nothing is queued (the server refuses such a scope).
- **The server.** Each account the server sends (0x87; srp sends 0x89 and 0x87 after every `46 01` and `46 02`, a refusal too: `items.rs` `item_changed`) answers the oldest change: it leaves the queue, the account's record has it or not. Confirmed: the weapon's upgrades are those shown, the revision is the same, setup_profile returns at its own early return (or at `again` while the preview's player is still being made): nothing is made again. Refused: the upgrades differ, a new revision, the character is made again from the account's. An account sent for anything else in between takes a change out of the queue early: the next refresh shows the account's until the answer comes (a flicker at worst).
- **`again`.** Stock setup_profile, when a player is being made (+D2C4h not -1), copies the profile into the copy after the one being made and sets +D2C8h, and on_player_ready then makes that one too (0x2850C5), whatever it is: the account confirming a preview while its player is being made made the same player twice. For the lobby's own character, `again` returns from setup_profile (to 0x284CF8, +D2C8h cleared, [ebx+4] written as the original's next instruction does) when the copy being made (the shown one's next, +D2B4h + 1) has the asked kit's id (copy+754h + kit · 704h) and revision (copy+45FCh + 4 · kit) and that kit is the one its query started with. With no player being made it keeps the lobby's time ([menu+9Ch]+584Ch, ms) and the kit at the query's start, for `made`.
- **What it leaves alone:** what is sent to the server (the handlers send as before, after the preview); the account's profile and inventory (never written: the check compares them byte for byte); armour windows (patch 32's mode 0), the squad panels (`again` and `made` look at the menu's own character only), a match.
- **Relocations:** none under the five sites; nothing aims inside them (selftest). The code holds the absolute addresses of its state, patch 32's and its strings (the exe is never rebased).
- **Checked:** `selftest_026g.py` check 48; `check_upgrade_preview_026g.py` (Unicorn 2.1.4) on a made-up account (three kits, the item table with records whose upgrade vectors are the profile ctor's, the inventory, the dictionary with variant configs built as the game's binary configs): a camouflage on a kit's weapon and a take-off made at once from the scratch, the account untouched, the handlers' registers and stack the original's; the confirming account while that player is made makes nothing (`again`), and after it the early return; a refusal makes the account's again (waiting for the one being made); a replace in slot 2, a full record; scopes by name (the first variant of two) and by dict id, a weapon only in the stash, no variant; not the window's item, mode 0, no window, an unknown upgrade; a squad mate's character and the 0x87 site with nothing queued as the original; `made`'s line (340 ms on the made-up clock), its flags and registers. The other weapon checks (`check_weapon_stash`, `_preview`, `_table`, `_camo`, `_decals`) pass. **Not run in a game.**
- **Left:** the player's rebuild itself (setup_profile → the player's query → on_player_ready) still runs for every preview; if the new log line shows it long, the next step is to rebuild only the weapon (weapon_cook for the held item) when only its upgrades changed. A camouflage seen for the first time on a weapon still bakes (~40 ms of work, ~150 ms to land); lowering the bake's 2048² would not gain much. Armour windows have no preview.
- **Builds** (this branch, on feat/weapon-camo e1aa4878): without a server sha256 `0e463efb518b457290ba3d84c408992a82fe205918ad83c0d1ccbf556a07229e`, with `--server=skhid.link:1234` `74122ffcf45a2fd156469af299e5dc35744f5970f50c77c42b338d7cbe5e4d80` (12 917 368 bytes each).

**Round 2** (2026-10-21, after the owner's game run of feat/weapon-camo 10e3fe00: the decal on a Mosin moved and edited; `private/local-clients/weapon-camo-27/decal-move-1234/`):

- **No srp line in the log** (PROVEN in the code; the sites, the jumps and `.srpw`+2000h were in the game's exe). The game's lines go through a function: every caller builds `{0x9DAF4C | 1, 0, [0x1F1D614]}` (a boost::function: its manager, then the sink [0x1F1D614]; empty when that is 0) and passes it first to 0x111ED0 (relocate_upgrade_item's own "ui: attach_upgrade", 0x29A8E9..0x29A958); 0x111C90 keeps it in the line's record and the line is written through it. `log` passed an empty one: nothing was written. It now builds the game's (trivially copied: nothing to destroy after, as the callers' `test al,1` skip). The check's log stub now takes a line only with that function. 1596 bytes.
- **The decal moved to the other slot and gone** (PROVEN in the packet log; not patch 48's). The movie's move is `drop_upgrade_item(host, decal)` then `relocate_upgrade_item(host, decal, 1)` in one frame (the game's log: "ui: detach_upgrade[201] from [212]" then "ui: attach_upgrade", 12:33:21.060). Both left in one datagram (10:33:21.146Z), **`46 01` (unique id 22h) before `46 02` (21h)**: the client's send queue is sorted by size and popped from the back (transport.md §2.5), so a tick's messages leave largest first. The server took them in datagram order: the attach (the decal moved to slot 1, `detach_first`), then the detach (the decal off the Mosin); the same at 10:32:23 (0Dh before 0Ch). Patch 48 queued them in the call order (off, then into slot 1) and showed the decal in slot 1 until the two accounts came without it. Fixed in the server's transport (`udp-transport` `in_send_order`): a client datagram's unique messages are taken in unique-id order, the call order.
- **Decals and patch 48:** a decal dropped on the window's weapon is previewed as any upgrade ({decal, its dict id, 0, slot 0 or 1}; a put of the same decal into the slot it holds keeps its place). A place (`46 05`) is not previewed: the editor writes the value into the client's copy itself; the account the server sends after it (a weapon's) answers no queued change of the window only if none is queued (otherwise one leaves the queue early: a flicker at worst).
- **Builds** (round 2, on feat/weapon-camo 10e3fe00): without a server sha256 `1c2651913f62b72a24f9b0d6b4a563d7825194df04bafaf590293349a74d4539`, with `--server=skhid.link:1234` `4ab70c800845ae9b5fcb1f6cb1e48324cb4069be6a15f103315be3f11d1685d8`.

### 3.46 The game stops at its start without a patch its release requires (written 2026-10-21, README patch 49, the next release's revision; the rules: `required-patches.md`) — PROVEN in the code, the mount run with Unicorn; not run in a game

**Why** (the crash analysis of 2026-10-21): players whose updater could not reach the patches server started the revision 27 exe without the launcher and without patch_26/27. Patch 27 (section 0.2) skips a missing number, so the game ran on older content than the server: a profile with an item id its data did not have (crash A, a buffer_vector assert at the match's start), and other animation ids than the other players' in the world snapshots (crash B).

**The patch** (`mount_patches_026g.asm`, 759 bytes at `.srp`+400h, from 707; no new site): the probe's missing case. Before, `cmp eax,2` / `je .probe` / `cmp eax,3` / `je .probe` / `push eax` (the fatal's). Now:

```
0A425508  cmp eax,0x2
0A42550B  jz 0xa425512                 ; not there
0A42550D  cmp eax,0x3
0A425510  jnz 0xa425522                ; there, unreadable: the fatal
0A425512  mov edx,[esp]                ; the delta
0A425515  mov ecx,[esp+0x8]            ; n
0A425519  bt [edx+0xa4256d3],ecx       ; needed: bit n of byte n/8
0A425520  jnc 0xa4254c4                ; not required: the next n
0A425522  push eax                     ; the error: 2 or 3, or another
          ... the "Cannot open resources.db.patch_%u (error %u)" fatal (0x113580), as before
```

`needed` (0xA4256D3 as built, 32 bytes) is right after the "Cannot open" text and before the state's address that ends the .bin; a register `bt` on memory takes the bit string from that byte (n 1..255, so bytes 0..31). The probe runs n from 1 up before anything is queued, so the first required patch missing stops the game before any mount, with the error CreateFileA gave (2; 3 when a folder of the path is missing). Nothing else of patch 27 changes: a required patch that is there is mounted as any; one that is there and not required too; a missing one not required is skipped.

**The build:** the checked-in .bin's bitmap is zeros (`patch_026g.py` checks it, and the text before it), so a build without `--required-patches=` requires nothing. With it, `build()` writes `required_bitmap(numbers)` into its copy of the .bin; only those bytes and the PE checksum differ (selftest check 49). `required_patches_of(exe)` and `release/lib.sh`'s `exe_required_patches` read it back by finding the text (once in the exe) and the 32 bytes after it. A release: `release/build-zip --patches <list>` passes the numbers of every row of the offered-patch list (release.sh gives it its list after `upload-patch` added the new patch), checks both exes; `release.sh` and `release/deploy` refuse a ZIP whose exe requires other patches than the server data offers.

**Builds** (this branch, on main 7f010cc1, no server): the default build `8f75d355eda63a17d7afc83dd99ecff7d368e07801771c1f5e72f7d62c84c27b`; with `--required-patches=12,14,17,19,20,21,22,23,24,25,26,27` (revision 27's list) `33c7cba9bb1e1558b97ef43be5296f45d963174f7597f21c6f5a6e76ac3c0cc6` (12 918 392 bytes each).

### 3.49 `stage.focus` reads null for a focused object without its ActionScript object (written 2026-10-22, README patch 52, the next release's revision) — PROVEN in the code and Scaleform's source, the getter run with Unicorn; not run in a game

**Why** (the owner's local game, 2026-10-22 04:44, `Survarium-#2777_261022-044410.dmp`, r28 of main): `ACCESS_VIOLATION` reading 0x14 at 0x77200B, in the lobby, about a second after an upgrade. The minidump holds the threads' stacks only (no modules, no heap); the crash report's "frames" are not a stack walk. From the crashed thread's stack:

```
0x767FF258  0x775125   the Stage focus getter's thunk (0x7750F0), after `call [0xAFF180]`
0x767FF270  0x8F1E40   its ThunkInfo ("focus" at 0xA09EA8)
...         0x78E271 .. 0x7C7E12   the AS3 VM (LobbyMenu.has_active_window)
0x767FF698  0xA07404   "root.has_active_window"
0x767FF8B8  0x511644   the movie's invoke (0x511600)
            0x26CBFE   lobby_menu's key handler 0x26CB80 (0x26CBF9 `push 0xA07404` / `call 0x511600`)
```

`LobbyMenu.has_active_window` reads `stage.focus is DropdownMenu`; the exe invokes it on every key in the lobby.

**The getter** (0x771FA0 = Scaleform's `Instances::fl_display::Stage::focusGet`, the Scaleform GFx 4 source outside the repo (`scaleform-gfx/Src/GFx/AS3/Obj/Display/AS3_Obj_Display_Stage.cpp`); the static initializer 0x865D10 puts it in 0xAFF180): `[this+14h]` +40h +1A8h +8 = MovieImpl; `lea ecx,[MovieImpl + 3B64h + 40h * byte [MovieImpl+3F54h]]` = `FocusGroups[FocusGroupIndexes[0]].LastFocused`, a weak pointer locked by 0x514370; `[obj+41h]` the AvmInteractiveObj interface's index, its vtable +4 minus 1Ch the AvmDisplayObj; `GetAS3Obj()` = `[avm+8]` (pAS3RawPtr) or `[avm+4]` (pAS3CollectiblePtr, bit 0 cleared, the collector's mark); `[as3+14h]` the traits, `+3Ch` the type: 12h or 17h and up an InteractiveObject (0x77201B, the result via 0x790E40), else null (0x772031). The source tests `focused` but not the object (`IsInteractiveObject(ido->GetTraitsType())`); `FocusManager.getFocus` tests both.

**When the object is gone:** `~DisplayObject` (the AS3 side) calls `AvmDisplayObj::ReleaseAS3Obj` (both pointers 0); a display object then lives on while anything holds it (during a collection its release is delayed to the collection's end). AS3's `removeChild` (`AvmDisplayObjContainer::RemoveChildAt`) does not touch the focus; only `InteractiveObject::OnEventUnload` calls `MovieImpl::ResetFocusForChar`. Which object it was at 04:44 is not in a stack-only dump (esi 0x0D4386A0).

**The patch** (`STAGE_FOCUS`, every full build: with and without the late join and over on_hash_mismatch), 46 bytes at 0x771FED:

```
00771FED  test eax,eax              ; the interface call gave none
00771FEF  jz 0x772012
00771FF1  mov ecx,[eax-0x14]        ; raw pointer (+8 of eax-1Ch)
00771FF4  test ecx,ecx
00771FF6  jnz 0x771ffb
00771FF8  mov ecx,[eax-0x18]        ; collectible pointer (+4)
00771FFB  and ecx,byte -0x2         ; bit 0 cleared, as the old `test al,1` / `dec eax`
00771FFE  jz 0x772012               ; no ActionScript object
00772000  mov eax,ecx
00772002  mov ecx,[eax+0x14]
00772005  mov ecx,[ecx+0x3c]
00772008  cmp ecx,byte +0x12
0077200B  jz 0x77201b
0077200D  cmp ecx,byte +0x17
00772010  jnl 0x77201b
00772012  jmp short 0x772031        ; null
00772014  7 x nop
```

The old bytes' jumps all landed inside them; nothing else aims inside; no base relocation under them. ecx only; eax at 0x77201B the object as before.

**Checked:** `selftest_026g.py` check 52; `check_stage_focus_026g.py` (Unicorn 2.1.4): the original faults at 0x77200B with both pointers 0 (or the collectible 1) and at 0x771FF8 for an interface call that gives none; the build gives null; every other case the same in both.

### 3.50 Research, mode 5 (written 2026-10-22, README patch 53, the next release's revision; the rules: `research_mode.md`) — PROVEN in the code, the hooks, the cook, the rule and the hud run with Unicorn with the game's own register_cook, rule constructor and config look-ups; not run in a game

- **Rule cooks** (PROVEN): each is a static object `{+0 vtable, +8 class, +10h -1, +14h
  GetCurrentThreadId(), +18h 8, +20h the game (client cooks)}`, made by its function (tdm's
  0x2F41E0) and registered by `register_cook` 0x102D10 (`edi` = the cook): a vector at
  [0xA86E00]..[0xA86E04] grown to 0x206 places on the first call, `cooks[class] = cook`. The
  game's constructor makes the client ones and swaps their vtables (0x1E99C0..0x1E9B4C; tdm's
  client vtable 0x9FD8AC; ebx = the game); the last registration is at 0x1E9B4C (`mov eax,ebx /
  call 0x1EC170`). Classes in use found at the registrations: 0x0D..0x82, 0x12C..0x141, 0x200,
  0x202, 0x203 (a few set elsewhere); 0x1E0 is in no registration and no query.
- **A cook's create** (PROVEN, slot 9, thiscall, `ret 4`): client tdm 0x2063F0: `esi =
  [0x1F1D9C4]`, `ecx = 0xACCC60`, 0x420789 (`lea eax,[ecx+8]`), `push eax`, `eax = size`, 0xE4F90
  (allocate), the core constructor with the query (`[q]` the match options, `[q+0Ch]` the mode
  config's root), +130h the game; slot 10 the size. Slot 7 (0x2F4290) is the shared translate:
  it calls 9 with `[query+108h]` and 10.
- **The cook's RTTI** (PROVEN): tdm_rule_cook's locator 0xA47134 (type descriptor 0xACCC38,
  hierarchy 0xA47148: tdm_rule_cook, tdm_rule_core_cook, translate_query_cook, cook_base,
  boost's noncopyable at +20h, attributes 1). No code of `.text` names any cook's type descriptor
  (0xACCC38, tdm_rule_core_cook's 0xACCC0C, translate_query_cook's 0xAB8E58, cook_base's 0xAB8D2C)
  or the locator: nothing casts a cook or asks its type, so a borrowed locator would only misname
  it. The cook has its own all the same (`rn_cook_locator`): `.?AVresearch_rule_cook@srp@@`
  (type_info's vftable 0x886A78, the first word of every type descriptor), its hierarchy shaped
  as tdm_rule_core_cook's (locator 0xA524C0, hierarchy 0xA4718C: attributes 1, four bases) with
  that hierarchy's base class descriptors of translate_query_cook 0xA38D74, cook_base 0xA38D24 and
  noncopyable 0xA40010. The descriptor's second word (type_info's name cache) is written by
  type_info::name: `.srpx` is writable.
- **Rule vtables** (PROVEN, tdm 0xA15DA4, timelimit 0xA06E2C, kd 0xA177D4): 0 delete (0x266710:
  the base vtables back, 0xF1850, free), 1..6 the resource's, 7 `on_event(type, data, time)`
  `ret 0Ch` (a kill is type 1, `data = {killer, victim}`; 0 the match started; the world's
  dispatcher 0x2D1EA0 pushes the time `[core+18FC0h]`, then its second argument, then its first,
  and calls `[vtable+1Ch]`; the kill site 0x2D9EEE..0x2D9EF7 gives it `&{killer, victim}` and 1;
  tdm 0x316090 and kd 0x3237E0 read the data at `[esp+8]`), 8 / 9
  `entered` / `left(place, time)` `ret 8`, 10 register_animations, 11 `set_game_world_core(core)`,
  12 the blackboard (core+188B0h, 0x2D58F0), 13 `on_match_ready(time)`, 14 finished, 15
  `serialize(writer)` `ret 4`, 16 `deserialize(reader, ?)` `ret 8` (the snapshot's rules loop in
  0x2D2770, 0x2D2B42..0x2D2B5D: `push [esp+84h]` (its third argument), `push` the reader,
  `call [vtable+40h]`, no clean-up; tdm 0x3163D0, timelimit 0x317FD0 and kd 0x323910 each `ret 8`
  and none reads the second), 17 `fill_match_hud_state(hud, ?)` `ret 8`
  (tdm: +90h, +92h the tickets, +94h, +95h the alive counts; kd 0x323980 writes from +98h on,
  timelimit's 0x15A4B0 nothing; the hud state's constructor 0x278D00 sets +90h 0FFFFh, +92h 0,
  +94h and +95h 0FFh, and only mode 4's last players (0x23B3DE) read the alive counts: Research
  writes the points and leaves the counts, as modes 2 and 3 do), 18 `rule_completed(time)` `ret 4`
  (al), 19 the priority (0x8FE10: 3); then at +108h the link resolver's one slot (0x316540, `ret
  1Ch`). Base constructor 0x313900 (eax = this, push the type: 0 respawn, 1 gather, 2 timelimit, 3
  kd, 4 tdm; at +10Ch); the code compares the type with 0 and 1 only.
- **Ticks** (PROVEN): timelimit's set_game_world_core 0x318050 puts a delegate `{object,
  function, previous, next, order, enabled}` (rule+110h) at the end of the world's list at
  core+18850h (count, head, tail; order from the counter at [core+18FB0h]); atomic_tick 0x2D1E20
  runs the seven lists (core+18840h.., 10h each; 0x2D1D20 sorts by +10h) as `function(ecx =
  object, dt, time, step)` `ret 0Ch`, dt the time since the last (50 ms).
- **The world** (PROVEN): places at [core+18458h], 30h each, `[place + 4 * kit]` the player of
  kit `place[0Ch]` (tdm 0x3161F0); a player's team `[[player+6B8h]+45ECh]`, alive +33Ch, in the
  tick lists +33Fh, `m_transform` +40Ch (its translation +43Ch, read by the player's own code
  0x2D9148 and restored by its deserialize 0x2DB8B9: the feet, below), pitch +48Ch; the time rule's state copied at
  core+18FE4h (3 in play; written by its tick and deserialize); the game's own place
  core+18FDCh (client tdm 0x267852); the statistics `[core+18FA8h]`: a player's record 1F8h,
  `u16 events[28][3]` at +0Ch (the kill handler 0x2F4EB0), `m_team_points` +31D4h, the winner
  +31E4h (tdm 0x316257).
- **A player's transform is his feet** (PROVEN, 2026-10-22). A living player's tick takes his
  transform from his character controller (`[[player+494h]]`, 0x2D942A): `get_transform`
  0x7F5C0 copies the controller's matrix (+80h; its row 3 the capsule's centre) and moves its
  translation down by `heights[(stance + 2) % 3] + heights[stance]` (+1D0h float[3], the stance
  +1F0h) times up (0xA7DC00: 0, 1, 0), half the capsule's height; 0x74620 turns that into the map's
  frame and `rep movs` puts it at +40Ch (0x2D9461). The server's worlds keep the controller's
  centre, 0.9 m over the feet standing (player_bots.md §4), and `default.player` gives the capsule:
  0.76 m wide, 1.8 m standing, 1.1 m crouched. The first build took +43Ch for the capsule's centre
  and tested ±0.9 m round it: a player's feet up to 0.9 m over a unit's top counted, so at School
  the floor above units A and C (20.25-20.5 m, the boxes' tops 20.04 m) took them (the owner's
  test, 2026-10-22). 0.27d's units are physics triggers: `capturable_zone_core`'s enter 0x324350
  and leave 0x324420 get the colliding objects (each's owner, slot 1, the player) from the zone's
  trigger shapes (the collision geometries' meshes, half extents their scale, 0x7A1F0) overlapping
  the player's collision: no point, no height of its own. Now the capsule stands on the feet,
  2 x half its height tall (read from the controller as get_transform does; the config's
  `capture_half_height` without one), `capture_reach` round (0.38 m, half the width), and it is
  inside when the nearest it comes to a shape is at most its radius (the capsule's segment against
  the shape, a ternary search: the distance along a segment to a convex shape is convex); Bullet's
  collision margin is not counted.
- **Saving** (PROVEN): a writer's buffer at [writer+14h] (data +4, size +0Ch), grown by 0x7AB30
  (eax = buffer, push the size; `ret 4`); a reader's cursor at [reader+4] (tdm 0x3163D0). A rule
  writes field by field (tdm 0x316340) through `buffer_writer::w<unsigned char/short/int>` 0x1F3DE0
  / 0x2F5DA0 / 0x1F48A0: eax = the value's address, push the writer, the source file, the line, the
  function, the field's name; `ret 14h`. Each appends the value; with [0x1F1D32C] and [0x1F1D32D]
  set (the hash mismatch dump) it first records `{next, type name, name, function, file, line,
  size, writer+10h}` (20h bytes from 0x80450) at the end of the writer's list (+0 count, +8 head,
  +0Ch tail). Research's serialize does the same, 88 fields (`m_points[0]` .. `C.marks[19]`): the
  bytes `rr_write` gives (snapshot_rules.md 2.8) and each named in the dump; the first build
  appended `rr_write`'s bytes in one piece, which wrote the same bytes and nothing in the dump.
- **Config** (PROVEN): 0xF6B10 (eax = a table, edi = the key) gives the child (CRC look-up, then
  the names); 0xF6C00 (esi = the key) says whether there is one; a value is 24 bytes, its data a
  pointer for tables, strings and vectors, +14h the type, +16h the count (the respawn point's
  reader 0x2F4580).
- **The hud** (PROVEN): game_world_ui::update_ui (0x23B300..) shows the match's first message by
  mode at 0x23B336 (2, 3, 4: `st_start_match_welcome_message`, `_2`, `_3`; 0x2375C0, ecx = the
  key, `(ui, 21h, 14h, 6000)`, `ret 10h`: localised by 0x1FF0F0 into root.set_parameterized_
  message), then each frame the teams' points (0x2364C0 → `root.set_game_progress`) and, for mode
  4 only, `set_last_players` (0x23B3DE: `cmp dword [edi+20h],4`). The movie: [[[ui+8]+108h]+4],
  `Invoke` 0x511600 (thiscall: name, result, args, count; `ret 10h`), a GFx value 18h bytes (+4 the
  type: 4 uint, 5 number; +8 the value). The world from the ui: [[ui+18h]+4D4Ch]+1F8h, its rules
  at +18824h (the minimap's 0x23AA21). `root.set_game_type` gets `mode.mode` (0x234D66).
- **The first local test's crash** (PROVEN, 2026-10-22, the owner's two clients on map 184, both
  at their first synchronization: `PRIV_INSTRUCTION` at 0x9FB814): the first build's slot 16 was
  `deserialize(reader)` `ret 4`. The rules loop above left esp 4 bytes low; 0x2D2770's epilogue
  (`pop edi/esi/ebp/ebx; add esp,68h; ret 0Ch`) then popped each register one slot off and returned
  through the dword below its return address, a stale argument of 0x2D0B70's log call at 0x2D0F3D
  (`push 0x9FB814`, the "net_sync" channel's name), whose first byte is `outsb`. The dump agrees:
  esp 0x767F7754 is 0x2D0B70's frame minus 4, `[esp]` = edi = 8 (the loop's pushed dword), ebp
  clobbered, the last real return address 0x27C0DE (`network_client::process_dynamic_match_info`).
  Slot 16 takes the dword and pops it now; selftest check 53 compares every slot's `ret` with
  tdm's, and `check_research_026g.py` runs the rule through the game's own loops.
- **The review of #297** (2026-10-22, after the merge; `fix/research-review`):
  - **Slot 7's arguments** (PROVEN, CRITICAL): `rn_on_event` took `(type, time, data)`; the game
    passes `(type, data, time)` (above). It read the time as the kill's bytes: before 65,536 ms of
    game time a fault at the first death on every client, after it random killer and victim
    places (up to 254 into the 20 places) and no kill invader. Now `(type, data, time)`, and a
    kill's places out of 0..19 are refused. `check_research_026g.py` runs slot 7 through the
    dispatcher 0x2D1EA0 with a kill and checks what it counted; with the first build's order
    put back by a shim, the case fails. Every slot of ours, the tick and the cook are reached
    the same way (client_patch.md §0.4, "through the game's own caller").
  - **The scoreboard** (PROVEN): the game's event sites (the kill handler 0x2F4EB0, 0x2F4DE1)
    add to the player's cell and then, when the statistics have an event listener (+31A0h, a
    boost::function, not 0 once set), call it through 0x2F5D40 (eax = +31A0h; place, event,
    amount; `ret 0Ch`); the listener is `base_game_statistics_handler::on_event` 0x26DB80 (vtable
    0xA0755C slot +44h, §3.16), ecx the statistics object itself (`[core+18FA8h]`), which adds the
    event's weight times the amount (x 0.01 for the hundredths events 6, 17, 18) to the player's
    score (`m_scores`, +31F0h[place]). Research's counts did not call it: the Tab list's score grew at the
    next world loaded only. `count()` calls it after each add, with what it added.
  - **The leader at the goal**: both shown 100 (99.5 rounds up) was a draw. `rr_leader` takes
    the millionths once a team reached the goal (the rule's end is set), and so does srp
    (`rules::research_winner`).
  - **A late joiner's first world**: the time rule's deserialize (0x31803E) sends event 0
    before Research's deserialize runs, so slot 7's `publish()` wrote the fresh rule's 0 / 0
    and a draw into the statistics' tail; `rn_deserialize` publishes the loaded state at its
    end.
  - **The hud's cache** is of a rule by its address; a new match's rule allocated where the
    last one was found its owners there and could say "Unit A lost" at its first frame. The
    cook's create forgets it.

### 3.51 The artefacts: Spring's aim time and no slow from bullets, Lifebone's heal, one press for every artefact of a kind (written 2026-10-22, README patch 54, the next release's revision; the rules: `artefacts.md`) — PROVEN in the code, the loader, the links, the getter, Lifebone's active and the action run with Unicorn; not run in a game

**A Spring's modifiers.** `artefact<artefact_spring_core>` is built in place by the artefact cook (vtable 0x9FC720: size 0x25E770, construct 0x25E660, both a switch on `data/type`: 3 Lifebone 0x4B8 / 0x25EF80, 6 Spring 0x3B8 / 0x25EA10, 7 Onyx 0xF40 / 0x25F4D0, 8 Rattle 0x360 / 0x25FA10); the base cook builds bare cores (sizes 0x2EEA30: 0x498, 0x398, 0xF20, 0x340; construct 0x2EE930, Spring 0x311840). Both Spring constructors call the loader 0x33ACF0 with esi = the object +340h and the item's `data`; it writes, from fixed keys (0xA1C1FC `passive`, 0xA1C230 `active`):

```
+340h {0, 0, 4,    passive/movement_speed_mod}       +370h {0, 0, 3,   active/stamina_regen_mod}
+350h {0, 0, 5,    passive/max_carried_weight_mod}   +380h {0, 0, 13h, active/stamina_spend_mod}
+360h {0, 0, 4,    active/movement_speed_mod}        +390h trunc(active/duration x 1000) ms
```

A node is {prev, next, index, value}, linked at the tail of the holder's list holder+6B8h + kit (+115h) x 704h + index x 14h + 204h ({count, head, tail, ?, sorted +10h}): the passive's at 0x311AD0 (pickup, deserialize), unlinked at 0x311D10; the active's at 0x311BC0 (enable_active 0x3118D0, deserialize 0x3119E0 for state 4), unlinked at 0x311DA0 (disable_active 0x311970, from the active's end and death). The getter 0x2D5AE0 sums a list (`B x max(0, 1 + k S)` for index 49, aim_time, as for 4); a walk's speed (0x2DBB50) with its flag set (LIKELY aiming: the only reader of index 20, movement_speed_when_aiming) takes min(M4, M[4,20]) on that base, so a Spring counts there too.

**The patch.** 0x33AE13 `mov dword [esi+48h],13h` -> `jmp loader`: it does that, then (pushad, xmm0 kept) `passive/aim_time_mod` into +350h as index 31h (the max_carried_weight node, 0 in retail, no longer read) and `active/aim_time_mod` into a sixth node at +3B8h, index 31h, and goes on at 0x33AE1A. With the stopping power node at +3C8h (below) the object grows to 3D8h (0x25E7A8 `mov eax,3B8h`, 0x2EEA74 `mov eax,398h`); the wrapped Spring's own fields end at +3B7h (0x25EA4F..0x25EA83). 0x311BC0's first ten bytes (`push ebx / push esi / mov esi,eax / mov eax,[esi+250h]`) -> `jmp link_active`: the sixth node linked as 0x311BC0 links the others, then those ten bytes, back at 0x311BCA. 0x311DA0's `push ebx / mov ebx,[esp+8]` -> `jmp unlink_active`: 0x2D5D00 on it, the two instructions, back at 0x311DA5. The node is in its list exactly while the three active ones are (0x2D5D00 must not be given a node that is not in the list: it takes a missing prev as the list's head).

**A Lifebone's heal.** enable_active 0x312250 (thiscall, the time): `remove_affects` entries (+360h..+364h, stride 20h) each through 0x2E58B0 (eax = the damage model's pools, [the holder's slot 2]+108h; ecx = &name; strcmp with pool+80h) and 0x32A6A0; then the duration (M39) into +494h. Its argument slot [esp+14h] is scratch after 0x3122E2. 0x3122AA `mov ecx,[edi+250h]` (reached with four pushes, from the loop or around it) -> `jmp lifebone_active`: every body part's pool (its table `heals`: `pain`, `body`, `head`, and since the owner's 2026-11-14 report `left_hand`, `right_hand`, `left_leg` and `right_leg`), each with H < Hmax given increase_health 0x32A420 (esi = the pool; the time, Hmax - H; `ret 8`; it clamps, calls 0x32A9C0, and 0x32B920 when the pool is then full), as the medkit at 0x33D9C3; the instruction; back at 0x3122B0. Why the limbs: 0x32A6A0 takes the affect out of the pool's list (+30h..+34h) and leaves its health (+A0h), and the health is what the hud's doll shows (0x2370E0: H / Hmax of the six parts of its table 0xACFC38 to `root.set_body_part_hp`) and what slows a leg (0x32A9C0, from the hit path and increase_health alone: the thresholds' movement node at pool+CCh); the affect only counts the broken legs and hands (damage_model::on_broken_limb_affect 0x2E5370, +388h and +389h, read by can_sprint at 0x2DBF58 and by the weapon's dispersion at 0x2E1798 and its use at 0x2E381A), and nothing but a hit applies one (check_affects 0x32A740, its one call at 0x32A2B3).

**The slow from bullets.** base_player::hit_impl (0x2D9B90) queues (time, stopping_power x k_power) in m_recent_hits (player+2E8h) once per bullet; the stagger 0x2DBCD0 (eax = the player, the time; `ret 4`; from the tick at 0x2D8FE5) sums those younger than [+320h] (0.5 s) into xmm0 and its local [esp+14h], both ways (the loop's end, or none at 0x2DBCF9) reaching 0x2DBD89 `movss xmm2,[esi+31Ch]`; then -min(local, [+31Ch] 0.5) goes into the player's own node +2F4h (index [+2FCh] = 4, value +300h). 0x2DBD89 -> `jmp stagger`: the getter on list 42 with (the sum, 1.0), the result into xmm0 and the local, xmm1 0, the instruction; back at 0x2DBD91. List 42 is artefact_synergy: no getter call reads it (re-kit damage notes) and no retail config sets it, so without a Spring the factor is 1. The Spring's seventh node, +3C8h, index 2Ah, `active/stopping_power_mod`, is filled by the loader hook and linked and unlinked with the aim node (the object 3D8h bytes; 3F8h since Spring II's two reload nodes, +3D8h with the passive and +3E8h with the active, artefact-skills.md). Since 2026-11-05 the stagger then calls patch 94's generated entry `medical_skills_on_stopping` (cdecl: the player, the sum in and out; every register kept): the medical skill Unflinching multiplies the sum while a painkiller is active (medical-skills.md). The one hook at 0x2DBD89 stays patch 54's.

**One press.** artefact_base::action 0x313300 (thiscall, pressed, time; `ret 8`): state 3, pressed, no cooldown (+28Ch) -> vtable +80h enable_active, the effect (0x313350), +2A0h = the time, state 4 at 0x313339. inventory::action (0x2FCAA0) calls an item of kind 1 (+24Ch) through vtable +2Ch with (pressed, time); the artefact slots are inventory+10Ch + 4 x 13..18; [artefact+250h] is the inventory. The entry's ten bytes (`push esi / mov esi,ecx / cmp dword [esi+280h],3`) -> `jmp fire_kind`: a key-down activates the pressed one, then each other slot's item with the same vtable and kind 1, each only in state 3 with no cooldown and as action does (vtable +80h with the time, 0x313350 (it, the time), +2A0h, state 4), and returns `ret 8`; nothing is pressed through action, so nothing recurses, and a press of a cooling or active one still fires the ready ones of its kind. A press that fired one then starts the cooldown of each other copy of the kind on its cooldown again (the pressed one's too; state 3, +28Ch not 0; the owner, 2026-11-22, artefacts.md): `recool` enters the end of an active's own code at 0x3135BD (after its uses and its disable_active call, vtable +88h) with edi the copy and the two dwords its `pop esi / pop ecx / ret` take, so the cooldown is the game's own number (+274h times the holder's modifier 38 through the getter, 0x1E800 to an integer, into +28Ch; state 3 written again). A press with none ready returns before it. A key-up runs the ten bytes and goes on at 0x31330A (the jne on their flags).

**Onyx stacking (2026-10-25).** An Onyx (`artefact_onyx_core`, 0xF20 bytes, its wrapper 0xF40, vtable 0xA157BC / 0xA06084) is built by 0x3126E0: its loader 0x33B780 (cdecl: the config at +C7Ch, `data`) fills +EE8h hit_type, +EECh..+EF8h the passive's damage_add, damage_mul, armor_piercing_add, armor_piercing_mul, +EFCh..+F08h the active's, +F0Ch absorb_total, +F10h active/duration ms, and the protected parts at +C90h (1Ch each); then one damage protector (70h bytes, at +340h) per part, each bound to the hit callback 0x312BF0 with the Onyx (0x312777). enable_passive_effects 0x312810 (vtable +7Ch, at pickup) links each protector into its pool's list (pool+BCh, next at +68h), disable_passive_effects 0x312950 (+84h, at death and drop) unlinks them: they are in from pickup to death in both states. enable_active_effects 0x3128C0 (+80h): +F14h (time left, ms) = trunc(+F10h x M39 artefact_duration, set by nothing in 0.26g), +F18h = absorb_total; tick_impl 0x3127E0 counts +F14h down; active_effect_ended 0x312A50 is 1 when +F14h is 0 or +F18h is 0.0 (nothing writes +F18h during the active: absorb_total is a cap per hit, 5 in retail); disable_active_effects 0x312A30 zeroes both. The base's tick 0x313200 (+74h) ends a state-4 artefact through 0x313530 (cooldown_sec x 1000 x M38 into +28Ch, state 3). The callback (thiscall: the hit, &damage, &piercing; `ret 0Ch`): the hit's type (+1Ch) must be +EE8h; state 3: D = (D + add) x mul, P likewise (passive); else D -= min(+F18h, D - (D + add) x mul) and P = (P + add) x mul (active). So n active Onyx gave D x 0.1^n, each 3 s. The press (fire_kind) now counts the ready ones it fires first (`ready`, `kin`: state 3, no cooldown; same vtable and kind 1 in the slots) and, when the kind's enable_active (vtable +80h) is 0x3128C0, adds (n - 1) x 1000 ms (ONYX_EXTRA_MS) to each fired one's +F14h after its activation: all n end on the same tick and cool down together. 0x312C03 `cmp dword [ecx+280h],3` (seven bytes, after the hit type test; the next instruction `mov eax,[esp+8]` at 0x312C0A, then `jne 0x312C47`) -> `jmp onyx_hit` (JUMP): state 3 goes back at once (ZF set, the passive's way); otherwise the slots 13..18 are walked and the first item that is the Onyx itself, or of its vtable in state 4, decides: itself -> the compare again (ZF clear) and back at 0x312C0A (the active's way); another -> `ret 0Ch` with damage and piercing unchanged. An Onyx in no slot goes on as before. eax and edx are free there (eax is loaded at 0x312C0A, edx, the hit, is not read after 0x312BFA); esi and ebx are pushed and popped.

**Onyx's pop-up.** The wrapper artefact<artefact_onyx_core> has a second vtable at +F20h (0xA06118); its slot 0, 0x25F640 (ecx = ebx = the Onyx +F20h), compares the state (+280h, ebx-0CA0h) with the one it saw last (+F30h, ebx+10h) and acts on a change; for state 4 (0x25F9A5) with the holder the local player (0x242A40 on the holder's +114h) it calls set_parameterized_message 0x2375C0 (ecx = the activation hint's text, +2F0h, a localization key that 0x1FF0F0 looks up; then the game +1FCh, 21h, 14h, BB8h; `ret 10h`), which invokes `root.set_parameterized_message` (0xA0360C) of the hud: once for each Onyx, the same fixed text (no number from the config), 3 s on screen. Spring (0x25EF63), Lifebone (0x25F4B3) and Rattle (0x25FF30) have the same code with their offsets. 0x25F9DD `mov ecx,[ebx-0C30h] / push 0BB8h` (eleven bytes; 0x25F9DB's `jz` goes to 0x25F9F8) -> `jmp onyx_popup` (JUMP): the slots 13..18 are walked; the first that is the Onyx itself, or of its vtable in state 4 with the same activation time (+2A0h), decides: itself -> ecx = the hint, `push dword [ebx-0Ch]` (+F14h, the active's time left in ms) and back at 0x25F9E8 (`push 14h`); another -> 0x25F9F8, past the call, where the function notes the state as it does after it. An Onyx in no slot shows its own. esi (the game) is pushed and kept; eax, ecx, edx and edi are free there (edi is popped at the end). The hud: set_parameterized_message replaces `%s` in the text with ceil(time / 1000) before it compares and shows it. The token is `%s`, not `{s}`: the game's localizer (0x1FEF90, every text set_parameterized_message shows) makes `{NAME}` the key of the action NAME (`{USE}`) and any other name nothing, and drops a `}` after a character: 0x2375C0 gets the text through 0x1FF0F0 (the localization lookup), which ends in 0x1FEF90 (eax = the text, ecx = the output, the game pushed; `ret 4`): `{{` is `{`, `{USE}` (0x9FC848) the bound key's name (0x207BF0, then the lookup again), any other `{...}` nothing. The first build used `{s}` and the owner's game showed "for  s." (2026-10-25).

**Checked:** `selftest_026g.py` check 54 (with the Onyx callback's bytes, its constructor's binding at 0x312777 and enable_active in both vtables' +80h); `check_artefacts_026g.py` (Unicorn): Onyx's own enable_active, countdown, end test and hit callback for 1, 2 and 3 Onyx fired by one press (3, 4 and 5 s; damage x0.4 and piercing x0.4 once; the original 3 s each and 0.4^n), a cooling Onyx beside a ready one, two Onyx active from two presses, and the end of the client update from 0x25F9DD (the hint once a press for 3000, 4000 and 5000 ms; the original once for each Onyx for 3000 ms); the loader with the game's lookup (0xF6B10) on a binary config of the release's numbers (and the retail ones in the original), links and unlinks with the getter for one and two Springs, Lifebone's enable_active with made-up pools, the action over a made-up inventory, and through the game's own callers: a slot's key through inventory::action 0x2FCAA0 (edi = the inventory; slot, pressed, time; its vtable +2Ch call), the Springs' own enable_active 0x3118D0 linking and disable_active 0x311970 unlinking their nodes; the build's loader on the edited retail `artefact_spring.options` (content_edit.py output).

**Where and how it is installed** (the merge with main's arena and call shapes, 2026-10-23). The code is the arena's block `artefacts.code`, a code page (0xA431000 as the link places it today, §0.3; the hooks jump to its six global entries by name), not `.srpw`+2700h where it was first written: it still fit there and nothing of main used that page, but new code goes on the arena. Its six sites are in `INSTALLS` (§0.4): 0x311BC0, 0x311DA0 and 0x313300 ENTRY, their models the functions at the sites (`ret` 0, 4 and 8, as `abi.tsv`; ours goes on in the function, or for a key-down returns `ret 8` itself), and 0x33AE13, 0x3122AA and 0x2DBD89 JUMP (from inside the game's code, back at the depth they left). It hands the game no pointer (no callback, no vtable). Each hook's arguments, read again against the game's code: the loader's ebx = `data`, eax and edi set by 0x33AE0B..0x33AE10 for the next lookup (kept by pushad), xmm0 the third node's value (kept); the link's eax = the Spring (0x311944, 0x311A4D); the unlink's Spring pushed (0x311973), [esp+24h] after pushad; Lifebone's time [esp+14h] with the function's four pushes on both ways to 0x3122AA (`push ebp` popped at 0x3122A9), [esp+38h] after pushad and the amount; the pool lookup 0x2E58B0's eax = the pools' holder, ecx = the address of the name's pointer, nothing on the stack (as 0x312291); increase_health (esi = the pool; time, amount; `ret 8`) pushed as the medkit pushes them (0x33D9A3..0x33D9C3); action's (pressed, time) as inventory::action pushes them (0x2FCB2D..0x2FCB31), enable_active's (time) and the effect 0x313350's (the artefact, the time) as action pushes them (0x313329, 0x31332C..0x31332E); the getter's (B, k) as enable_active 0x3118D0 passes them (B the value, k 1.0; ecx and edi kept, `ret 8`); the stagger's sum in xmm0 and its argument slot [esp+14h] on both ways to 0x2DBD89 (0x2DBCF9 and the loop's end, the memmove's three pushes taken back at 0x2DBD65). No argument count or order was wrong.

### 3.53 The keys 1, 2 and 3 pick a kit; a match chat option (written 2026-10-23, README patch 58, the next release's revision; the rules: `match-hud-options.md`) — PROVEN in the code, the four entries run with Unicorn with the game's own cvar code and input tick; not run in a game

A player's asks (board T29): number keys for the kit choice before a respawn (misclicks), and an option to turn the in-game chat off.

- **The kit picker** (PROVEN). The kits before a respawn and before the start are the hud movie's `_profilePanel` (`HUDProfileSelector`, its `SrvProfileSelectorHUD`, a `ProfileSelector` whose `tabPage` is a CLIK ButtonBar of three tabs, `SrvPlayerProfileTabHUD`), shown by `root.show_profiles_selector` (0x2383B0, with `show_cursor` 0x23A930: the hud's +2DCh). A click changes `tabPage.selectedIndex`; its INDEX_CHANGE runs `onProfileSelected`, which calls `ExternalInterface.call("profile_changed", index)`: the exe's 0x233F06 -> 0x1F8070 queues the kit input (§3.29; patch 31 keeps the kits shown after it). A tab is greyed (`enabled` false, `setup_player_profiles`: a kit that is not complete) and does nothing; a click on the chosen tab changes nothing (`set selectedIndex` returns on the same index). No new message: a key does what a click does.
- **Where the keys go** (PROVEN). `vostok::input` hands a key to the input handlers by priority; the game world's (`input_priority` 0x1F63D0: 7) comes before the player's (10). The game world's `on_keyboard_action` (0x25CD00, slot 0 of the vtable 0x9FC588 at game_world+1F8h; thiscall, the input world, the DirectInput key, the kind; `ret 0Ch`; re-kit abi rows) asks the input world whether Tab is held (0x2384C0, `root.show_player_list`), returns 0 for a held Tab, then at 0x25CD41 `cmp dword [ebp+10h],1 / jnz near 0x25CF0D` (kind 1, a key down; 0x25CF0D `xor al,al` and the epilogue; the kinds are the keyboard's: 1 down, 2 up, 3 held) and handles chat (0x3F, Enter, numpad Enter), L, Esc and its actions 11h..19h by bind; anything else returns 0 and goes on to the player's handler (`on_keyboard_action` 0x23FE00, kinds 1/2/3 pushed as states 0/1/2). The hud movie gets keys only from the chat handler (0x20899D, `0x1FDD70`, while the chat is typed in): `HUD.as` sees no 1, 2 or 3 on the kit screen.
- **The patch, keys** (`MATCH_KEYS_HOOKS[0]`, JUMP at 0x25CD41, ten bytes -> `jmp match_keys_keyboard` + five nops): the kind's test again; for a key down with DIK 2..4 while the handler's +2E0h (the hud's cursor) is set and the movie is there, `engine_movie_invoke([[[edi+0Ch]+108h]+4], "root.select_kit_key", 0, {0, 4 uint, key-2}, 1)` (as the hud's own calls, 0x2384C0), all registers kept (pushad), then `jmp 0x25CD4B`; any other kind `jmp 0x25CF0D`. The key is not taken. `HUD.select_kit_key` returns unless `_profilePanel.visible` and the chat is not being typed in (a flag `focus_chat` sets and clears, or `stage.focus` on its input; not the input's `visible`, which `SrvGameChat`'s timeline starts true until the chat is first closed); `ProfileSelector.pickByKey` sets `tabPage.selectedIndex` for a kit that is enabled and not the chosen one.
- **The input tick** (PROVEN, 2026-10-25). `game::tick` (0x1EC890) runs the input world's tick (0x3B7BD0, slot 0 of the input world 0xAA5430, `[game+5358h]`, at 0x1ECB67) before the game world's update (`[game+539Ch]` vtable+8 at 0x1ECBE1), whose hud turns to the kits when the local player dies. The tick (thiscall, the time; `ret 4`; it runs while the world is active, +34h) polls each device (the keyboard is +24h: its execute, vtable+20h 0x3B8D20, `GetDeviceData` into its buffer +408h, 14h a DIDEVICEOBJECTDATA, the count +404h, and the state of each key +4 + 4 x DIK, 80h down), then calls every handler's slot +14h with the input world, then each device's process (the keyboard's, vtable+24h 0x3B9AF0: each polled event in order, kind 1 for 80h down and 2 for up, then kind 3 for every key down, every tick), then every handler's slot +18h. A key's kind 1 is an edge: a key held makes kind 3 only. The game world's handler has `ret 4` (0x75AF0) in both slots (0x9FC59C, 0x9FC5A0).
- **Why kit 3 came after a death** (PROVEN, the owner's report 2026-10-25: "I often press 3 mid-fight to heal with the medkit, I die, and I swap to my 3rd kit"). Not a held key (that is kind 3, which the hook let by), and no queue of the patch's own: the hook asked the cursor when the key was handed out, not when it went down. A tick hands out what its poll got, every key that went down since the poll before; the death turns the hud to the kits in the game world's update after that poll. So the first tick on the death screen handed out, as kind 1 with the cursor shown, the key 3 pressed in play in the frame of the death (after that frame's poll), and `select_kit_key(2)` picked kit 3 at once: `profile_changed` queues the kit input (0xDE) for the next send, and the server makes it the next life's kit at its tick (§3.29); only another pick undoes it. The keys were taken in every state with the cursor: the death screen from the first tick after the death through the respawn countdown (the death camera is that screen, patch 46), and the kits before the start (patch 31). Run on main's build (rev 34) with the game's tick: 3 held at the death, nothing; 3 pressed or tapped in the death's frame, kit 3.
- **The patch, the kits' first second** (`MATCH_KEYS_POLL_SLOT`, SLOT at 0x9FC59C, `ret 4` 0x75AF0 -> `match_keys_poll`): the slot runs after each poll, before its keys are handed out, and moves `kit_keys` (match_keys.state) by the cursor (+2E0h) and GetTickCount (its import 0x870090, as bake_cache's): hidden CLOSED (`kit_keys_since` cleared); shown, from CLOSED OPENING with the time now in `kit_keys_since` (the kits came after the last poll: a key of this one may have gone down before them); from OPENING OPEN once now - since (unsigned, over the wrap) is `KIT_KEYS_DELAY` (1 s) or more, else OPENING; from OPEN OPEN. The owner's rule (2026-10-25, after the first version, which opened at the next poll): a player still pressing 3 to heal just after the death presses on the kits before seeing them, so the keys pick nothing for 300 ms after the kits appear; 1 s since 2026-11-18 (a key pressed by accident still changed the kit). `match_keys_keyboard` picks only in OPEN (and with the cursor still shown). OPEN comes at a later poll than the one that saw the kits, so a key pressed in their frame is OPENING's; a key pressed in their first second (less a frame: a press is taken at the poll that hands it out) is OPENING's; held, either makes no kind 1 until let go and pressed again. The same holds for the kits before the start. Nothing else changes: the keys go on to the game as before (1/2/3 the quick slots in play). The pointer in .rdata is the vtable's, under a base relocation already (the exe is never rebased).
- **The option** (PROVEN). The gameplay options (`options_tab::options_tab` 0x262300, tab 0) make option 4 at 0x262454: `options_item_bool` (vtable 0xA06744) named "g_private_messages_in_game" (0xA064FC, in the exe there alone), labelled `st_private_messages_in_game_option`. `options_item_base::options_item_base` (0x260E90) looks its command up by name (0xEB7C0, the list 0x1F1D66C) and logs a warning when there is none: there is none, so the option has no value and nothing reads it; `main_menu.swf`'s timeline greys its checkbox (`_no_in_batle.enabled = false`, as the other social options, which are dead the same way: g_invite_from_friends, g_friends_signin_notification, g_messages_only_from_friends, g_hide_spam). The options are made by `game_options::on_resources_ready` (from `game_options::initialize` 0x1FFC10, called at 0x1EAC7C after the base resources).
- **The patch, the option's variable** (`MATCH_KEYS_HOOKS[1]`, CALLEE at 0x1F6845, `call 0x233810` -> `call match_keys_hud`): `game::game` (0x1E9070) makes the game world (0x1F67B0 at 0x1E90A3) before `query_base_resources` (0x1E9B4C) queries `startup.cfg` and `user.cfg`, which `on_configs_loaded` (0x1EA210) runs: `load_cc_script` (0x1EC380) twice, `user.cfg` with filter 1 and mask 2 (`console_commands::execute` 0xEB980 runs a line for a command whose +18h is the filter, or any for filter 2, and whose +14h has a bit of the mask; `startup.cfg`'s mask is 1, so a kind-2 variable such as `minimap_position` cannot be set from it). `match_keys_hud` calls the hud's constructor with the game world (eax) and the hud as the site did, then once (a byte of its own) `engine_cc_bool(object, 0xA064FC, &hide_chat, 1, 2)`: `cc_value<bool>::cc_value` (0x1DDB0, eax the 48h-byte object: +0Ch the list's next, +10h the name, +14h the kind 2, +18h 1, +1Ch 1, +1Dh saved 1, +40h the value's address; the new list head), then the vtable cc_bool 0x9E7C4C, as the hud's own `show_quests_progress` (0x2339C9..0x2339F2, which also gives the dtor to atexit; ours is never destroyed, the arena's memory lasting the process). The options' lookup then finds it; `user.cfg` keeps it (`g_private_messages_in_game on|off`; an older game ignores the line). The main menu enables the checkbox where its timeline makes it (`settingsTabs_15`'s `__setProp__no_in_batle`, run for every new instance) and in `Settings.create_content`; `client-patches/localization/*.tsv` labels it "Hide chat in match".
- **The patch, the lines** (`MATCH_KEYS_HOOKS[2]`, CALLEE at 0x26B916, `call 0x208AD0` -> `call match_keys_chat`): `process_incoming_text_message` (0x26B6F0, message 0xA2) gives every line it shows to `chat_handler::add_message` (0x208AD0; stdcall: the handler, the channel, the body, the name, the tag; `ret 14h`). `chat_handler::set_mode` (0x209430) sets the handler's movie (+14h) and +0Dh: 1 with the hud (the game world's `on_activate`, 0x1F93C5), 0 with the lobby's (0x21D34F); add_message gives channels 1 and 4 to the lobby's movie while +0Dh is set. `match_keys_chat`: option on, +0Dh set and channel 3 or 5..9 -> `ret 14h` (eax not kept: add_message's own eax is garbage, the caller's next call `add_to_recent_list` 0x209330 takes the name and edi); else `jmp 0x208AD0`. The server relays a line to everyone but its sender (`relay`, `**id != from`), and the sender's own line is shown by the local echo (`messaging_client` 0x26ADF4, another call): it stays.
- **What changes:** in a match, keys 1, 2 and 3 pick kit 1, 2 and 3 on the kit screen (the key also reaches the player's handler as before, which a dead player's game does not send); with "Hide chat in match" checked, no other player's line appears in the match chat. No simulation change.
- **Checked:** `selftest_026g.py` check 58 and the call shapes; `check_match_keys_026g.py` (Unicorn): the poll's ten cases (999 and 1000 ms, over GetTickCount's wrap too), 216 key cases (each state of `kit_keys`), 64 input-tick runs of the game's own tick and keyboard process (keys 1 to 4, GetTickCount from 1000 and from before its wrap: pressed 100 and 950 ms after the kits appear, none; 1050 ms after, a pick; pressed at 100 ms and held into OPEN, none until let go and pressed again; held into the kits; pressed in their frame; in play; a respawn and a death), the variable's four, 40 chat cases (README patch 58). **Not run:** a game: that `vostok::input` gives the game world's handler the keys on the death screen (the cursor's, LIKELY: the handler answers 0 and the mouse's handler 1 there), the movie's tab change in Scaleform, the checkbox in the menu and its value saved, the lines hidden.

### 3.54 One key hides the interface, in a match and in the lobby (written 2026-10-23, README patch 62, the next release's revision; the rules: `hide-ui-key.md`) — PROVEN in the code, the three entries run with Unicorn with the game's own show_ui and get_binded_action; not run in a game

A player's ask through the owner: a key that hides the whole interface, the lobby's too, for screenshots.

- **What 0.26g has** (PROVEN). No console command or variable hides the hud (no `hud_draw`, `g_hud`, `ui_hidden`, `r_hud` or `hide_hud` string), and no screenshot key (no action, command or string). It has the action `toggle_replay_ui` (19h, kinds 5, F11; the action table 0xA74AF0, 20-byte entries `{name, id, kinds, toggle, default key}`, entry 0xA74CA8), which shows the replay viewer's controls and cursor (0x25CED1..0x25CF08) and does nothing without the replay's movie. It has `game_world::show_ui(bool)` (0x1F95F0, vtable 0x9FC4F4 slot 8; the activation's show_ui(1) at 0x1F8476, the deactivation's show_ui(0) at 0x1F96D1; state +0A0h, 0 at the construction 0x23DAF1) over the hud movie (+204h) and the player icons' (+20Ch), and `lobby_menu::show_ui` (0x21D570) over the lobby movie (+690h) and +68Ch: render only (base_game_scene show_movie 0x23DC00 / hide_movie 0x23DC70).
- **Why no new action** (PROVEN). The key binder (the game's +5344h) is 48h bindings of 0Ch bytes indexed by the action id (`get_binded_action` 0x207D50: eax the binder, edi the kinds, esi the DIK key, out the toggle; `ret 4`; 49h for none); ids 0Fh, 10h, 14h and 2Bh..33h are free. But the action table ends where the key names begin (0xA74FA0, read by 15 sites; 0x4B0 bytes counted at others), and the options' controls list is its own 40 entries of 68h bytes at 0xA9DB28 (+0 id, +4 label, +8 group, +0Ch type, +10h a buffer pointer into the entry; counts 28h at 0x201159, 0x20124D, 0x20140B, 0x201A1E, 0x201D0D; refs 0x201151, 0x2013C0, 0x201249, 0x201A1A, 0x201D09), followed by other data. Adding a row to the action table means moving it; `toggle_replay_ui` already is the action "toggle the ui", bound and saved as any other. (Patch 149 moves it and grows the binder: 3.82.)
- **The controls options' row** (PROVEN; the owner, 2026-10-24: "there is no in settings option to switch it"). The options' table is static data: 28h rows, each `{action, label key, group, type, buffer_string set (+10h: begin, end, buffer end; 32 bytes at +1Ch), buffer_string kept (+3Ch; 32 bytes at +48h)}`, 240 pointers into itself, no initializer. Its six readers, game_options': 0x201150 (`mov eax,table`, count at 0x201159), 0x201248 (`mov esi,table+4`, 0x20124D), 0x2013BF (`add eax,table`, `cmp bl,28h` at 0x20140B), 0x201A19 (`mov esi,table+0Ch`, 0x201A1E), 0x201D05 (`mov [esp+0Ch],table`, 0x201D0D), 0x201F2B (`mov esi,table+10h`, 0x201F34). The movie names an action only (`start_bind_key`, BindKeyRender.as); the key it gets is kept by 0x2013A0 in the row of that action (none: kept nowhere) and accept (0x201F20) issues `bind <id_to_action_name> <key>` / `unbind` only for rows whose +10h changed. The binder's `bind` command (0x207390, cc with bind_key 0x207DC0) saves every bound action of the binder by name (0x207450: `bind <action> <key>`), whatever the table. The patch: `controls` (hide_ui.data) is the 40 rows and a 41st `{19h, "st_hide_interface_action", 2, 1}`, built by NASM with each row's pointers its own; HIDE_UI_TABLE_REFS / HIDE_UI_TABLE_COUNTS repoint the six readers and make the counts 29h. A pointer into an arena data or state block is data, not an install (`arena_data_ranges`, from the lock).
- **The keys' groups** (PROVEN). The game world asks kind 1 (0x25CD5F); the lobby kind 2 (0x26CCCD); the options list groups 0 lobby, 1 chat, 2 game. Free of every default binding: B, H, J, U, Y, Z, 9, 0, F4, F7..F10, F12, Caps Lock (L is taken by the game world at 0x25CD89, DIK 26h). The lobby movie never gets F1..F12 (the DIK-to-Flash key map made at 0x1FDF20 has 71 keys, no F key, not 9 or Caps Lock).
- **The patch, the match** (`HIDE_UI_HOOKS[0]`, JUMP at 0x25CED1, ten bytes -> `jmp hide_ui_match` + five nops): the replay test again (to 0x25CEDB with esi the handler); else, the hud the handler's +4, `engine_movie_invoke([[hud+8]+108h]+4, "root.interface_hidden", &answer, 0, 0)` (a bool at the answer's +8) and `root.hide_interface(not that)` (one GFx bool, type 2) to it and to [[hud+10h]+108h]+4, the player icons'; then 0x25CF0D. Whatever the cursor: the kits before the start are hidden too (the owner, 2026-10-24). The first build used the game world's `show_ui` (0x1F95F0): its `hide_movie` (0x23DC70, the renderer's 0x1FBB0) takes the movie out of the scene, which stops advancing it, and when shown it played the kill feed and messages of the whole time at once (the owner's test of 64ce3ce7); the movies hide their own root and keep running.
- **A new match**: the movies are the last match's; `initialize_match` (0x234880) invokes the hud movie's `root.reset` at 0x234AE8 (ebp the hud). `HUD.reset` shows the hud, and the patch (`HIDE_UI_HOOKS[2]`, CALLEE at 0x234AE8, `call 0x511600` -> `call hide_ui_reset`: the invoke through the library, then `root.hide_interface(false)` to the hud and the icons, `ret 10h`) shows the player icons' too. (`set_enemy_icon_ids`, the icons' other per-match call, is also made by base_network_client at 0x242C86 when the camera's player changes: a respawn, which keeps the state.)
- **The kits and the death screen**: hidden with the rest, and kept so by a death and a respawn (the owner, 2026-10-24); the first builds showed them again from show_profiles_selector's show_cursor call (0x23845B), which is the original's again. Keys 1 to 3 still pick a kit (patch 58: `select_kit_key` reads `_profilePanel.visible`, the panel's own flag). The hud's screen effects stay: `effectContainer` (add_effect 0x23C100: the blood, its drips, the grenade's flash) is on the stage below the root, placed as the root is scaled (`placeEffects`), so hiding the root (`HUD.hide_interface`: `visible`) leaves it; the fps line the game put on the stage is in the root's `_stageLayer`; the hit direction marks, the bleeding/toxic/radiation icons (criticalInd) and the corner frames (hud_overlay) are interface and hide.
- **The patch, the lobby** (`HIDE_UI_HOOKS[1]`, CALLEE at 0x26CCD2, `call 0x207D50` -> `call hide_ui_lobby`): `engine_binded_action(binder, 2, key, the place)`; for 49h again with kind 1 and a place of its own; 19h with the movie [[ebx+690h]+108h]+4 -> `engine_movie_invoke(movie, "root.toggle_interface", 0, 0, 0)`, the return address 0x26CCAE (`lea ecx,[esp+28h] / call 0x2AFA70 / mov al,1 / ... ret 0Ch`, the path after 0x1FDD70, which pops its five arguments: the same esp), `ret 4`; else, with the movie, `root.interface_hidden` into a GFx value of ours (a bool at +8, as the function reads has_active_window's at 0x26CC06; nothing to release): true -> the return address 0x26CDD2 (the key to the movie through 0x1FDD70, al 0; past the window keys' actions and F6's Play, `cmp esi,40h` at 0x26CDA2); anything else returns the first answer.
- **The lobby movie** (`LobbyMenu.toggle_interface`): the interface is the root, hidden in one step (`visible`). What the game put on the stage is in the root: `makeStageLayer` (before `init`) makes `_stageLayer`, the root's last child at the stage's scale (1/scaleFactor; kept last by `addChild`, `addChildAt` and `setChildIndex`), holding `_layers` (the front, top (messages) and top2 containers, the wheels, the loading screen, the fades; the right-click menu, `SrvContextMenu.registerStage(stage, _layers)`; CLIK's popup canvas, `PopUpManager.layer`) and over it `_overlay` (the tooltips' container and CLIK's drag canvas, `DragManager.init(stage, _overlay)`): no polling, nothing of the interface on the stage beside the root. First an open right-click menu is closed (only when open: `SrvContextMenu.hide` with none ever opened threw on `removeChild(null)` and nothing was hidden, the owner's test of 64ce3ce7) and the item cards (on Scaleform's topmost level, which is drawn whatever the parents' visibility, to be above the windows). `enable_element` does it structurally now: the exe's lobby state (`lobby_menu_state`, vtable 0xA0CBF4, slot 1 0x2A3EA0, at every entry of the lobby) calls it with `root.statusPanel.btn_off` and `btn_settings` and true (0x2A3F22), a match's loading (0x220400) with false; with true it put the two buttons on the topmost level (above every modal: a message's dim, the results, the wheels) and, through its RENDER handler, the tooltips, the drag canvas and the tutorial's highlights, and the corner buttons stayed on the screen with the root hidden (the owner's test of 335343b6). Now with true it moves the two buttons into `_overlay`'s `_corner`, placed as the status panel is (`placeOverlay`, again after each of the panel's layouts: `StatusPanel.LAID_OUT`), and with false back into the panel at their index; any other element (the tutorial's) is ignored. `_overlay` holds, bottom to top, `_corner`, `_cards` (the item cards, placed as the root is: no longer on the topmost level, so the tooltips are above them), the drag canvas and the tooltips: above every modal, inside the root. The tutorial's private test functions (testDragTutor, testPlayTutor, testAmmoTutor, testAmmoTutor2, testFactionPreTutor, testFactionTutor, testCloseSlide, showSlideOnVs, testTutorComplete) were never called and are gone; the functions the exe still names (show_slide, close_slide, highlight_element, clean_highlight, highlight_inventory_items, set_sybsystem_active, show_tutorial_complete_message) stay. Two KEY_DOWN listeners on the stage, priority 100, capture and target (the target is the stage when nothing has the focus), show it and stop the key, and two KEY_UP listeners stop that key's release once (a message box hidden with the interface keeps the focus and acts on Enter's release: MessageAcceptBase, MessageBox, MessageEnterName; SquadList on Backspace's); a new press of that key or a match found (the exe passes no key then, 0x26CBCE) clears a release never seen; `interface_hidden` answers the exe; `has_active_window` says true while hidden (the exe's Esc then calls `close_active_window`, which shows it); `get_mouse_over` false while hidden; a match found (`set_mm_sync_state`), the loading and the results show it.
- **What changes:** F11 in a match hides the hud, crosshair, minimap and markers until F11 or the kits; F11 in the lobby hides the lobby's interface until a key. Rendering and input only, no simulation change.
- **Checked:** `selftest_026g.py` check 62 and the call shapes; `check_hide_ui_026g.py` (Unicorn): 16 match cases, 28 lobby cases, 5 of the options (README patch 62). **Not run:** a game: that show_ui's hide leaves nothing of the hud (the hit marks and blood effects are the hud movie's, LIKELY), that the player icons' movie is +20Ch (LIKELY: initialize_resources' third movie, the exe's names in that order), that a stage child of the lobby keeps its own `visible`, and that Scaleform's capture listeners run as Flash's.

### 3.55 The kill feed shows a kill through a wall, by a ricochet and by pain (written 2026-10-25, README patch 67, the next release's revision; the rules: `kill-feed-icons.md`) — PROVEN in the code, the three sites run with Unicorn with the game's own part lookup; tested in game by the owner, 2026-10-25 (before the explicit melee test)

The owner: "when a character is killed from pain, the character should get <weapon> <white painkiller> icon"; "when through a wall: <weapon> <wall shot> icon (available in last patches)"; then yes to retail's ricochet icon.

- **The kill event** (PROVEN). `base_player::hit_impl` (0x2D9B90) runs the kill path once the dying flag (+33Dh, set by `on_affect` 0x2DA480 for the death affect of an empty body, head, pain or infection pool) is up: `generate_killed_event` (0x2DA170; esi the victim; stdcall: the time, the killer's place, the hit's bone name, the hit's damage source, the bullet `[ebp-4]` of hit_impl, from `[hit+20h]`'s vtable 0, `ret 14h`; 0x2D9EFC..0x2D9F15). It takes a node of the world's events (`world+12740h`, 0x2D43B0: +0, +4, +8 zeroed), writes the victim (+0, place +114h), the killer (+1), the weapon's icon (+2: the bullet's damage parameters' +50h when not 0, else the damage source's +224h) and the cause icon (+4), type 0 (+18h), and queues it (0x2D0A60; eax the node, edx the world). The cause icon: 3 for no killer or the victim himself; else 1 when the bone is `brain` or `face` (0xA1067C, 0xA10714) and the damage is not the weapon's melee (`[bullet+40h]` the weapon's +53Ch); else 0. 2 (a drop) and 4 (a fist) have frames in the movie but are never sent.
- **The hud** (PROVEN). The world's events are played by frame (0x1FB660, the list from +12744h); the hud's handler (0x23B5F0; edi the node) gives type 0 to `game_world_ui::on_player_killed` (0x237C70: the hud, victim, killer, weapon icon, cause icon, each a byte widened; `ret 14h`), which makes the description object (action_id 1, or 2 when the killer is the victim; who_name, who_team, victim_name, victim_team, object_icon, extra_icon as a GFx int from the fifth argument's first byte alone, `movzx eax,byte [esp+104h]` 0x2380EA, mastery_icon 0) and invokes `root.add_log_message` (0x2381A5). `CombatLogItem` shows extra_icon's frame (value + 1) after the weapon: 2 headshot, 3 a red drop, 4 a skull, 5 a fist; one cause, no other icon.
- **The pools** (PROVEN). The damage model is the player's +2E0h; its parts a list at +108h (first node +110h; a node's next +0, name +80h, health +0A0h, max +9Ch), found by name with 0x2E58B0 (eax the list, ecx the address of the name's pointer; eax the part or 0; keeps ebx, esi, edi, ebp), as hit_impl finds `pain` (0x2D9C3D). Health is clamped at 0 (pain-limbs, re-kit damage notes), so an empty pool's bits are 0 and a live one's are above 0 as an int.
- **The bullet** (PROVEN). +84h counts its trajectory's segments past the first: 0x32EE20 (`inc dword [esi+84h]`, then the new segment's start) is called by try_pierce (0x32D960, at 0x32DE2C, after the hit object's hit and the bullet's slowing) and by try_reflect (0x32DE40, at 0x32E335); +88h counts the reflections (`inc byte [ebx+88h]` 0x32E33A, at most 2). Both are zero at construction (0x32BB1B) and serialized (0x32BFFC). The killing hit happens inside try_pierce before its own increment, so at the kill +84h counts the pierces and reflections before it (a wall, a prop or another player pierced), +88h the reflections.
- **0.69d0, the movie** (PROVEN, its hud.swf, resources.43.db of the 0.69d0 build; the base 0.69 volume's hud and every earlier build's, 0.27d to 0.46c2, have none of it). `CombatLogContainer` maps four flags of the description, `ricochet_icon`, `penetration_icon`, `hipfire_icon` and `blind_kill_icon` (1: shown), to `log/icon_<name>.png`; `CombatLogItemRenderer.makeLayout` places the weapon, then blind_kill, hipfire, penetration, ricochet, then extra_icon, then the victim. No pain icon.
- **0.69d0, the exe** (PROVEN statically: `game/binaries/x64/survarium.exe` of the 0.69d0 Survarium.zip, image base 0x200000000, x64, unpacked; no earlier exe we have names the flags). The bullet keeps the 0.26g counters as bytes: +68h its segments, one more in `change_trajectory` (0x20039AA10, `inc byte [rcx+68h]`), called by try_pierce (0x200399F00, at 0x20039A546, after an object's or a player's hit and for static geometry alike: no material or character check) and by try_reflect (0x20039A590, at 0x20039A9BC, then `inc byte [rsi+69h]`); +69h its reflections (at most 2, `cmp byte [rdi+69h],2` 0x200399E15); +68h capped at 30 (0x200399EE9). try_pierce copies them into the hit (0x20039A17F: hit +0ADh = +68h, +0AEh = +69h; +0ACh the melee flag) before its own increment. hit_impl's caller of generate_killed_event (0x200303B19) passes penetration = segments and no reflection, ricochet = segments and a reflection; generate_killed_event (0x2003046B0) writes the event's +9 (1 penetration, 2 ricochet, ricochet first: `cmovne` at 0x200304B68) and clears both for a melee hit or when there is no other killer (0x200304A80..0x200304AC3); the hud's handler (0x2001A97E6) passes +9 to on_player_killed (0x2001A4BD0), which sets `penetration_icon` for 1 and `ricochet_icon` for 2 (0x2001A4E53, 0x2001A4E80). So 0.69d0's marks are, for a shot and someone else the killer: ricochet when the bullet reflected before the killing hit; else penetration when it pierced anything (a body included). INFERRED only: that 0.69d0's try_pierce is reached for a player's body as 0.26g's is (its object path, 0x200399F69, is the same shape).
- **The patch** (`KILL_FEED_HOOKS`, `KILL_FEED_ARGUMENT`; kill_feed_026g.asm in the arena's kill_feed.code): at 0x2DA3D1 (`mov [eax+4],bl / mov edx,[esi+120h]`, INLINE) `call kill_feed_event` + four nops: +4 the cause icon, +5 the flags (0.69d0's rules, for ebp not 0, the cause icon not 3 and generate_killed_event's melee flag `[esp+14h]` 0 (0x2DA2D7; `[esp+20h]` in the hook): 4 for `byte [ebp+88h]` not 0, else 1 for `[ebp+84h]` not 0; 2: the pain part's health 0 or less as an int, the body's and the head's above 0), edx the world; at 0x23B6F0 `movzx edx,byte [edi+4]` -> `movzx edx,word [edi+4]` (the fifth argument carries the flags in its second byte, which on_player_killed never read); at 0x23814F (`mov edx,[esp+30h] / mov ecx,[esp+2Ch]`, INLINE, before mastery_icon) `call kill_feed_row` + three nops: SetMember (the description's interface vtable +14h, as the site's own calls) of `penetration_icon`, `ricochet_icon` and `pain_icon`, GFx ints 0 or 1, then the two moves. The hud movie's `CombatLogItem` shows `CombatLogWallIcon` (0.69d0's icon_penetration.png), `CombatLogRicochetIcon` (0.69d0's icon_ricochet.png) and `CombatLogPainIcon` (a white lightning bolt for pain shock, drawn by make_icons.py) after the weapon, before extra_icon, for a kill or a suicide row; the build adds the three bitmaps (`flash/hud/bitmaps/`, `tools/actionscript/flash_tree.py`).
- **What changes:** the kill feed's row only. The flags are read from the simulation's state (the bullet, the pools) in every game's own run; the node's +5 was zero and is read by the hud alone; nothing a match computes changes (no `simulation_changes` row).
- **Checked:** `selftest_026g.py` check 67; `check_kill_feed_026g.py` (Unicorn): the event in 26 cases (a bullet death, a pain death, one hit emptying pain and body or pain and head together (no pain icon: the owner, damage wins), a headshot through pain, pain all but empty, a toxic death, through a wall, a ricochet, pierces and a ricochet (the ricochet only, as 0.69d0), a ricochet then a pierce, a ricochet to pain, a ricochet with no killer (none), melee hits with a straight bullet, with segments and with a reflection (none) and by pain (pain only), through another player, a wall with no killer (no wall), a headshot through a wall, a wall and pain, no bullet, no damage model, the parts in another order, no head pool), the handler's argument and the row's members for each, against the original. **Tested in game by the owner, 2026-10-25** ("works nicely"); the explicit melee test (the event's melee flag) came after that test and is checked with Unicorn only.

### 3.56 A fall's speed counts the time it fell, not the steps it took (written 2026-10-25, README patch 72, the next release's revision; the rules: `fall_damage.md` "Split ticks") — PROVEN in the code, step_down's free fall run with Unicorn; not run in a game

The owner, 2026-10-25: "the fall damage problem is back… it seems to be something stacking up"; "you can now die from falling 1 meter".

- **The cause** (PROVEN). `game_world_core::tick_events` (0x2D21E0) ends each step of the world at the next 50 ms boundary or at the next input's time (+1BCh of its node), whichever is first. A precise input (a change of the fire bit at an off-grid time, sent as 0xDD; `match.md` §5.2) is such a time, in every game alike, so the tick it falls in is stepped in two parts, and each further one cuts it again. Each step ticks the physics (the updater 0x2D1D00 -> `bullet_physics_world::tick` 0x75550: `stepSimulation(ms x 0.001, 3, 1/60)`, whose `updateActions` (0x9B810) runs once with the whole dt). `bullet_character_controller::updateAction` (0x7B730) runs `player_step` (0x7BDA0) for dt = 0.05 (+2C704h, the constant the constructor writes at 0x7B4A1), or for any other dt when the body moved since its last step (+0B0h against m_last_pos +50h), as a falling body has. player_step moves the body dt / 0.05 of the step it computes (0x7C734), but step_down's free fall (0x7E6E6..0x7E75C) took gravity x 0.05 off the velocity at every call. A tick in k parts so gave a falling player k ticks of speed: 0.49 m/s more a part, and a landing (on_physical_controller_landing 0x2D8220, the velocity's vertical part) as from a fall k times higher. Deterministic: every game cuts the same ticks, so nothing desyncs.
- **Not the cause** (PROVEN). The history: the controller's velocity, flags and m_last_pos are in its serialize (0x7F7F0, `m_fall_and_slide_velocity`), inside base_player::serialize (0x2DAF60), which game_world_core::serialize (0x2D2570 -> 0x3218E0) writes into each history item; deserialize (0x7FB10) reads them back and base_player::deserialize then sets the body's transform (0x7F6D0). A frame's step past the newest item restores that item first (game_world_core::move 0x2D3568..0x2D357A), so a frame's partial step never stays. No real time: gravity's dt is the constant.
- **The patch** (`FALL_GRAVITY`; in place, two sites): the free fall takes xmm3 = min(dt, +2C704h), dt read from player_step's frame (step_down's saved ebp, +8: step_down's only caller is player_step, 0x7C4F6; both start `push ebp / mov ebp,esp`), for the three products by xmm3 that were the tick's. 0x7E6E6: `lea eax,[ebx+2C704h] / movss xmm0,[eax+4] / jmp 0x7E74C`; 0x7E720: the velocity's three updates through eax, then the dt load (`mov ecx,[ebp] / movss xmm3,[ecx+8] / minss xmm3,[eax]`) and `jmp 0x7E6F6`. 0x7E6F6..0x7E720 (the three products, with the up axis's three relocated addresses) are the original's. eax and ecx are written at 0x7E762 and 0x7E75C before any read. No base relocation under a site; no branch aims inside one.
- **What changes:** a tick stepped in parts adds one tick of gravity in all; a whole tick's dt is the constant itself (`50 x 0.001f` as a float), and minss gives the constant back, so whole ticks are the original's bit for bit. A simulation change (`simulation_changes.tsv` `next` row).
- **Checked:** `selftest_026g.py` check 72; `check_fall_gravity_026g.py` (Unicorn): step_down from its entry on a made-up controller (the sweep finds nothing), 40 whole ticks bit for bit the original's, ticks of 20 + 30, 5 x 10 and 7 + 43 ms one tick of gravity in all (the original: 2, 5 and 2), a dt over the tick one tick, the velocity's other parts and the saved registers kept.

### 3.57 The baked camouflage and decal textures are kept, and baked or loaded once while asked for again (written 2026-10-25, README patch 70, the next release's revision; the rules: `baked-textures.md`) — PROVEN in the code and in the owner's log; the sites run with Unicorn; not run in a game

The owner's report (2026-10-25, revision 33): short freezes in matches at ~100 fps. The owner's running game's log (`Survarium_sheep.log`, 14:55..15:11): bursts of "camouflage/decal cook [ bake …, compress … ]" in matches (14:56:30, 15:00:14, 15:01:17, 15:01:29, 15:01:42, 15:04:12, 15:05:42, 15:06:54, 15:07:12, 15:07:26), 6 to 51 bakes each, 0.06 to 0.4 s of them back to back. Each is a new file in `streamed_textures`, its mtime the burst's second. That log has no "remove file" line.

- **The folder is deleted at every start and exit** (PROVEN). `survarium::game::game` (0x1E9070) at 0x1E9351..0x1E9455 and `game::exit` (0x1EC730) at 0x1EC74D..0x1EC832 convert `user_data/streamed_textures` to its physical path and call 0x1E8DA0: SHFileOperationA (delay import 0xAEFE78) with wFunc 3 (FO_DELETE) and flags 414h (silent, no confirmation, no error UI). The baker's list lives only in memory (the static 0xA264E80, set up by 0x12CCE0: list 0xA2650B0 begin, end, capacity end 0xA2AE0BC, storage 0xA2650BC). So each game bakes every item it sees once. The log agrees: all 141 files are from this game (14:55 on), and the first bake's "GetDiskFreeSpaceExW error: 2" is the folder not being there yet (remove_unwanted_files 0x131F90, at 0x13207A).
- **Within a game the list works** (PROVEN). "%s, new id = %u" (0x131E53) is check_loaded_baked_texture's (0x131B40) good load, with the age renewed: a cache hit. The second match (15:10:48) loaded ~200 textures from the folder and baked none.
- **Duplicate bakes** (PROVEN). translate_query (0x12D1D0) looks the path up (0x131ED0) and bakes when there is no record. process_compression (0x12EC40) pushes the record (0x132640, at 0x12F3F2) only once its bake is done, so every query of the path before then bakes it too. The log: 15:06:54 baked 18 textures into 6 files, 15:00:14 12 into 6, the minute 15:01 51 into 21; the first match 115 into 62. A place has a player object for each of its three kits (section 3.34). #400 (revision 32, server only) gives a new account three kits wearing the same seven items: a newcomer's three objects bake the same textures three times.
- **The type queries** (PROVEN, the diagnostics' signatures). on_baked_texture_loaded(queries_result&, camouflage_decal_texture_type_cook_parameters*, render_surface_instance*, query_result_for_cook*) and process_compression(…, render_surface_instance* (stack arg 5), …, decal_texture_type (arg 9), …) put the texture into the surface's slot of its type (surface+4×type: 0x12C6D0..0x12C760, 0x12F0E0..0x12F168). They give the query a resource of 108h bytes (0x12DE30 on the allocator [1F1D960h], 0xE4F90) through 0xF0080 (edx the query; the pointer, 0x21E76C8, 108h; `ret 0Ch`) and finish it: finish_query_impl 0xF0D00 (stdcall: query, result, 1, 0; `ret 10h`; results 1 error, 2 postponed, 3 success, 4 requery, 5 out of memory). The "cook of '' [class 107] failed" lines are fresnel queries of surfaces with no `t_fresnel` (0x12DA01).
- **The patch** (the Rust patch bake_cache, written 2026-10-25 as bake_cache_026g.asm and .c, ported 2026-11-05: `rust/patches/src/bake_cache.rs` and `.toml`, over `vostok::baker`, `vostok::files` and `vostok::crc32`; seven lohooks of `sites_026g.tsv`; and `BAKE_CACHE_KEEP`). A lohook's span is replayed, so none holds a relative call: each site is next to the asm's call.
  - `bake.game_start` 0x1E944E `lea eax,[esp+470h]` (before the delete's `call 0x1E8DA0`; exit `kept` 0x1E945A, past the call) -> on_game_start. It reads the folder's `srp_baked_textures.txt` and the game data's patches (`..\\..\\resources.db.patch_*`, the names the mount writes, each one's header and file table into pages of our own, VirtualAlloc, given back after; `bake_cache/inputs.rs` walks the table as `resources-db` does and hashes the files under `textures/`, `models/`, `material_instances/`, `shaders/` and `gameplay/items/upgrades/`). If the stamp says "Skhid baked textures, format F, inputs H" for this build's BAKE_FORMAT and the fingerprint of the patches (until format 2, 2026-11-11, also "revision 54" when no patch past 54 had such a file: then stamped again), each `*.dds` that is a whole DDS ("DDS ", header 124, DXT1 or DXT5, the file 128 + its linear size) goes into the list as a record (path `user_data/streamed_textures/<file>`, CRC 0, its size, an age; the list's bytes grow by it), at most 512 files and 896 MB (512 MB until 2026-11-09, which deleted half of a 20-player match's 0.9-1 GB folder at every start; remove_unwanted_files 0x131F90 trims the list's bytes, +4923Ch, past 1 GiB, 350 MB or 50 MB as the disk's free space goes, oldest first); the rest are deleted. Otherwise: the stock delete, then stamp makes the folder and writes the stamp (none when `..\\..\\resources.db` is not there: the game data not known). A line to `srp_patches.log` says which. Until 2026-11-09 (revision 54) the stamp named the exe's revision byte (0x380866), so every release deleted every player's folder.
  - 0x1EC832 (game::exit's delete): a 5-byte nop.
  - `bake.check_crc` 0x131C90 `cmp eax,[edi+114h]` (replayed) -> on_check_crc: a record of CRC 0 takes the CRC loaded, then the compare.
  - `bake.lookup` 0x12D4C5 `lea edx,[esp+1B8h]` (before `push edx / call 0x131ED0`; exit `not_baked` 0x12D42D) -> on_lookup: lookup registers the first query of a path as its owner (with its surface and type). A later query of the same path and type, while the owner is listed, becomes a waiter: it takes a reference to its model instance (parameters+790h, count +0D0h) and leaves translate_query at 0x12D42D, unfinished, with no look-up and no bake. 0x12D42D is translate_query's own end after a refused query: the surfaces' list emptied, its own reference released, `ret 4`.
  - `bake.baked` 0x12F194 and `bake.loaded` 0x12DDB9 `push eax / mov eax,108h` (after `mov ecx,0AC3334h / call 0x420789`, whose immediate is relocated) -> on_baked / on_loaded, once the texture is in the owner's slot. take takes the owner out of the table if the texture is in its surface's slot of its type. Then, for each waiter: its slot gets the texture (count +4 up, the old texture released through 0x3BEE00); its query gets a resource as on_baked_texture_loaded makes one (0x12DD53..0x12DE0E's sequence) and is finished with 3; its reference is released (0xE0210 at zero). Then the replayed span.
  - `bake.finish` 0xF0D00 `push ebp / mov ebp,esp / and esp,-8` (exit `done` 0xF0E6C, its own `ret 10h`) -> on_finish: with owners listed, a finished query that is an owner is taken out. If it has waiters: the function, then each waiter's query made again (translate_query, its cook), then its reference released. Every other query: the function at once (the span replayed, then 0xF0D06). The owner's own finish is made through 0xF0D00 again, which lets it through (it owns nothing then).
  - The tables: 64 owners, 192 waiters, 16 per owner, behind a `vostok::Lock` (no game call is made while it is held). An owner still listed 10 s after its look-up (GetTickCount, import 0x870090) is taken over, waiters and all, by the next query of its path: a guard for an owner that never ends (none is known).
  - The CRC (the owner's live game, 16:37:47: a 0.4 s stall in a 9-texture bake burst, almost all in 0x42050's loop): 0x42050 (eax &the CRC, edx the bytes, [esp+4] the count; `ret 4`; 43 callers, among them process_compression at 0x12F340 over every baked DDS and the loaded resource's CRC 0x3C0F70 at 0x3C0FF0 over every file read) is a byte a step, `crc = T[(crc ^ b) & 0xFF] ^ (crc >> 8)`, T at 0x225FD68 made by 0x1C210 from 04C11DB7h reflected (EDB88320h); the callers do the start and the end. `crc32.step` 0x42050 `mov ecx,[esp+4] / push edi` (exit `done` 0x4207E, its own `ret 4`) -> on_crc_step: `vostok::crc32::update`: from 128 bytes, where CPUID 1 has PCLMULQDQ (ECX bit 1) and SSE2, four lanes of 16 bytes folded 64 bytes a step with carry-less multiplies, then reduced to 32 bits by Barrett (Intel 2009; asked once, kept in a static); else, and the bytes past the last 16, eight bytes a step through eight tables made at build time from EDB88320h, the rest one at a time; [eax] the new CRC, ecx it, edx past the bytes, the others kept, as the original. Unicorn: 32 buffers of 0 to 10 MB from starts 0 to 3 past a dword with random CRCs give the original's CRC and registers on a Penryn (no PCLMULQDQ: sliced) and a Westmere (folded); 0.48 and 3.25 instructions a byte against 11. The texture streamer's check of an archive mip (texture_mip_cook::on_dds_body_ready 0x3DD4A0: when the descriptor's +13Dh is set, the body's CRC through 0x42050 at 0x3DD515 against +140h, the fatal "Resources archive is corrupted" on a mismatch, under the cook's lock +20h) is one of the step's callers too. Not done: check_loaded could trust a record's CRC and skip the read's; it would lose the check against a file another game (the replay viewer) rewrote or a damaged one, for what is now a third of the cost.
  - The stamp after a delete (stamp): every `.dds` left is deleted one by one, and with one left (held open by another game) the folder is not stamped, so the next start deletes it again.
  - Held textures: a load's texture shared (on_loaded) is also held for the game: its count +4 one up, its path's record size counted, at most 256 textures and 256 MB, the least used let go (Texture::release: the count down, 0x3BEE00 at zero, as 0x12C6D0). lookup answers a held path with the texture: on_lookup completes the query at once (the waiter's sequence) and leaves translate_query at 0x12D42D. Why: the owner's log (15:39:59 match) reads one player's `renesanse_heavy_com_tank_01_torso_s1{d,n,s}` from disk again at 15:40:43, 15:40:57 and 15:43:59, once per respawn: the player's model is built again, and the old instance's textures went with it.
- **The bake's GPU round trips** (read from the code 2026-11-05, not measured in a game; the plan: `baked-textures.md`, "Not done"). Every wait is a `res_texture::map2D` (0x3D0F80: ID3D11DeviceContext::Map, vtable +38h, D3D11_MAP_READ, its second argument's byte the flag 100000h D3D11_MAP_FLAG_DO_NOT_WAIT) with the byte 0, after a Flush (vtable +1BCh):
  - on_textures_loaded (0x12E510): Flush 0x12E987, then render_bake (0x131590: the layers and render_decal_occlusion 0x1307B0 into the result_struct's 2048x2048 targets, R8G8B8A8_UNORM, made at 0x12C7E1..0x12C956; a Flush at 0x131A16), its CPU time the float argument 10 of process_compression.
  - process_compression: a staging w x h, format 1Ch, usage 3 (create_texture2d 0x12EEBB), copy2D of the target's w x h corner (0x12EED5), Flush 0x12EEEF, **map2D 0x12EF02**, malloc w x h x 4 and memcpy of the 16 MB (0x12EF5A), Unmap (vtable +3Ch, 0x12EF79). The "bake" time is all that plus argument 10.
  - The "compress" time is gpu_dxt_compressor::compress (0x11F3F0, call 0x12F006). It uploads those bytes again as level 0 (create_texture2d with initial data, usage 0, 0x11F46D). make_mips (0x11F8B0) draws levels 1..9 into new targets, with a Flush each (0x11F9C4). Then compress_mip (0x11F590), for each of the 10 block levels (block_mip_count 0x11F280: down to 4x4 texels), makes a block target and a staging (R16G16B16A16_UINT for BC1, R32G32B32A32_UINT for BC3). Each level then draws, Flushes 0x11F71C, copies 0x11F738, **map2D 0x11F763**, and memcpys its blocks into the DDS (header by write_dds_header 0x11F350).
  - After the timers: the texture the surface gets is made from the DDS bytes (create_texture_from_memory 0x3BD030, by name, then on_texture_loaded_res_impl 0x3BD120), then the CRC (0x12F340) and the save (0x12F2E4).
  - The engine already polls: hw_hiz_occlusion_manager::quary_and_get_results_if_ready (0x1D7E30) calls map2D with the byte 1 (0x1D7E60) and takes a 0 for not ready (0x1D7E72).
- **Patch 121, the bake not waited for** (written 2026-11-05, reworked 2026-11-08 after its in-game measurement gave nothing, and 2026-11-09 after the second version's postponing ran the resources helper arena out in a burst; the Rust patch bake_async over `vostok::bake_gpu`; README patch 121; the rules: `baked-textures.md`, "Bakes off the GPU's clock") -- the sites run with Unicorn; not run in a game. Process_compression's frame (S = ESP after its prologue, arguments from S+600h): S+8 the saved EBP (on_textures_loaded's frame, its only caller 0x12EA0D; its [ebp+18h] the bake's parameters, +790h the model), +10h a texture holder (stale from 0x12ED0F), +18h the DDS, +1Ch the target (a reference), +24h width, +38h the log object's flag (BL at 0x12F52C), +3Ch height, +40h the bake's ms, +50h..+5Ch the timer (0, 0, its QueryPerformanceCounter start); arguments 1 cook, 2 query, 3 the result_struct (read before 0x12EEA1 only), 4 the DDS size, 5 surface, 6 the parameters' copy (+13Ch its name), 7 a pair and 8 a value create_texture_from_memory gets, 9 the type, 10 render_bake's ms; EAX &{width, height}.
  - **Finish results** (PROVEN, finish_query_impl 0xF0D00 and its callees): 2 (postponed) at 0xF0F59 only stores +104h (unless +2C0h's 200000h, finished, is set) and goes on as any result to 0xF0E42: the cook by class (0x102CD0, its +18h bit 8 a translate cook) sends a translate query to finish_translated_query 0x109BD0 (set_deleter 0x109AA0; a save at +0E0h goes to the save list, else the guard +2D8h down) and at 0 on_created_resource 0x103140: a result 4 (requery) clears +100h, sets the guard 1, clears +2C0h's 4100h and pushes the query again (push_new_query 0x103D10, SetEvent [1B5A678h]); any other, 2 too, goes to the created list. So 2 ends a translate query unanswered and nothing asks again; 4 makes translate_query run again from its start. 0.10b agrees: finish_translated_query asserts 2 away, and 2 is a create_resource cook saying it finishes later. The second version made a postponed bake's query again with 4; in a burst those requeries (translate_query and its texture queries again) piled up until "out of memory in arena 'resources helper allocator'" (2026-11-09). Nothing uses either now: a bake is never put off.
  - The second version's `bake.draw` 0x12E909 (on_textures_loaded with each check passed, before the draw; exit 0x12EB1C, the failed bake's end past its finish_query: 0x29C40 destroys the parameters' copy [esp+80h], [ebp+0Ch]'s texture let go, `ret 18h`) put a bake off there; it is not a site any more.
  - `bake.issue` 0x12EEA7 (`mov esi,[esp+24h] / push 0`, the staging's create): a place on the GPU, one of 8, the thread's whose bakes are on it (none on it: any thread's; another thread's bake meanwhile: the stock path, logged). With all 8 taken, the oldest bake is completed first, here (its last staging asked with the no-wait byte, then read back, waiting if the GPU has not done it, and its tail run as at a dispatch, a nested process_compression), and the new bake takes its place. Then the frames are read once into the job (the extent, the type, the model by the saved EBP, the pair, the name, the cook, the query, the surface, the target, the size, the value, the draw's ms) and argument 2 cleared (the query is the job's; the `issued` exit does not read it). Then 0x11F3F0's sequence from Rust: block_mip_count, data_size (with the header and the last byte inside the DDS size, else the query failed), level 0 created as the compressor's (create_texture2d usage 0, one level, format 1Ch) with no initial data and copy2D from [esp+1Ch] (none: the query failed, never tried again), write_dds_header into an 80h header of ours (linear size data + 1), backend::reset (0x11B740, EDI [2260490h], as 0x11F4D7), make_mips, compress_mip per level with a cursor that counts places from 0 (no DDS yet; readback keeps every level, so it is never written through), then ID3D11DeviceContext::Flush (+1BCh) for the last copy (compress_mip flushes before each, 0x11F71C, so the last copy 0x11F738 was not); [esp+10h] 0, exit `issued` 0x12F561 (the epilogue releases +10h and +1Ch, `ret 28h`).
  - `compress_mip.readback` 0x11F754 (`push 0 / lea ecx,[esp+48h]` before map2D 0x11F763), during that compress only: ESI the staging (a reference taken), EBX the blocks wide (entry ESP+16's low byte holds the BC3 flag from 0x11F5D0), [esp+38h] the blocks high, [esp+40h] the format, [esp+30h] &the cursor: the level's offset noted, the cursor moved by its bytes as 0x11F863 does, exit `kept` 0x11F871 (past the Unmap: the staging's reference and the target released, `ret 20h`).
  - `resources.dispatched` 0x1024FA (resources_manager::dispatch_callbacks' common end `pop edi / pop esi / pop ebx / mov esp,ebp`): a pass on the bakes' thread, one at a time; the oldest bake's last staging asked with map2D's no-wait byte; done: the DDS allocated (mt_allocate 0x1C6A0, the allocator 0xA8001C; none: the query failed), every level mapped (D3D11_MAP_READ), its rows copied at the staging's pitch, ID3D11DeviceContext::Unmap (vtable +3Ch, the engine library's `com` kind, with the context the map used), then `engine_process_compression` with the job's copies; done bakes while the frame's 1.5 ms last, the others keep their place for the next frames, oldest first, a bake completed for its place counting in the frame's time too (the 1 s fallback and game::exit not budgeted). On a thread that does not tick frames (or before the first frame) the pass completes every bake of its thread, waiting where the GPU has not done it, before the dispatch ends: in the 2026-11-09 run the bakes' thread dispatched only while its callbacks came, and its last bakes stayed on the GPU up to ~65 s. The dispatchers read: engine_world::tick dispatches three times a frame (0x13CE0, 0x13D0E, 0x13D1F, each 0xE5AB0 -> 0x102370 when [1F1D688h] is set); the cooker thread (0x1BE60) waits at most 300 ms on 0x1B5A688 (push 12Ch, 0x1BEA0) and then dispatches (cooker_thread_tick 0x103380, 0x103398); the baker's translate thread is its static constructor's (0x12CCE0: +10h -1, +14h GetCurrentThreadId, 0x12CD1B). Which thread bakes is not read yet; the log names it.
  - `engine.tick` 0x13CA0 (engine_world::tick's start, `push ebp / mov ebp,esp / and esp,-8`; 0.10b's engine_world::run calls it once a frame; its dispatch_callbacks 0x13CE0, the render world's ticks [esi+2C8h] +0 and [esi+2C4h] +8): a new frame's budget, and its thread noted as the one that ticks frames (its bakes wait for the budget; any other thread's end with their dispatch). apc's wait loops call dispatch_callbacks with no tick: a frame 100 ms old counts as ended.
  - `bake.resume` 0x12EC57 (`mov esi,eax / lea eax,[esp+40h]`, the prologue done), for that call only: +18h our DDS, +1Ch 0, +10h 0, +24h, +3Ch, +38h 0, +40h the issue's ms, the timer started at the readback and its scale +60h (with +64h) 1.0 as the prologue writes them (0x12EC73, 0x12EC79: elapsed_ticks 0x1B7B0 multiplies by [esi+10h]; elapsed_ms 0x106A00 divides by the thread's ticks a ms, fs:[2Ch]); EBX 0 (no RGBA), ESI &the timer, EDI the DDS, EBP the type; exit `tail` 0x12F00B.
  - `bake.save` 0x12F2D8 (`mov byte [esp+5F8h],2Fh`, then 0x12F2E0 `mov [esp+2Ch],ebx` and `call 0x109ED0`): for our DDS (EBX), allocate_save_descriptor (0x109F30, ECX's and EAX's paths) with +0 the DDS, +4 its size, +8 1 (the destructor 0x10A050 frees it, MT), the bytes' data and the '/' written, EAX the descriptor, exit `made` 0x12F2E9. make_save_descriptor (0x109ED0) copies the bytes into MT (mt_allocate 0x1C6A0 with the allocator 0xA8001C) and sets +8 1: the copy is the only difference. allocate_save_descriptor gives 0 when MT refuses (0x109F75); make_save_descriptor would then write through it (0x109EFD) and copy to 0. So on 0, EAX 0 by `made`: the query's +0E0h is 0 (0x12F2FA) and finish_translated_query saves nothing; the DDS is freed after the tail.
  - `bake.free` 0x12F3F7 (`mov ecx,[esp+188h]`): EBX 0 for our DDS, so 0x12F40A skips the render allocator's free (0x12F41B).
  - `save.freed` 0x10A050 (save_descriptor::~save_descriptor's start, `sub esp,8 / cmp byte [esi+8],0`; ESI the descriptor; its one caller ~query_result 0xF1135 with [query+0E0h], after the device manager wrote the save; no branch into the span): a bake's DDS its +0 holds (owned, +8 set) is no longer pending. `bake.save` takes on at most 256 saves and 128 MB pending (64 saves until 2026-11-29: a cold load left 59 to 206 bakes unsaved at 89-96 MB, baked again the next match); past either, EAX 0 by `made` (no save, the DDS freed after the tail, logged). Why: 2026-11-09, MT at 99.3% after 458 bakes (774 MB of DDS) in 11 s, a crash; stock's per-save MT is the same (make_save_descriptor 0x109ED0 copies into MT with mt_allocate 0x1C6A0 and the allocator 0xA8001C; the same destructor frees it).
  - The cook line's "bake" (0x12F4DE..0x12F4E4, ESP S-24h): [S+40h] + argument 10 ([S+624h]), the issue's ms and render_bake's; Unicorn: 3.5 ms for a bake 3 s on the GPU. Issues (with the draw) of 250 ms or more are logged.
  - `game.exit_start` 0x1EC730 (game::exit's start, `push ebp / mov ebp,esp / and esp,-8`; the delete's branch at 0x1EC7AE / 0x1EC801 skips the old site 0x1EC82B when 0x1051E0 or 0x40F10 fails): every bake on the GPU completed waiting, on its thread (now, or at its next pass); bakes after it are the stock ones.
- **Nothing a match computes:** textures only. No `simulation_changes` row.
- **Builds:** without a server sha256 `d1c5510502230dda0e0362b30c588a81fe5c3928849d0687ef26cca292f97f94`, with `--server=skhid.link:1234` `f0538e3b2bf059e2248858f5a9e8dddcd5157c85a5ee1f495a558c5cc50dc7db` (the revision byte REVISION's, 33); the test build `--revision=34 --server=127.0.0.1:2234` `7144092fee48fdff7f3011693d284dbaaa769a156c8872d64b851a4241cfb03f`.
- **Checked:** `selftest_026g.py` check 70 (the sites' instructions in the original; the seven generated lohooks at their sites and exits; no relocation under them; no branch into them). The port (2026-11-05): `check_bake_cache_026g.py`'s 26 cases pass on the Rust build as on the asm's; the harness starts game::game at 0x1E944E (the folder's string at [esp+470h]) and runs the textures made through 0x12F194 / 0x12DDB9 to the allocation's call (the name pushed, eax 108h), and stubs GetCurrentThreadId (the Lock). `check_bake_cache_026g.py` (Unicorn 2.1.4) runs the sites from the game's code:
  - game::game, with made-up patches (file tables): a folder stamped with this format and the patches' fingerprint is kept and goes into the list; a file cut short is deleted; past 512 files the rest are deleted. A patch of item stats keeps it; a patch with a texture, a decal item or one that cannot be read, another format, other bytes, no stamp, or no folder: deleted and stamped anew. Revision 54's and 53's stamps: deleted (until format 2, 2026-11-11, revision 54's was kept and stamped again unless patch 55 had a texture). No resources.db: deleted, not stamped. The fingerprint is the check's own (Python) of the tables. The original deletes every time.
  - The game's own check_loaded: a kept file's first load is used and takes the CRC; a second load of other bytes is erased.
  - translate_query from 0x12D4C5: the original bakes for both queries of a path. In the build the second and third wait (out of translate_query by its own end, registers back); another path, another type and a 17th query go on.
  - process_compression's and on_baked_texture_loaded's sites: the waiters' slots, references, resources and finishes.
  - finish_query: an owner's error makes its waiters again; a texture not in the slot shares nothing and makes the waiters again at the owner's end; an owner past 10 s is taken over; any other query goes straight through.
  **Not run:** a game. The checks use stubs for allocation, the resource, set_resource, the finish's body and Windows (a made-up folder).
### 3.58 Blackout: a battery match with no interface, the players' markers on Tab (written 2026-10-24, the Rust framework's 2026-10-26; README patch 65, a prototype; the rules: `blackout.md`) — PROVEN in the code, the options read, the markers' feed, Tab and the input run with Unicorn from the game's own code before each site; not run in a game

- **Bands** (parked, branch `feat/blackout-bands`, the owner 2026-10-26: the release goes without
  them): a team colour painted into each torso's sleeve, carried in each player's profile; the
  findings stay in `tools/re-kit/v026g` (profile_skin_visual_cook's records, a part's material).
- **The flag** (PROVEN). match_options' +57840h (40h bytes) is the "Mode" string, only emptied
  (0x3183E3) and logged (0x27BD08); patch 63 keeps its numbers at +57860h, patch 65 "SRBO" at
  +57870h. The options are read for 0xE4 (process_static_match_info, its call at 0x27B928: ESI the
  options, which the call keeps; the reader {begin, cursor, size} its local at EBP-2Ch) and for a
  replay's chunk 1 (0x1F096C: the options the function's first argument, [esp+40h]; the reader its
  local at esp+14h). After either call the reader's cursor is where the options end: srp's block
  is read from there (patch 63 reads it inside, at the function's end 0x1F0F30, the same bytes).
- **The markers** (PROVEN in the code). The player icons' movie (`player_icons.swf`) is loaded with
  each game world (game_world::load, 0x1F8F69) and fed every frame by update_player_icons (0x23AA10,
  from update_ui at 0x23B207: create_player_icon 0x23BE57, the names 0x23C00D, the props 0x23B1C0).
  Its ids: a player's is his index (player::initialize_player_icon 0x1F29D0, 0x1F29E8); the
  match's objects' from 25h (initialize_match 0x235771.., update_player_icons 0x23AA83: their
  own list, each visible by team). The first Blackout build hid the movie at initialize_match's
  reset with root.hide_interface and the owner still saw a teammate's name and marker: LIKELY the
  hud then still held a movie that did not take it (the game world's own comes with it). So the
  forced state is told from the feed: at update_player_icons' start (each frame) the movies the hud
  holds are told it at a change of movie or state, and again while the Invoke answers 0. Forced,
  the player icons hide their objects' icons (ids from 37) and keep the players' as in a plain match
  (the teammates' always, an enemy's never; the owner, 2026-10-31: before, only while Tab was held).
- **Tab** (PROVEN in the code). game_world::on_keyboard_action (0x25CD00) asks the keyboard for DIK_TAB
  (0x25CD22, push 0Fh) at every key and passes it to game_world_ui::show_player_list (0x2384C0, esi
  the hud, its state +0BAh); Tab is no action of the binder. process_first_person_mode (0x241250,
  ebx the handler) builds the input's actions mask at handler+33Ch from action_present (0x242460)
  per action (bits 0..28: forward 0Bh 1, back 0Ch 2, rstrafe 0Eh 8, lstrafe 0Dh 4, jump 4 10h, fire
  26h 20h, reload 27h 40h, aim 28h/29h 80h, crouch 5/6 100h, sprint 7/8 200h, fire mode 9 400h, ammo
  type 0Ah 800h, wpn_1/2 1Dh/1Eh 1000h/2000h, quick use 39h..3Eh 4000h..80000h, breath 2Ah 100000h,
  use 35h 200000h, drop 36h 400000h, wheel 24h/25h 2000000h/4000000h, grenade 20h 800000h, melee 21h
  8000000h, spot 22h 10000000h) and returns through 0x2421B0 (its early exit at 0x241284 too).
  After show_player_list, `test bl,bl / jnz 0x25CF0D` (0x25CD39) sends every key to the function's
  end while Tab is down: patch 58's kit keys (0x25CD41) never get one. In Blackout the hook clears
  bl after the call's byte is stored (0x25CD28: [esp+14h], loaded at 0x25CD2C), so 1 to 3 reach the
  kits Tab shows and show_player_list still gets Tab (its +0BAh, so update_ui's list rows
  0x23B421, update_minimap_objects 0x238530 and patch 86's cursor are a plain match's: Blackout's
  Tab view has the list since 2026-11-09).
- **Use held through Tab** (PROVEN in the code, 2026-11-05; the owner's report: Tab during an
  artefact search froze it, and it stayed frozen after Tab). A use ends at the first tick whose
  input lacks Use: `artefact_container_core::use_execute` (0x31C780, every tick of a use from
  0x2D86C6) answers 0 when the user's actions +330h lack bit 21, and the use ends (vtable+40h,
  0x2D86D4). A new one starts only on Use's edge (apply_new_input 0x2D88B1..0x2D88DF: bit 21 clear
  before, set now, no use going). Blackout's filter took Use out at Tab's press (the acts) and kept
  it out after the release while E stayed held (HELD), so the search ended and E did nothing until
  pressed again; the hud's bar stayed at its last fill, since `set_using_info_message` (0x23A560)
  sends the prompt only when its id differs from the one it last sent (ui+334h), and the progress
  message (0x23A430) does not change that id: after a use the container's prompt is the one sent
  before it. Use is no longer one of Tab's acts (owner: Tab must not affect the collection); since
  2026-11-11 Blackout filters nothing of the input (`blackout.md`). A plain
  match never had it: the game world answers 0 for every key while Tab is down (0x25CF0D `xor
  al,al`), Tab binds only `send_to` (kind 8, the chat's; the player's handler asks kind 1, or 4,
  game+F544h), so E reaches `player_input_handler::on_keyboard_action` (0x23FE00) every tick.
- **The kits** (PROVEN in the code). game_world_ui::update_local_player_state (0x23B740) shows
  them at a death and hides them at a respawn (show_profiles_selector 0x2383B0 at 0x23B7F7: the
  kits, root.select_player_profile and the cursor); a pick is the movie's `profile_changed`
  (scaleform_callback 0x233F06: game_world::select_profile 0x1F8070, then
  show_profiles_selector(false), which does nothing while the game's +53C8h is set, 0x2383D8).
  The mouse reaches the hud movie while the cursor is shown (game_world::on_mouse_key_action
  0x25CF60: 0x2AF610 with the handler's +0Ch movie), Tab or not.
- **The patch:** README patch 65: the Rust module `patches::blackout` (rust/patches/src/
  blackout.rs and blackout.toml; `rust_patches.md`), five `lohook`s at sites of its own
  (`sites_026g.tsv`; their bytes read from the original exe at every build): `static_info.options_read`
  0x27B92D, `replay.options_read` 0x1F0971, `player_icons.update_start` 0x23AA10,
  `keyboard.tab_state` 0x25CD2C, `player_names.visibility` 0x1F2F10 (since 2026-11-11 no
  `input_builder.end`: the input is the game's, Tab or not). Its state is the crate's
  (`patches.state`). No other patch is touched: patch 63's 0x1F0F30, Research's 0x23B207 and patch
  62's sites stay theirs alone. Movies: the hud's and the player icons' `force_interface_hidden`
  (forced, `hide_interface` does nothing: F11 and a match's reset leave it). No content of its own.
- **Checked:** selftest check 65; `check_blackout_026g.py` (Unicorn, from the game's code before each
  site to past it, the original beside); `cargo test` (rust/); `scripts/blackout-kits/check.sh`
  (Ruffle). **Not run in a game.**

### 3.59 The lobby's scene is the player's pick (written 2026-10-29, the pick 2026-10-30, README patch 81; the rules: `lobby-scenes.md`) — PROVEN in the code, the nine sites run with Unicorn from the game's own code before each, the swap against the original's halves; the start run in a game (headless, a local-clients prefix); a change shown at once captured in a game (2026-10-30, the diagnostics' forced picks and squads)

The owner (2026-10-30): "a lobby selection screen": a button opens four cards (since 2026-10-31 the player panel's, in the premium button's place, lobby-scenes.md) (the Room `camp_069`, the default; the Basement, the classic `day`; the Bunker `stk2_bunker`; the Hangar `hangar_046`); a click shows that lobby behind a fade; in a squad every member is shown its commander's pick. The four lobbies ship with the game ("lobby files can't be missing"): a project that fails to load is a bug, logged, with no fallback state.

- **How the scene loads** (PROVEN). The lobby menu is made once, at the game's start (`game::create_lobby_menu` 0x1EC0F0, from `create_and_assign_network_client` in on_base_resources_created), and its ctor (0x21C980) calls `lobby_menu::query_resources` (0x21E450, eax the menu, one caller 0x21CDBD). That builds eight requests at [ebp-80h] ({game_scene, 64h}, {game_scene_view, 65h}, {sound_scene, 26h}, {lobby_scene/day, 40h} at [ebp-68h]/[ebp-64h] written at 0x21E5A2/0x21E5A9, cursor.swf, lobby_menu.swf, default.player and static_game_parameters.options), their user data at [ebp-40h] (the project's, [ebp-34h], the variant of the menu as its base_game_scene), and queries them (0xE5B60 at 0x21E5ED, count 8) with `on_render_scenes_ready` (0x220B20, thiscall, `ret 4` at 0x221E77) as the callback. That reads result i's resource at +12Ch + 2E0h·i without a check: the project (+9CCh) less 38h kept at lobby menu+114h (0x220E01), inserted (vtable+0Ch; 0x285540 later), its track (project+1E4h) given to the track player at menu+118h (0x220E80, unchecked), its config's `camera` read (0x221975). Nothing else asks for the scene again: `lobby_menu::clear_resources` (0x21D080, vtable+28h: 0x2855B0 the project's remove, the static collisions at project+28h, the track player, the release) runs only from `game::clear_resources`, at exit. A match does not unload the lobby.
- **The sign-in comes after the scene** (PROVEN). on_render_scenes_ready makes the network client itself (game::create_network_client 0x1EBFC0 at 0x221C2F), so the sign-in and its first `0xA1` come after the scene's results are taken: the start shows the saved pick.
- **A missing project crashes** (seen 2026-10-29, a local game with `lobby_scene/dax` asked): `project_cooker_simple::translate_query` (0x22B790) queries `%sprojects/%s/client_project` (and `default/client_project`) and its callback reads the config's root (+108h) of a null config: an access violation at 0x22C11E (create_game_objects 0x22C010). A missing *config* asked as a binary config (class 1Fh) fails that result alone.
- **The patch** (Rust `lobby_scene`, `rust/patches/src/lobby_scene.rs`; its state the crate's):
  - `configs.start` (0x1EA210, the chain after patch 79's and patch 83's handlers: a shared lohook site, rust_patches.md): the console variable `srp_lobby`, a saved string of 4 bytes, registered once before user.cfg runs; read once into `Lobby` (no value or another: the Room), written (user.cfg, 0x1E9030) when the pick changes.
  - `lobby_menu.scene_request` (0x21E5CC, `movq [eax+8],xmm0`, the list whole and not yet asked): the fourth request is the saved pick's project (`lobby_scene/<id>`, 40h, the lobby menu's variant still its user data). A change's query has its lobby's project alone (the other seven requests its config, `resources/projects/lobby_scene/<id>/client_project`, 1Fh, user data 0).
  - `lobby_menu.scenes_ready` (0x220B20, the callback's start): the start's results go on into the original's code (a project without its track, +1E4h of the project, +1ACh of its resource, logged in srp_patches.log first). A change's project is put in the old one's place there (`vostok::lobby_menu::put_in`: clear_resources' project half 0x21D080..0x21D100 and on_render_scenes_ready's 0x220DA2..0x220EC3 and 0x22193E..0x221975, each step the game's function: remove_static 0x2855B0, static_collision's remove/insert 0x2F8970/0x2F8850 with the physics world +3104h, the track player's stop 0x2DE7F0 and play 0x2DE090, the release 0xE0210, simple_game_project's vtable+0Ch 0x2F8720, insert_static 0x285540, and the track emitter's emit (vtable+20h) and the effect's destroy (its emitter's vtable+1Ch) through the library's virtual rows, 0.5), the eye adaptation reset (the byte 0xAC914C: compute_per_pixel_eye_adaptated_luminance 0x1B1400 takes the frame's own luminance as the last one's while it is set, 0x1B14A6, and clears it, 0x1B14F2; 1 in the image, nothing else of the game sets it), and the callback returns (ret 4) (`engine_lobby_query_resources` asks again for the lobby wanted when it changed meanwhile); a change's project without its track: logged, nothing put in, the black stepped out.
  - `lobby_camera.view` (0x2840F2, the chain after patch 45's flight and the diagnostics' sweep): a frame of the lobby drawn. With another lobby wanted than the one shown the black is stepped in (`root.srp_scene_fade(per mille, loading)` on the lobby movie [[menu+690h]+108h]+4, fill_squad_info's 0x2277E1; by min(dt, 1/30 s) / 0.25 s a frame), then whole with the spinner the query is asked (`engine_lobby_query_resources`) for its project; after the swap, the camera at its ctor's pose (0x283C24..0x283C78: yaw, pitch, side 0, distance 1.96; not while patch 45's camera is at the bench), six frames, the adaptation reset again and the black stepped out (0.4 s). The lobby window is told `root.srp_lobby_state(pick, shown)` when one changes.
  - `lobby_client.squad_id` (0x2747C3, read_squad_info with the squad id kept, both paths: `mov byte [ebx+1EAAACh],0`, ESI the reader past the id) and `lobby_client.squad_read` (0x2748BC, a squad's revision kept: `mov [ebx+1EAAA0h],ecx`, ESI the reader past it): srp's two bytes (for no squad after the id, for a squad after its revision), required (a message without them is logged as srp's bug): the own pick saved (0, srp has none at each sign-in: the saved one sent, `3B` at 2 095 000 000 + id through the lobby client's 0x270070, EAX the client, ret 8, as the movie's request_players_range 0x28C960), the commander's pick `Squad::Led(lobby)`, else `Squad::None`. (0x2748C2, where both paths meet, has a base relocation under it: cmp dword [1F1D60Ch],0.)
  - `lobby_menu.deactivate` (0x21D4A0, on_deactivate's start, the lobby menu's vtable+4 0x9FFE74: the active scene switched away, a match) and `lobby_menu.activate` (0x21D2E0, on_activate's, vtable+0): the lobby hidden and shown. Hidden during a change: the black gone; a project that comes while hidden is put in at once; shown again while it loads: the black and the spinner again.
  - `game.clear_resources` (0x1ED030, the game's vtable 0x9FAC8C+10h, span 10: push ebx / push esi / mov esi,ecx / mov ecx,[esi+535Ch]): the game closing. It deactivates the active scene (0x1ED0B0, [+539Ch]'s vtable+4), the lobby menu too; from it on nothing is asked and results are let go without the menu being touched.
  - The pick and the squad are enums parsed at the boundary; the scene's state one enum (`Scene`: unasked; starting with what it asks; loaded with the lobby shown, its view and its change: settled, broken, darkening, loading, holding, brightening) with one transition function (`Scene::step`, six events: the query, its results, a tick, hidden, shown, closing).
- **The lobby window** (`flash/lobby_menu/src/survarium/lobbypick/LobbyWindow.as`, the movie's ActionScript; the button in `StatusPanel`): `request_players_range(2 095 000 000 + id, 1)` on a click; srp (`lobby_pick.rs`, `Player::lobby_pick`) gives the pick back in `0xA1`.
- **Checked:** selftest check 81 (the nine sites; the stock code the swap redoes, read from the original; the squad reader's paths; the eye adaptation's byte; the movie's holder; the 3B sender); `check_lobby_scene_026g.py` (Unicorn: the variable and a user.cfg line, the start's query for no pick, the Basement, an unknown value, each lobby, a project without its track (logged, taken), each query's other requests and user data the original's; the window told; a pick's black stepped a frame each, whole with the spinner and the project asked alone, the swap's 14 calls and the lobby menu's +114h/+118h, both counts and the effect's count equal to the original's halves run on the same made-up objects, the eye adaptation's byte, the camera's pose, six frames then the black stepped out; a stall's frame stepping the black by a 30th of a second; a project failing behind the black (logged, nothing put in, faded back, not asked again); `0xA1`'s picks: 0 sending the saved pick, the own pick saved, the commander's asked; a match entered during the fade and behind the black, the return while it loads; the close); `check_language_026g.py` (patch 79 in the chain); `scripts/lobby-fade/check.sh` (Ruffle: the movie's black under a panel, the spinner, the window); `cargo test` (rust/; the lobby-server's `a_squad_info_carries_the_lobby_picks`).

### 3.60 A weapon shown while aimed keeps its body (written 2026-11-01, README patch 91, the next release's revision; the rules: `weapon-show.md`) — PROVEN in the code and the data, on_show, draw's models and the scope's add and remove run with Unicorn; not run in a game

The owner's screenshot (2026-11-01): after a resync the held rifle's body is gone, only the sight and the hands drawn. Two scope bytes of the client weapon (`survarium::weapon`, its user at +8, its optic at +1808h, its body's model holder at +1810h) and one of the optic:

- **+181Eh, the scope view** (PROVEN). weapon::tick (0x244AB0) sets it while the local player aims and the aim's progress (+5FCh) reaches the optic's `change_scope_factor` (+110h, 0x244B26), and clears it when that falls back or the player dies (0x244B54); weapon::serialize writes it (0x244A14) and weapon::deserialize reads it back (0x244A6C; 0x244A8E/0x244A9B without a reader: an optic and the aim, +5E8h). It is in the world and its hash: a resync gives it from the snapshot. No patch writes it. Its other writers: the constructor (0x243701), initialize (0x2449E8), on_hide (0x2440B9).
- **+181Dh, the aimed sight in the scene** (PROVEN). add_aimed_rifle_scope_to_scene (0x244B60; ESI the weapon, EDI the scene's reference) takes the idle model ([optic+108h]) out, puts the aimed one ([optic+10Ch]) in, and, for `hide_weapon_on_aim` and the local player in first person, takes the body out and hides the hands (set_model_visible 0x253E0 on [user+F290h], 1, 2); it sets +181Dh (0x244C3F). remove_aimed_rifle_scope_from_scene (0x244C50) does the reverse, the body back and the hands shown (1, 3) for `hide_weapon_on_aim` (with no first-person test), and clears it (0x244D2C). Drawing only: not in the world.
- **optic +11Ch, `hide_weapon_on_aim`** (PROVEN): the rifle_scope's constructor (0x2996C0, EAX this, `ret 18h`) keeps its fifth argument there, rifle_scope_cook's config read (0x25886F, the key at 0xA0574C) its value; the layout is 0.10b's `rifle_scope.h` (+110h change_scope_factor, +114h fov_factor, +118h near_plane_factor, +11Ch hide_weapon_on_aim). In revision 39's server data (`private/release/rev39/content/server-game-data.db`, `gameplay/items/scopes/*.options`, block `data`) 101 of the 188 scope configs say false: every EOTech 552 (27), Aimpoint CompM4 (26), Cobra EKP-8 (22), Docter (17) and DeltaPoint (8); PSO-1, ACOG, Elcan, Leupold Mk4, Giperon and the other magnified ones say true.
- **0x243940, the first-person test** (PROVEN, re-kit `survarium::weapon::is_first_person_view`): EAX the weapon; AL 1 when its user's +F4E3h is 0 and the user's place (+114h) is the local player's (`[[user+F478h]+53ACh]+4`, the game's network client's). 0.10b's `!m_is_third_view`.
- **The bug** (PROVEN, made again with Unicorn). weapon::on_show (0x243DD0) with an optic, +181Eh set and 0x243940 true takes its aimed branch (0x243E2B `cmp byte [esi+181Eh],0` / `jz 0x243EC7`): the aimed model in, the hands hidden for `hide_weapon_on_aim`, +181Dh set (0x243EBE). The body is then added only when +181Dh is 0 (0x243EFD), so never here. weapon::draw (0x244E10) then aims or not at 0x244F80: in first person with +181Eh and not +181Dh add_aimed; with +181Dh and not (+181Eh in first person) remove_aimed. Releasing the aim reaches remove_aimed, which puts the body back for `hide_weapon_on_aim` alone: with a red dot nothing ever adds it, and the weapon is drawn as its sight and the hands until it is hidden and shown again without the scope view. 0.10b's on_show (`weapon.cpp`) always added the body and the idle sight; 0.26g's aimed branch is new.
- **The patch** (`WEAPON_SHOW`, every full build: with and without the late join and over on_hash_mismatch, as TAB_SELF): 0x243E32 `0F 84 8F 00 00 00` (`jz near 0x243EC7`) becomes `E9 90 00 00 00 90` (`jmp 0x243EC7` / nop). on_show always takes the idle branch: the idle model in, then the body (+181Dh is 0 there, or the aimed state of a hide that left it set, below). The next draw sees first person, +181Eh and not +181Dh and calls add_aimed, which brings the stock aimed state: the aimed sight in place of the idle one, the body out and the hands hidden for `hide_weapon_on_aim` alone, +181Dh set; the release goes back through remove_aimed as before. No relocation under the six bytes; nothing aims at 0x243E33..0x243E37; the aimed branch (0x243E38..0x243EC6) is left in place, unreached.
- **Why the 181Dh test of the body stays** (the robustness asked for: adding the body by its own in-scene byte, model instance +10Dh). With the patch only add_aimed sets +181Dh, so +181Dh 1 means the aimed state is in the scene: the body in for a red dot (on_show added it and add_aimed leaves it), out for `hide_weapon_on_aim`. A stale 1 at on_show (on_hide at 0x243FA0 clears it only in first person, 0x24403F) is that state still in the scene, and the body is right as it is: in for a red dot, out for a full-screen scope, which the next draw neither updates (0x244F00..0x244F25) nor brings back while aimed. Testing +10Dh there would add the body under a full-screen scope's aimed view. And the renderer itself refuses a second add (scene_renderer::add_model 0x21CD0 asserts on +10Dh and adds nothing, 0x21CFB): there is nothing to guard against at that call. The one cost of that stale case: the idle model goes in beside the aimed one (the stock aimed branch added the aimed one again, refused), drawn where it was shown until the release's remove_aimed (whose add of it the renderer refuses) takes the aimed one out. It needs a hide out of first person while scoped and a show in first person still scoped; not seen.
- **Not changed:** weapon::on_hide (0x243FA0) with +181Dh set removes the aimed sight and not the body (0x243FE0 tests +181Dh alone; 0.10b tested `hide_weapon_on_aim` too), so a red-dot weapon hidden while aimed leaves its body in the scene until it is shown again; a non-first-person hide with +181Dh set (0x2440C9) removes the idle model, not the aimed one, and keeps +181Dh. Neither was seen in a game; out of this fix.
- **What changes:** what is drawn. A world never carries +181Dh or the scene, and the patch never writes +181Eh: no row in `../../crates/session/src/v026g/simulation_changes.tsv`; games with and without it play together.
- **Builds:** against the same build without WEAPON_SHOW the default build differs in file 0x233232..0x233237 (the site) and the PE checksum, and in nothing else (compared byte by byte).
- **Checked:** selftest check 91 (`test_weapon_show`: the six bytes in the original, the build and the build without the late join; on_show's branch and body test, draw's scope test and add_aimed as listed above, read from the original; no write of +181Eh in on_show, draw or the scope's add and remove, the filter seeing deserialize's three; no relocation under the site, nothing aims inside; cert-only keeps the original; the allowed ranges of every variant); `check_weapon_show_026g.py` (Unicorn 2.1.4: on_show, draw from 0x244E99 to 0x245017, add_aimed, remove_aimed and 0x243940 run as they are, the renderer's add, remove, update, skeleton and set_model_visible stubbed with the in-scene byte kept as the renderer keeps it; a show, a draw with the scope view, a draw with it cleared, for the local player and another, no optic and both kinds: the original loses the body in first person with a red dot, the build keeps it, and in every other case each draw ends as the original's; no model added or removed twice; +181Eh unchanged; the three builds the same). **Not run:** a game.

### 3.61 The render thread never reaches a Scaleform queue being destroyed (written 2026-11-01, README patch 93, the next release's revision) — PROVEN in the code, OnNextCapture and the queue's destructor run with Unicorn; not run in a game

Two players' crash reports of revision 40, the same stack, at the switch from a match to the lobby (the render thread): `survarium::flash_renderer::present` 0x2AF0F0 -> `Scaleform::Render::ContextImpl::RTHandle::NextCapture` 0x50FEC0 -> (`call eax` at 0x5100CB) `DrawableImageContext::OnNextCapture` 0x572660 -> `DICommandQueue::OnNextCapture` 0x5EE080 -> `DICommandQueue::updateCPUModifiedImagesRT` 0x5ED340, whose EnterCriticalSection of the queue's lock (queue+44h) faults writing 0x14: the queue was freed. Every function named here byte-matches its 0.21d PDB body (re-kit `functions.tsv`, `reviewed`; mergeQueueWith differs by one DrawableImage field offset).

- **The list** (PROVEN). A DrawableImageContext keeps its command queues in a list: a queue is its own link (Scaleform::ListNode: prev +8, next +0Ch), the list's end is in the context (+40h; its next +4Ch the first queue, its prev +48h the last), and a Scaleform::Lock (a CRITICAL_SECTION) at +24h guards it. AddCaptureNotify (0x5726B0, ECX the context, the queue at ESP+4, `ret 4`) appends a queue holding it; RemoveCaptureNotify (0x5726F0, the same) unlinks it holding it and zeroes its links, and leaves a queue whose next is already 0 alone. Nothing else is done under it. Enter/LeaveCriticalSection are the IAT slots 0x8700D0 / 0x8700CC.
- **The walk** (PROVEN). OnNextCapture (ECX the context's ContextCaptureNotify base, context+8, kept in ESI; the notify at ESP+4, kept in EBX; `ret 4`) calls the context's vtable+4, ExecuteNextCapture (0x5725F0: the inner render Context's NextCapture 0x50F920, which takes that Context's own lock), then walks the list from [ESI+44h] to ESI+38h, reading each queue's next before calling `DICommandQueue::OnNextCapture` (0x5EE080: AddRef 0x505CA0, updateCPUModifiedImagesRT under the queue's lock, ExecuteNextCapture 0x5EDEA0, Release 0x505CB0), without the context's lock. OnCapture (0x5744E0, the main thread's Capture) walks it without the lock too, with plain AddRefs.
- **The destructor** (PROVEN). A queue is counted (RefCountImpl: +4, InterlockedExchangeAdd 0x870094); Release at 0 calls its vtable+0, the scalar deleting destructor 0x5ED740, the destructor 0x5ED1E0's only caller. The destructor writes the count 2 (0x5ED1ED), removes the queue from its context (0x5ED1F4, RemoveCaptureNotify on [queue+34h], the context it holds a reference to since its constructor 0x5ED650 added it, 0x5ED72D), releases the context (0x5ED213) and the rest, and the memory is freed. So a queue whose last reference goes on the main thread is freed while the render thread's walk is inside it (it already called OnNextCapture: AddRef from 0 does not save it) or holds it as the next: the crash.
- **Why the lock is not simply held around the stock loop** (PROVEN, a deadlock). The walk's call takes each queue's lock (updateCPUModifiedImagesRT, 0x5ED34E). The main thread takes the context's lock with a queue's lock held: DrawableImage::mergeQueueWith (0x5731F0) enters its own queue's lock (0x5732CB) and releases the other image's old queue under it (0x5732E4); a last release runs that queue's destructor, whose RemoveCaptureNotify enters the context's lock. Holding the context's lock across the walk's calls would order it before a queue's lock on the render thread and after on the main thread. Holding it only around ExecuteNextCapture is no better (it takes the inner Context's lock).
- **The patch** (the Rust patch `scaleform_capture`, `rust/patches/src/scaleform_capture.rs`, `vostok/drawable_image.rs`): the context's lock is held only to read the list and to take a reference to a queue, never across a call into the game, so it stays the leaf it is in the stock code.
  - `scaleform.di_next_capture`, a lohook at 0x572675 (the six bytes `mov ecx,[esi+44h] / lea edi,[esi+40h]`, after ExecuteNextCapture, which stays outside any lock of ours), exit `done` at the epilogue 0x57269C (`pop edi / pop esi / pop ebx / ret 4`: it pops what the entry pushed, whatever the registers hold; the entry restores ESP as the site had it, the stock loop leaves it the same). The handler, with the lock: from the end's next, the first queue whose count is not 0, its count raised by a compare-exchange (a queue at 0 is being destroyed and is passed over); without it: that queue's OnNextCapture with the notify; with it: the next live queue after it (its link is valid: our reference keeps it alive and so in the list); without it: Release of the queue before. The order and the notify are the stock walk's; the next is read after the call from a queue we hold rather than cached before it (the stock cached next could itself be freed during the call).
  - `scaleform.di_queue_destroy`, a lohook at 0x5ED1E0 (`push esi / mov esi,ecx / mov ecx,[esi+34h]`, replayed): RemoveCaptureNotify(queue's context, queue) before the stock body writes the count 2. In the list a queue's count is its true one, so 0 there means a destructor waiting for the lock; the stock body's own removal finds the links 0 and changes nothing.
  - The context stays alive through the walk: each queue holds a reference to it, and the walk touches it again only while it holds a queue. A last reference let go by the walk destroys the queue on the render thread, its destructor taking the context's lock, which the walk does not hold then (the stock OnNextCapture's own Release could already do that).
- **Left as it is:** OnCapture's walk (0x5744E0, the main thread) still reads the list without the lock and takes plain AddRefs (from 0 too), racing a destructor run on the render thread (by a last Release in the walk, ours or the stock OnNextCapture's) as before; it is not in the reports, and the same walk would fix it with a third hook.
- **What changes:** the interface's rendering alone: no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_scaleform_capture_026g.py` (Unicorn 2.1.4), the original beside: OnNextCapture from its start to its return, with the game's Release and RemoveCaptureNotify, kernel32's lock and InterlockedExchangeAdd, ExecuteNextCapture, DICommandQueue::OnNextCapture and the scalar deleting destructor stubbed (each section's depth kept; a destroyed queue unlinked and its memory poisoned). Three live queues; none; a queue at 0 (the original visits it); the next queue destroyed while the walk is at the one before (the original goes on to the freed queue); the walk's reference the last (destroyed once, after its visit, no lock held). In each: ExecuteNextCapture once, first, outside the lock; the queues in order with the notify, none with the lock held; every list read (context+4Ch, a queue's +0Ch and +4) with it; the lock balanced; the counts as before; EBX/ESI/EDI/EBP kept, the notify popped. The destructor from 0x5ED1E0 to 0x5ED1F9: the queue out of the list at the count's 2 (the original: still in it), then list, links, count and registers as the original's. `check_hooks_026g.py`, `check_engine_026g.py`, the self-test's hook, engine and arena functions; `cargo test`, `cargo clippy --all-targets` in `client-patches/rust`. **Not run:** a game.

### 3.62 A world takes no player input whose rotation no client makes (written 2026-11-05, README patch 99, the next release's revision) — PROVEN in the code, change_input's entry run with Unicorn beside the original; not run in a game

0.26i's changelog (January 2015, the build after 0.26g): "crashes of all clients in the game associated with sending 'bad' input of one of the clients". The fix is in 0.27d0's code; 0.26g has none of it.

- **0.27d** (PROVEN, read in its exe, image base 0x10000). `game_world_core::change_input<client_update<player_input,221,238,222,239>>` 0x1EF930 (FUNCSIG 0xA247C8) calls first, before anything else, the validator 0x1EA990 (EDI = the input at EBP+0Ch): each of the two halves of the rotation (`[edi]`, `[edi+2]`) is made a float (0xEF980) and the input is refused when it is a NaN (0x1F3EE0) or its exponent is 0x7F800000 (an infinity). A refused input is logged "change input (client %s) request REJECTED, reason: input is invalid" (0xA24780, channel `game`) and the function returns the event action 6 (0x1EFA3F, `ret 24h`) without touching the world: the value its "older than last resync" refusal returns too (0x1EFBEC). The profile instantiation (0x1F0670) refuses a kit byte of 3 or more the same way; 0.26g's consumer of that byte already ignores such a one (0x321790, §3.29), so it is not taken here.
- **0.26g** (PROVEN). `change_input<client_update<player_input,220,235,221,236>>` 0x1FAB50 has no such call and no such string: it takes any rotation, and every world adds the halves to that player's angles (`base_player` 0x2D89A4 -> 0x2D8AD0). Its refusals return 6 too ("older than last resync", 0x1FAD10). Every input a world takes goes through it: a local one (game_world::tick 0x1F7923 -> 0x1EEDE0 -> 0x1EEE0F, from network 0; a refused local input is never a node, so `synchronize` 0x27EA90 never sends it), a relayed one (0xEB 0x27C321, the batch 0x27C5C1), a moved one (0xEF, 0x27D7FD) and a replay's (0x1EE2BA). No caller reads the result: 0x27C326 and 0x27C5C6 go on with EDI, 0x27D802 returns, 0x1EE2BF tests ESI/EDI, 0x1F7928 overwrites EAX; the caller's out-time stays -1 as with a resync refusal. Arguments (stdcall, `ret 24h`): ESP+4 the core, +8 the input (half2 rotation, then the action mask), +10h its time, +14h the player, +18h from network, +1Ch precise, +20h, +24h the out-time.
- **The patch** (the Rust patch `input_check`, `rust/patches/src/input_check.rs`, `vostok/input.rs`): `change_input.player`, a lohook at 0x1FAB50 (the six bytes `push ebp / mov ebp,esp / and esp,-8`, replayed), exit `refused` at 0x1FAC4E (the duplicate path's `ret 24h`: the entry restores ESP as the site had it, so it pops the arguments). An input whose two halves each have an exponent under that of 1024 (`Rotation::is_sane`, the match server's `PlayerInput::rotation_is_sane`) goes on; any other is refused as 0.27d refuses it: EAX 6, nothing of the world written, a line in `srp_patches.log` (the place, the time, the rotation's bits). The bound is the server's, not 0.27d's (finite): it refuses every input 0.27d refuses, the server never relays one it would refuse (so for a relayed or replayed input it never decides otherwise than the server did), and two inputs under it merged into one node (0x2C5B60, half sums) stay finite.
- **What changes:** every world of a match refuses the same inputs, at the same place, so worlds stay the same; a world fed one such input (a server that relays it, a replay that holds it) now plays out without it: `../../crates/session/src/v026g/simulation_changes.tsv` row `next`.
- **Checked:** `check_input_check_026g.py` (Unicorn), the original beside: the site's bytes and jump; for six rotations a mouse makes, the build reaches 0x1FAB56 with every register and argument as the original; for 19 others (each half a NaN, an infinity, 65504, ±1024), the original goes on to keep it and the build returns to the caller with EAX 6, ESP past the 24h bytes, EBX/ESI/EDI/EBP kept, the core and the arguments unwritten, and the expected log line. `cargo test` (`rotations_a_mouse_makes_and_the_rest`). **Not run in a game.**

### 3.63 A side mouse button is no left click in the menus (written 2026-11-05, README patch 102, the next release's revision) — PROVEN in the code, the five handlers run with Unicorn in both exes; not run in a game

- **The bug** (PROVEN). The mouse's button events reach every input listener as the key 151h + the button (0..7; `add edi,151h` at 0x3B9981). The five that hand a mouse key to their Flash movie (0x2AF610, thiscall, `ret 0Ch`) map it inline: `xor ecx,ecx / sub eax,151h / je 0 / sub 1 / je 1 / sub 1 / jne join / 2`, so any key past 153h joins with 0, a left button. Sites: `swf_input_translator::process_mouse_btn` 0x1FDD30 (jne 0x1FDD41; the game world's UI path 0x25D034/0x25D058 calls it), `game_options::on_mouse_key_action` 0x201754 (0x201769), `game_world::on_mouse_key_action` 0x25D08C (0x25D0A1), `lobby_menu::on_mouse_key_action` 0x26D044 (0x26D059), `login_menu::on_mouse_key_action` 0x28DCDA (0x28DCEE). Mouse 4 and 5 (the side buttons, `mouse4`.. `mouse8` in the key names) clicked whatever the cursor was over. 0.21d (0x15D115) and 0.27d0 (0x1F3F42, 0x26D571) are the same; the 0.60 changelog: "Fixed an issue when pressing additional mouse buttons in the lobby counted as pressing LMB".
- **The patch** (`MOUSE_BUTTONS`, five 2-byte writes, every full build): each `jne` past 153h (`75 0E`) goes to its handler's own `mov al,1` after the movie's call instead (`75 25`, `75 1D`, `75 21`, `75 21`, `75 20`; targets 0x1FDD68, 0x201788, 0x25D0C4, 0x26D07C, 0x28DD10). The key is taken as before (AL 1), the movie gets nothing; the movie's call pops its three arguments, so the stack at the target is the jne's. A game action bound to a side button is the game world's binding path, which this does not touch.
- **What changes:** the menus' input only: no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_mouse_buttons_026g.py` (Unicorn 2.1.4): each handler from its mapping to its `ret`, keys 151h..158h, the movie's call stubbed: 151h..153h give 0/1/2 in both exes, 154h..158h give 0 in the original and nothing in the build, AL 1 and the same ESP in both. **Not run:** a game.

### 3.64 A step first made by a re-simulation is heard (written 2026-11-05, README patch 101, the next release's revision; the rules: `footsteps.md`) — PROVEN in the code (0.26g and 0.27d0), on_player_sound_event run with Unicorn in both exes; not run in a game

- **The drop** (PROVEN). `player_equipment_sound_effect::on_player_sound_event` (0x2A6470) drops any event whose time (+10h) is at or before its player's world core `maximum_time` (+18FC4h, the newest tick simulated once): 0x2A6485..0x2A6493 (`mov edi,[esi+10h] / cmp edi,[ecx+18FC4h] / setbe cl / test cl,cl / jne 0x2A64FC`). The body animates in the simulation, so a re-simulation (a late relayed input, a resync) fires its steps again at played times: a step only the re-simulation has is never heard.
- **Later builds** (PROVEN, 0.27d0): the effect is a `drawable_object` (vtable 0xA364A4); the event handler 0x29A980 only stores each foot's step time (+54h/+58h) and the frame update 0x29AFA0 -> 0x29AEF0 plays a foot whose time is newer than at the last update; no `maximum_time` compare is left in the exe (+1906Ch there).
- **The patch** (the Rust patch `footsteps`, `rust/patches/src/footsteps.rs`, `vostok/footstep.rs`): a lohook `player_sound.step_guard` at 0x2A6485 (the 14 bytes above; exits `play` 0x2A6495, the object test and the switch, and `skip` 0x2A64FC, the return 0). A rustle, another object's event or feet not read (+44h): Continue (the game's test, replayed). A step past `maximum_time`: play. A step at or before it: play when it is less than 250 ms before `maximum_time` and that foot of that effect played nothing in the 250 ms before it, else skip (a long re-simulated window plays each foot's newest step at most, no burst). Each foot's newest played time is kept for 128 effects (oldest replaced).
- **What changes:** the steps heard only: no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_footsteps_026g.py` (Unicorn 2.1.4): the handler from its start to its return in both exes, on_foot_step and the rustles stubbed: first-pass steps play in both; re-simulated steps are dropped by the original, and by the patch only within 250 ms of a played one of the same foot and effect or 250 ms or more before the played time (a long window plays one step a foot); rustles, other objects, feet not read and a player without a core as the original; the return, its pop and EBX/ESI/EDI/EBP kept. `cargo test` (the rule). **Not run:** a game.

### 3.65 The sound follows the audio output device (written 2026-11-05, README patch 100, the next release's revision; the rules: `audio_device.md`) — PROVEN in the code (0.26g's engine and master made once, no callback, no device watch; 0.69's remaking of every voice), the core run on i686 against a made-up XAudio2; not run in a game

- **0.26g** (PROVEN). XAudio2 2.7: `XAudio2Create` 0x5A640 (cdecl; CoCreateInstance through the delay-loaded slot 0xAF0064, CLSID 0x9E0C88 or the debug one 0x9E0C78, IID_IXAudio2 0x9E0C98, then Initialize vtable +14h). `sound_world::initialize_xaudio` 0x59080 (`ret 4`, the world at ESP+4) calls it into world+0C0h at 0x59187 (and 0x591C8 without the debug flag), picks the last device of role bit 2 (DefaultMultimediaDevice) else 0 (0x594A0..0x59698) and makes the mastering voice (vtable +28h, 0x596C3) into world+0C4h: 0 channels, 44100 Hz, that device. No RegisterForCallbacks anywhere, no IMMNotificationClient. After a critical error XAudio2 is stopped until released (Microsoft's OnCriticalError remarks), and a mastering voice is destroyed only after every other voice (CreateMasteringVoice remarks; FAudio refuses a destination's destroy alike).
- **0.69d0** (PROVEN, x64): `create_mastering_voice(bool)` 0x200626B00 compares the default endpoint's id with the master's ("master device was not affected. Ignoring."), else `stop_mastering_voice` 0x200626610 destroys the pools' source voices (FlushSourceBuffers, DestroyVoice), the submixes (SetOutputVoices(NULL), DestroyVoice) and the master, and the voices are made again (`restart_mastering_voice` 0x2006268E0).
- **The patch**: the engine and every voice proxied (`audio_device_026g.c`); a rebuild on the sound thread (`sound_world::tick`'s process_orders call 0x59AAC) after OnCriticalError or OnDefaultDeviceChanged makes a new engine and master first, then the old graph goes and every voice is made again from what was kept, a source's pending buffers queued again. Three CALLEE sites (`AUDIO_DEVICE_HOOKS`), no base relocation under them; the Rust lohook `sound_world.tick` (0x59AB1, patch 88) is the next instruction, not overlapped.
- **What changes:** sound only: no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `test_audio_device_026g.c` (i686, ASan/UBSan, a made-up XAudio2 keeping its rules). Not run in a game; Windows XAudio2 2.7's own behaviour after a critical error is documentation, not tried.

### 3.66 A world up to 0xF000 bytes, its sections on the heap (written 2026-11-05, README patch 98, the next release's revision) — PROVEN in the code, construct, the writers, hash, deserialize and destroy run with Unicorn; not run in a game

A 10v10 bot match of revision 47 stopped every game in it: the dump's thread asserted in `mutable_buffer::reallocate` 0x7AB70, "mutable buffer overflow: size[31648], capacity[32768], need[65536]", under `game_state_history_item::hash` 0x325150. Twenty players and some 93 buckshot pellets in flight made a world of about 33.3 KB. The same overflow is in a crash of revision 38 (2026-10-30).

- **hash()'s buffer** (PROVEN). hash() serializes the item into a buffer on its stack: `mov eax,8000h` (0x325176, `B8 00 80 00 00`), `_alloca_probe_16` 0x424CA0, `mov eax,esp`, and the mutable_buffer `{[ebp-14h] allocator 0, [ebp-10h] esp, [ebp-0Ch] capacity, [ebp-8] size 0}` with `mov dword [ebp-0Ch],8000h` (0x32519D, `C7 45 F4 00 80 00 00`); then `serialize` 0x324BE0 and the CRC over the bytes. With a null allocator, growth past the capacity is the assert. Its callers (0x27CD93 try_send_all's 0xDF, 0x2D09E7, 0x2D10E6, 0x2D2467, 0x3252D1, 0x3286C9) are all the game thread's, whose stack is one of `vostok::threading::spawn`'s (`CreateThread` 0x870124 at 0xE094A, called once, 0xE37C1, with `mov edx,800000h`: 8 MiB each). on_hash_mismatch (0x325DE5) takes 0x10000 bytes of the same stack for the same serialize, the replay's writer (0x3285DF) 0x40000.
- **The other places that size a world** (PROVEN, a scan of every `mov eax,8000h` before `_alloca_probe_16`: 0x27C059 and 0x325176 only). The 0xE8 handler (0x27BFF0, the game thread's) unpacks a packed world into 0x8000 bytes of its stack: `mov eax,8000h` / `_alloca_probe_16` at 0x27C059, and `mov eax,8000h` at 0x27C07C, the capacity stored to [ebp-0Ch] (the destination size the codec's decompress 0x357EB0 hands Lzma2Decode 0x3EE810, which decodes into that buffer itself, whatever the stream's dictionary) and to [ebp-1Ch] (the mutable_buffer's); every exit restores ESP from EBP (0x27C036, 0x27C1E0), and nothing else in the handler names the size. The server packs a world only when its time and body fit that (`COMPRESSED_SNAPSHOT_BUFFER`, `match_msgs.rs`), and sends a larger one raw: once worlds pass 0x8000 that is 66 to 123 parts instead of some 15 packed, each part holding a pool packet of the client's until its message completes (transport.md section 5), and an unfinished one keeps them until 128 newer unique ids. On a lossy link the next big 0xE8 or a 128-chunk upload could then empty the pool (a null packet: section 3.2). So the handler's buffer is raised with hash()'s. The snapshot upload's own buffer (`snapshot_upload_026g.asm` `BUFFER_SIZE`, the same stack buffer as hash()'s, in the network client's handler on the same thread) was 0x8000 and would have failed the same way on a 0xF6.
- **The sections' buffers** (PROVEN). `game_state_history_item::construct` 0x324510 (ESI the item, EBX 0) gives each of the body's six sections an inline buffer and a mutable_buffer right after it `{+0 allocator 0, +4 the inline bytes, +8 capacity, +0Ch size}`, then its buffer_writer (+10h, +24h pointing at the mutable_buffer): bullets 0xB4690 (capacity 0x2400 at 0x324537), statistics 0xB6AB8 (0xC00, 0x32457E), rules 0xB76E0 (0x800, 0x3245C5), physics 0xB7F08 (0x4000, 0x32460B), game objects 0xBBF30 (0x2000, 0x3246D6, in 0x3246D0 with a second, unserialized buffer at 0xBDF58) and effects 0xBFF80 (0xC00, 0x324657). Every reader and writer of their bytes goes through the mutable_buffer's data pointer and resize (0x7AB30) or reallocate: the section serializers (0x323F90, 0x324090, 0x324210, 0x324410, 0x324110, 0x324310: `movzx` the u16 size, then the data pointer +4 and the size +0Ch), the clear (0x324010 ...: resize 0), deserialize 0x324D80 (per section: the capacity doubled past the size and reallocate, 0x324E5D..0x324E78), game_world_core::serialize through the writers (0x2D2638..0x2D26E8) and its load of an item (0x2D2ABC..0x2D2C2E: data and size), the late join's `shift_saved_objects` (the objects' data, capacity and size). The destructor 0x324910 frees each one's data with its allocator's vtable+18h when the allocator is not 0 (0x324986, 0x3249CA via 0x324750, 0x324A03, 0x324A3C, 0x324A7B); the item is destroyed before its memory goes back to the pool or is built again (0x2D0739, 0x2D254D, 0x2D3FAA, 0x2D4034, 0x3252A7), each constructor call (0x2D2446, 0x2D3FEF, 0x3252AC) has its destroy. So the inline buffer is a member only by its first use: the layout of the item stays as it is, and nothing outside it holds an inline address.
- **Where the bullets overflowed** (PROVEN in the dump's world, LIKELY for the count): the bullets' 0x2400 bytes hold about 133 bullets in flight (some 69 bytes each); two full-auto buckshot shotguns together pass it, in game_world_core::serialize's bullet writer, in every game of the match. The other sections are far under their inline room in every kept world (statistics 0x45C, objects 0x3EC, physics 0, rules 0x76B, effects 0x57) and a player's state under its 0x1000 (0x3A8).

**The patch** (with the late join; `WORLD_BUFFER`, `WORLD_UNPACK`, `WORLD_SECTIONS_HOOKS`, the block `world_sections.code`):

- hash(): 0x325176 `B8 00 80 00 00` -> `B8 00 F0 00 00` and 0x32519D `C7 45 F4 00 80 00 00` -> `C7 45 F4 00 F0 00 00` (every full build): 0xF000 bytes, what the upload's u16 total holds, 128 chunks of 480 (with the pool guard, section 3.2, an upload goes when at most 112 packets are in use). Nothing else in 0x325150..0x325270 changes, no relocation is under the two immediates.
- The 0xE8 handler: 0x27C059 and 0x27C07C `B8 00 80 00 00` -> `B8 00 F0 00 00` (every full build); nothing else in 0x27BFF0..0x27C0D0 (patch 87's first hook) changes, no relocation is under them. The server packs every world whose time and body fit 0xF000 (`COMPRESSED_SNAPSHOT_BUFFER`).
- The upload: `BUFFER_SIZE` 0xF000 (the code's length is the same).
- The sections: a jump at 0x3246C0 (`mov [esi+0C0BC8h],ebx`, construct's last store, 6 bytes) to `world_sections_construct` (`world_sections_026g.asm`), which does that store, then for each of the six: the allocator the global multithreaded one (0xA8001C, vtable 0x9E6000: call_realloc 0xEB590 slot +14h, call_free 0xEB5B0 slot +18h; the arena the item's own lists already use, 0x106FC0), data and capacity 0, and `mutable_buffer::reallocate` (the engine library's `engine_buffer_reallocate`) to the inline capacity: a block of the same room, allocated by realloc(0, n). It goes on at 0x3246C6. From then on each section grows as any buffer with an allocator does (resize doubles its capacity); the destructor frees it. The inline bytes are not used; the players' state buffers stay inline.
- **Worlds are byte-identical:** what the sections hold and every serialized byte are the original's; only where the bytes are and how much room they have change. No row in `simulation_changes.tsv`.
- **Patch 87 and the server** (`crates/world-frame`): the per-section caps are gone (`Section::cap`, `SectionOverCap`); a body over `MAX_BODY` = 0xF000 is refused (`OverBuffer`): the game would assert hashing it. The server's upload (`upload::MAX_TOTAL`), the transport's chunk check (`wire::MAX_SNAPSHOT_TOTAL`) and the packed 0xE8's bound (`COMPRESSED_SNAPSHOT_BUFFER`) are 0xF000, asserted equal to `MAX_BODY` in `match-server`.
- **Limits that stay:** a world over 0xF000 bytes (twenty players' states of 0x3A8, the other sections as seen, and some 550 bullets) asserts in hash(), as before past 0x8000; a player state over its inline 0x1000 (none seen past 0x3A8); the objects item's second, unserialized buffer (inline 0x2000 at 0xBDF58, its mutable_buffer at 0xBFF58, filled each tick by game_world_core::serialize through the writer at 0xBFF68, 0x2D26A3) keeps its inline room and no allocator.
- **Memory:** six blocks of 0xC000 bytes together per live history item, from an arena of 768 MiB (patch 37), each grown block freed with its item.
- **Checked:** `check_world_sections_026g.py` (Unicorn 2.1.4), the build beside the original: construct (the build's six buffers {0xA8001C, a block, the inline capacity, 0}, the players' and the item's other fields the original's); destroy (each block freed once); a 10v10 world of 0x818A bytes within the original's inline buffers (the original's hash() asserts, the build's CRC-32 is zlib's of the body), 300 bullets in flight with twenty players (0xAA52 bytes: the original asserts at the bullets' writer, the build grows them to 0x9000 and hashes the world), each loaded by deserialize into a new item whose hash is the same; a world of 0x1100E bytes (the build's hash() asserts past 0xF000); a packed 0xE8 of a 0xA014-byte world (liblzma, dictionary 0x8000) through the whole handler from its entry with the game's own codec and Lzma2Decode (the build loads it whole; the original's decode stops at 0x8000 and it loads the world cut short). `check_world_check_026g.py`: the six sections past the original's inline buffers load, a body of 0xF000 bytes loads and one over is refused. The self-test's `test_world_buffer` (the two immediates, nothing else in hash()), `test_bytes` of each variant, `test_late_join`. `cargo test` of world-frame, udp-transport, survarium's upload, match-server. **Not run:** a game.

### 3.67 A bullet meets a player where he stood when it crossed him (written 2026-11-05, README patch 103, the next release's revision; the rules: `subtick_bullet_hits.md`) — PROVEN in the code, check_collision's ray test run with Unicorn in both exes, the game's own Bullet code end to end; not run in a game

- **The step and its order** (PROVEN). atomic_tick 0x2D1E20 runs the core's seven delegate lists in order, then sets the core's time +18FC0h to the step's end (0x2D1E84): during the lists +18FC0h is the time the step started from. The lists are filled at 0x2D3A44..0x2D3B16 and 0x2DA903..0x2DA98B: the player's +688h (0x2DA9A0) in list 2, the physics (0x2D1D00 -> bullet_physics_world::tick: the character controllers' updateAction once with the step's dt) in list 3, the player's +6A0h (assign_physics_transform 0x2D93A0: the controller's transform to +40Ch and the hit model's body moved there by the world's move, 0x2D94A9) in list 4, the bullets (0x321D10) in list 5. So a bullet's ray meets every hit model where this step left it.
- **The step's move is world state** (PROVEN). player_step 0x7BDA0 copies the controller's position (+0B0h, the translation of its matrix +80h, Bullet's frame: set_transform 0x7F6D0 writes it from from_vostok's matrix, its z the game's -z, plus the capsule's offset along y, 0xA7DC00 (0, 1, 0); get_transform 0x7F5C0 takes the offset off and assign_physics_transform's from_bullet 0x74620 makes +40Ch of it, game z = -[+38h] at 0x7476A) to +40h and m_last_pos +50h at its start (0x7BE62..0x7BE94), after the crouch state, then moves it dt / 0.05 of a step. updateAction 0x7B730 skips player_step only for a dt other than 0.05 with the position equal to m_last_pos (it did not move). m_last_pos is serialized raw (0x7F7F0, 0x7FB10), so a loaded world has it as the stepped one did. The serialized m_linear_horizontal_speed (+334h, 0x2D9507..0x2D9545) is a horizontal magnitude only (x87), no direction: not used. A step is in parts when an off-grid input splits it (tick_events 0x2D21E0, section 3.56): then m_last_pos is where the last part began, and the core's time its start.
- **The bullet's flight times** (PROVEN). bullet::tick 0x32C180 (EAX the time, +60h := it) calls check_collision 0x32D4E0 with the origin by value and three float pointers (entry ESP+10h start, +14h the piece's end, +18h the step's end; s since the segment's origin, rebased at a hit 0x32D921..0x32D94D); its hit time is start + (end - start) x distance / length (0x32D7D6..0x32D802).
- **The ray test** (PROVEN). check_collision calls bullet_physics_world::ray_test (vtable +48h, 0x32D625; group 10h, mask 48h, the bullet as requester, 1 unflipped). ray_test 0x75E20 makes the ends in Bullet's frame (z negated, -0 made 0), the callback (0x75B40: vtable 0x9E3030, +4 fraction 1.0, +8 object, +0Ch/+0Eh group/mask, +10h flags (|2), +20h/+30h from/to, +40h normal, +50h point, +60h part, +64h requester, +68h part kind, +69h/+6Ah the pass flags), btCollisionWorld::rayTest 0xA33A0 -> btSingleRayCallback 0xA3050 (identity bases, the ends as origins) -> the broadphase -> process 0xA3310: needsCollision 0x75BD0, then rayTestSingle 0xA02D0 (cdecl: from, to, object, shape +0CCh, transform +10h, callback). needsCollision calls a group-40h object's delegate (recompute_damage_collision_bones 0x2DA5B0: 0 for the shooter's own place, 2 already posed, 1 posed now); with +6Ah clear a 1 aborts the pass and ray_test runs it again with +6Ah set (0x75F4C..0x75F8D). The result (0x75F8F..0x760B6): the point and normal back in the game frame, +0Ch the fraction, +1Ch the object's +0F8h, +20h part, +24h part kind.
- **The shooter's core** (PROVEN): the bullet's owner (+8) is the player's +110h (weapon_core::set_user 0x2E299D; the other emit 0x33AB8C), +4 the place (the player's +114h), so +10h is the player's world core +120h.

**The patch** (the Rust patch `subtick_hits`, one lohook at `bullet.ray_traced` 0x32D627, order -1: before the ragdoll's and the lamps'): for each place's active player (core_active_player 0x2D0AB0) whose hit model's collision object is in the world, the ray's point nearest his middle (root + 0.9 m) gives the crossing's time, its age before the step's end over the step's length (at most 1) the share, and the controller's move (position - m_last_pos, Bullet's: its z negated to the game's, the offset cancelling) times the share how far back he stood; a player not alive or inserted after the step began is not put back. Only bodies within 2.5 m of the ray are looked at. None put back: nothing done. Else, when the game's hit is a hit model, ray_test runs again with mask 8 (the level alone) into the result; then every body near the ray (the game's hit a hit model), or each put-back one (else), is tested with the game's callback (its ctor, flags |2, +6Ah 1, the cutoff the result's fraction) and needsCollision, and rayTestSingle with a copy of its transform moved back (Bullet's z the game's -z); a hit replaces the result as ray_test writes it. New engine rows: engine_ray_callback, engine_ray_needs_collision, engine_ray_test_single.

**Not changed:** the physics world (no body moved, no AABB), what is drawn, the protocol, the server. **Changed:** what a match computes (`simulation_changes.tsv` `next`).

### 3.68 Chat and console text follow the keyboard layout (written 2026-11-05, the console 2026-11-17, README patch 107, the next release's revision; the rules: `keyboard_layout.md`) — PROVEN in the code, message_processor and translate_text run with Unicorn in both exes; not run in a game

- **The text** (PROVEN). `vostok::input::platform::keyboard::translate_text` (0x3B92D0, 0.21d 0x265484) calls `GetKeyboardLayout(0)` (0x3B92DC, the delay-loaded slot 0xAEFF58) and hands its HKL (EDI) to `MapVirtualKeyExA(scan, 3, hkl)` (0x3B9318) and `ToUnicodeEx(vk, scan, state, buf, 3, 0, hkl)` (0x3B9341). It runs on the engine's logic thread, the input world's tick (0.10b `engine_world_logic.cpp`: the "logic" thread on more than one core), not the window's.
- **The window** (PROVEN). `message_processor` (0x181E0, 0.21d 0x152CC, stdcall, the main thread): WM_INPUTLANGCHANGEREQUEST (0x18359) goes to DefWindowProc only when `survarium::game` slot 44h (0x1EE7C0, `game+586Ch != 0`) says a text input has the keyboard, else returns 0 (0x18272). WM_INPUTLANGCHANGE (0x183DD) calls `ActivateKeyboardLayout(lParam, KLF_SETFORPROCESS)` (0x183FE) under the same check, then DefWindowProc. `+586Ch` is 1 from game::game (0x1E935D), switch_to_lobby and switch_to_login, 0 from game::unload, +1/-1 from chat_handler::focus. 0.21d has no 50h case and calls ActivateKeyboardLayout unconditionally.
- **Wine 11.8** (PROVEN in its source). `NtUserActivateKeyboardLayout` ignores the flag and sets the calling thread's layout only, so the logic thread keeps `MAKELONG(locale, locale)`. winex11's `ToUnicodeEx`/`MapVirtualKeyEx` ignore the HKL (the X event's group, `AltGrMask`), so nothing shows under X11. winewayland's text uses `KbdLayerDescriptor(hkl)`: no layout matches that HKL, and win32u falls back to `kbdus_tables`. Its driver posts WM_INPUTLANGCHANGEREQUEST on a group change (`set_current_xkb_group`) and not again for one the game dropped.
- **The patch** (the Rust patch `keyboard_layout`, `rust/patches/src/keyboard_layout.rs`, `vostok/keyboard_layout.rs`): lohooks `window.lang_request` at 0x1835F and `window.lang_change` at 0x183E3 (`mov ecx,[reg+2D0h]`, 6 bytes, after the relocated load of the engine) record the frame's lParam (ESP+1Ch) as an `Hkl` (0 none) in one atomic; `keyboard.text_layout` at 0x3B92E2 (`mov edi,eax / lea eax,[esp+20h]`) sets EAX to it when one is recorded, so the replayed `mov edi,eax` hands it on; else the thread's own.
- **What changes:** the typed text only: no row in `../../crates/session/src/v026g/simulation_changes.tsv`. X11 unchanged; Wayland: Alt+Shift switches the chat; Windows: a switch outside a text input carries over to the next chat.
- **Checked:** `check_keyboard_layout_026g.py` (Unicorn 2.1.4): both functions whole in both exes, the user32 calls stubbed and the game's own focus check: no layout told, both type with the thread's; a request dropped by both (focus off) is typed with by the patched exe only; a change with the focus on calls ActivateKeyboardLayout and DefWindowProc in both; a focused request reaches DefWindowProc in both; an lParam of 0 keeps the last; results, pops and EBX/ESI/EDI/EBP as the original. `align_probe_026g.py` over it. `cargo test` (the atomic). **Not run:** a game.
- **The console (2026-11-17)** (PROVEN in the code). Its input is a `ui_text_edit` (console_impl +1Ch, `create_text_edit` 0x346610) whose typing keys are `insert_char_action`s (RTTI, vtable 0xA1DEBC; `create_char_action` 0x34A4C0: EDI the text edit, stack the DIK +8, the character +19h, with Shift +1Ah, named +18h, the input world +14h; 63 of them in `init_internals` 0x34A5E0). `execute` (0x34B4D0, slot 4) takes +19h or +1Ah by the text edit's +2ACh bits 30h; a named key (the letters, `[ ] ; ' \ , . / =`, numpad `*`, `/`) then asks the input world's keyboard (vtable+24h 0x79E40, then +4 `get_dik_name` 0x3B9C00: IDirectInputDevice8 GetProperty DIPROP_KEYNAME, `wcstombs_s` 0x420C5F) for the key's name and, when the text edit's locale (`_create_locale(LC_ALL, "")`, 0x34B526, the user's) calls its first byte a letter (`_isctype_l` 0x103), types that byte lowercased (0x4225A9). It never calls `translate_text`. Wine's dinput names a key with GetKeyNameTextW, which winewayland answers with the key's level-0 keysym name in that layout (`add_xkb_layout`: `xkb_keysym_get_name`): `Cyrillic_tse`, so `c`. The window procedure's request check (0x18365: slot 44h) does not count the console; `game_console::on_activate` 0x1C760 / `on_deactivate` 0x1C7A0 (vtable 0x9DC020 slots 4, 8) set and clear console_impl +264h only. The console's font (`ui_font_arial_21_1024`, `init_font` 0x346270, glyphs 0xAA3598) is Windows-1251, and the text edit holds any byte: `insert_char` (0x348000) stores BL as given (no range test; `cmp` with 20h only in the word breaks 0x3487D5..0x348871), the glyph lookup (0x346200, `movzx eax,byte [eax]`, 12 bytes a glyph) reads it unsigned.
- **The console's patch** (`vostok::keyboard_layout::{ConsoleKey, ConsoleShown}`, `vostok::console::ConsoleChar`, `engine_key_text` 0x3B92D0 thiscall): lohook `console.char_typed` at 0x34B4DA (`mov eax,[edi+4] / test byte [eax+2ACh],30h`, 10 bytes; EDI the action): with the action's input world and its keyboard the game's (their vtables 0xA252D4, 0xA25478), `translate_text(dik, &wchar)`; a character the font has is written to the frame's [esp+8] and the hook leaves by `typed` (0x34B5D2: delete the selection, insert [esp+8]); else the replayed code, the original path. Lohooks `console.opened` 0x1C77E and `console.closed` 0x1C7D3 (`mov byte [esi+264h],1/0`, 7 bytes) set one atomic; `window.lang_focus` at 0x18365 (`mov eax,[ecx] / mov edx,[eax+44h] / call edx`, 7 bytes) leaves by `focused` (0x18374, DefWindowProc) while it is set, else replays the check. Checked: `check_keyboard_layout_026g.py` cases 6 and 7.

### 3.69 The desktop's moved keys are moved in the game (written 2026-11-05, README patch 110, the next release's revision; the rules: `keyboard_layout.md`) — PROVEN in the code, keyboard::execute run with Unicorn in both exes; not run in a game

- **The poll** (PROVEN). `vostok::input::platform::keyboard::execute` (0x3B8D20, 0.21d 0x265091; vtable 0xA25478 slot 20h) reads up to 40h events with `GetDeviceData(14h, this+408h, &count, 0)` (the device at +914h, vtable+28h; again after Acquire on DIERR_INPUTLOST or DIERR_NOTACQUIRED). Every successful read joins at 0x3B9147 and stores the count to +404h at 0x3B914B. The loop at 0x3B915E sets `keys[dwOfs] = dwData & 80h` and the flags at +908h: Shift 1 (2Ah, 36h), Ctrl 2 (1Dh, 9Dh), Alt 4 (38h, B8h); `GetKeyState(VK_CAPITAL)` sets 8. process (0x3B9AF0) hands each event's dwOfs to the handlers (down 1, up 2), then every held key (3). Nothing else of the game reads the device's keys.
- **The names** (PROVEN). `get_dik_name` (0x3B9C00, 0.21d 0x265B8A, slot 4, thiscall, ret 0Ch, AL): `GetProperty(DIPROP_KEYNAME, {218h, 10h, key, DIPH_BYOFFSET})` (vtable+14h), then `wcstombs_s` (0x420C5F). Wine 11.8's dinput names its keyboard objects with `GetKeyNameTextW(scan << 16)` on the calling thread (`keyboard_enum_objects`). Those names are the tables of that thread's layout (`NtUserGetKeyNameText`: `KbdLayerDescriptor(GetKeyboardLayout(0))`), the built-in US ones for an HKL no driver layout has: the logic thread's own.
- **Wine 11.8's Wayland driver** (PROVEN in its source, `wayland_keyboard.c`). A key's scan code is `key2scan(evdev code)` (`keyboard_handle_key`): the physical key. The layout's VSC-to-VK table is `scan2vk_qwerty[scan]` (`add_xkb_layout`): the physical key too, so WM_KEYDOWN of the Caps Lock key is VK_CAPITAL under `caps:swapescape`. The key names are `xkb_keysym_get_name` of each key's first-level keysym in that group, and the text is `xkb_state_key_get_utf32` (the Caps Lock key types 1Bh there). winex11 makes scan codes and virtual keys from the keysyms (`nonchar_key_scan`, `nonchar_key_vkey`), so under X11 a moved key arrives moved and names its own code.
- **The patch** (the Rust patch `key_remap`, `rust/patches/src/key_remap.rs`, `vostok/keyboard.rs`, `vostok/system.rs`; `engine_key_name`, and the imports `engine_activate_keyboard_layout` 0xAEFF20, `engine_get_module_handle_a` 0x87003C, `engine_get_proc_address` 0x870084): lohook `keyboard.events` at 0x3B914B (`mov [edi+404h],eax`, 6 bytes; EDI the keyboard, EAX the count). With a layout told (patch 107's atomic) and Wine's ntdll (`wine_get_version`), the 14 function keys' names are read once that layout, lent to the polling thread (`ActivateKeyboardLayout(hkl, 0)`, then its own back). A key named another function key's keysym (`Escape`, `Caps_Lock`, `Control_L`, ...) is moved to it in every event (dwOfs), before the loop and process read them.
- **What changes:** under Wine's Wayland driver, the moved function keys. Nothing under X11 (its names are `Control`, or the moved key's own); nothing on Windows (the system's own remap, Scancode Map, is below DirectInput). Each client's own keys: no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_key_remap_026g.py` (Unicorn 2.1.4): execute whole in both exes, with DirectInput's device, ActivateKeyboardLayout, GetModuleHandleA, GetProcAddress and the CRT's wcstombs_s stubbed, the told layout given through the real message_processor. The patched exe given the physical keys leaves the keyboard (states, events, flags) as the original given the moved ones: no layout told; `caps:swapescape`; the next poll; a new layout with `ctrl:nocaps` (Ctrl's flag); a refused layout; Windows. `align_probe_026g.py` over it. `cargo test` (the moves). **Not run:** a game.

### 3.70 The mouse look's pitch: 16:9's at every window, and "Lock vertical sensitivity" (written 2026-11-05, README patch 112, the next release's revision; the rules: `mouse-pitch.md`) — PROVEN in the code (0.26g, 0.21d, 0.10b's source, 0.69d0), on_mouse_move, the Settings' calls and the death camera run with Unicorn, the menu in Ruffle; not run in a game

- **The look** (PROVEN). `player_input_handler::on_mouse_move` (0x240200, 0.21d 0x17ED3D, 0.10b `player_input_handler.cpp`; thiscall, the input world, x, y, z, `ret 10h`): mode +358h 4 (a spectator) turns nothing. s = +94h (the fov factor) × the option sensitivity (0xA74AEC) × 0.1 (0x921948); the input journal's playback (journal_usage 2, 0xA8394C/0xA83948) takes 0xA9F638 and 0xA9F63C instead. The yaw turn +338h (a half, 0xF66D0/0xF65A0) −= x × (1/180) × π × s radians (0xA2D7E8, 0x9CC970); the pitch turn +33Ah −= y × (1/180) × π × v, v = h / w × s × invert (±1, mouse_invertion 0x1F1D9D3) × 3/π (0xA2DAC4), h / w the render window's (game+5348h, vtable+1Ch twice, floats: 0x2402B0..0x2402ED, `movss xmm1,[edi]` / `divss xmm1,[eax]` at 0x2402E9). The pitch is in look-pitch units. The first-person camera is bone `Item` (`computed_head_transform` 0x2DA4B0), scrubbed at min((pitch + 1) / 2, 0.99999) × the clip's length (`look_time_factor_calculator` 0x2FBF90). In `on_site_camera_look` its x angle is 67.5° at time 0, 0 at the middle and −60.0° at the end, linear on each half (B-spline control points 1.17801 … −1.04711, evenly spaced; decoded again 2026-11-05). So a unit is 60° of view while the pitch is up and 67.5° while it is down. The on-site look clips are the same; the running aimed ones are within 1 %; the grenade hold's is not linear (`mouse-pitch.md`). So pitch radians / yaw radians a count = h / w up, 1.125 h / w down: 0.75 / 0.84 at 4:3, 0.5625 / 0.63 at 16:9, 0.42 / 0.47 at 21:9 (2560 × 1080).
- **The same lines:** aiming and scopes (+94h scales both axes), the warmup camera (patch 31, mode 3). Not the same: the keyboard look actions (`process_first_person_mode` 0x2412F4..0x2413D2, the same v), the journal's recording (`on_match_ready` 0x27AB84), the lobby's character drag (`lobby_camera::on_mouse_move` 0x283E00, h / w × 3/π with no fov factor): left as they are. Patch 46's death camera copied the step (its own code).
- **0.69d0** (PROVEN, `tools/re-kit/v069d`): `player_input_handler::on_mouse_move` 0x20023ECE0 (vtable 0x200959838 slot 2) keeps h / w (the window's integers +20Ch / +208h) × s × invert / (π/3); s = +86ECh × hip_sensitivity or, aiming, aim_sensitivity / 10.
- **The patch** (the Rust patch `mouse_pitch`, patch 112; `rust/patches/src/mouse_pitch.rs`, `vostok/mouse.rs`, `mouse_pitch.toml`):
  - `mouse.pitch_step`, a lohook at 0x2402E9 (18 bytes: `movss xmm1,[edi]` / `divss xmm1,[eax]` / `movss xmm2,[esp+28h]` / `mulss xmm1,xmm2`, branch-free, no relocation). It reads the frame's s ([esp+28h]), the handler's fov factor and mode ([[esp+18h]]+94h, +358h), and the local player's look pitch (handler +334h → the game world, +9Ch → the game, +53ACh → the network client, +4 → the player, +48Ch). It writes XMM1 and XMM2 = s and skips the span; 0x2402FB goes on with the invert and 3/π. **Locked (`Same`, "Lock vertical sensitivity" ticked, the default):** XMM1 = 0.5625 × s, the game's own lines with h / w at 16:9's, bit for bit the original at an exact 16:9 window (1080 / 1920 = 0.5625), and that at every other window, modes 0 and 3 alike. **Unlocked (`Split(v)`):** XMM1 = the factor × fov factor × v × 0.1, the factor making a count's pitch radians equal the yaw's at v: 1 while the look pitch is ≥ 0 (60° a unit), 60/67.5 while it is < 0 (67.5° a unit), and π/3 in mode 3 (the warmup's orbit turns by radians, process_warmup_mode 0x242200). The window-size calls stay (getters; their result is not read).
  - `configs.start` (order 5): `srp_mouse_vertical_locked` (cc_bool, on) and `srp_mouse_vertical` (cc_float, 1, 0.01 to 10 as `mouse_sensitivity`'s registration 0x851EF6; in 1:1 units) are registered, saved, of kind 2.
  - `options.callback` (order 3): `srp_mouse_vertical_locked` ["1"|"0"] is answered with `root.srp_check_option`, and `srp_mouse_vertical` [hundredths "1".."1000"] with `root.srp_slider_option(name, label, hundredths)`. Each saves user.cfg once when given a value. The float is f32(n x 0.01), which is what CLIK's Slider.lockValue gives the stock slider's setter for the same position (a cargo test checks all 1000).
  - `mouse.death_pitch`, an entry: patch 46's `.turn` calls it through its dword at `.srpc`+184h (DEATH_CAMERA_PITCH, which the build writes, `with_death_pitch`). Locked, it answers EAX 0, and the drag keeps its stock step with h / w at 16:9's 0.5625 (.rdata's 0xA2D79C) × 0.9549. Unlocked, it answers EAX 1 and XMM1 v, and the drag's pitch, in radians, turns by v × its step: the yaw's step at v. Without the arena the call is skipped, locked.
- **The menu** (main_menu's `SrpMouseVertical`, `SrpCheckOption` with a tab frame, `Settings.layoutControls`, `MainMenu.srp_slider_option`): the box (ticked by default) and a script-made `SrvOptionSlider` under Mouse sensitivity, with the main slider's range. Ticked, the slider is greyed and shows the main value × 0.5625 (the locked look's looking-up rate in its units), following the main slider's INDEX_CHANGE. Unticked, it is its own, starting from the value it showed. Both are pending changes until Apply; Cancel reverts them. Invert mouse and the Lobby keys move down, and the Chat keys move to the right column under the game-key list, which is shortened (it scrolls); this layout is still open with the owner.
- **What changes:** the turn a mouse count makes, which the input carries (two halves). Worlds and replays take the inputs, so there is no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_mouse_pitch_026g.py` (Unicorn 2.1.4, the arena loaded):
  - the two variables registered once, and the Settings' calls with good and bad values (answers and saves), which the original ignores;
  - on_mouse_move at eleven windows (4:3 to 32:9, three exact 16:9 ones), the look pitch up and down and no local player, the warmup's mode 3, an inverted mouse, sensitivities 0.37 to 10, and fov factors. Locked: bit for bit the original at the exact 16:9 windows, the original's 16:9 pitch at every other window, and the yaw the original's float. Unlocked: a count's pitch radians are the yaw's × v / option to 1e-6 (units × 60° up, × 67.5° down, radians in mode 3), the same at every window. At the greyed slider's value, the locked looking-up rate holds to the slider's 0.01. Mode 4 turns nothing;
  - `align_probe_026g.py` over it.
  
  `check_death_camera_026g.py` adds two split cases (2.35 with the option at 0.5, and equal values). Selftest checks 112 and 46. `scripts/hud-options/check.sh` (Ruffle): off follows the main slider, on is its own, pending, Apply and Cancel, the exe's answers, the tab's two columns with nothing overlapping, and every dictionary's labels inside the column. `cargo test` covers the hundredths and the bit-for-bit `Same` vs `Split`. **Not run:** a game.

### 3.71 A character controller's step never leaves its position non-finite (written 2026-11-07, README patch 118, the next release's revision; board ticket T117) — PROVEN in the code and in the live worlds, player_step's epilogue run with Unicorn in both exes; not run in a game

- **The live case** (PROVEN in the worlds). Match `rec026g_20261106-211841_03439962` (revision 50, a bot match, one human at place 0, the only uploader). Place 12, a server bot, is finite at 539 200 ms: crouched under a ceiling (`can_stand` 0, ceiling normal (0.18, -0.98, 0.12)), on the ground (support normal (0, 1, 0), fall velocity -0.49). It released crouch at 538 950 and walked forward from 539 700. From 540 200 to the match's end (725 450) every world has m_last_pos 0FFC00000h x3 and the speed 7FC00000h. The support normal is frozen at (-0.011, -1.0, -0.027), a surface facing down. The fall velocity grows 9.8 m/s every second without a cap: -3.92 at 540 200 (8 ticks: the body went NaN around 539 850), -1819 at 725 450. So the body was NaN in place 0's game for the rest of the match. In the world the position lives only in m_last_pos and the animation stream's root (the loader rebuilds the body from the animation, 0x2DB89E, then set_transform 0x2DB934), so the stream's three NaN floats are that root (`snapshot_rules.md` 7.2.1). The speed, the bullets' origins and the stream follow from the position.
- **Not a 0 ms step** (PROVEN in the code). `tick_events` (0x2D21E0) runs `atomic_tick`, its only caller, only for a step of 1 ms or more (`sub eax,[ebx+18FC0h] / je`, 0x2D22D6..0x2D22DE). So assign_physics_transform's speed (+334h, length x 1000 / dt ms, 0x2D94C7..0x2D9545) never divides by 0. `stepSimulation` calls `updateActions` only for a time step above 0 (0x9B35E..0x9B375), so `tick`'s first `stepSimulation(0, 0, 1/60)` steps no controller. The speed's NaN is positive; x87's 0/0 would give the negative indefinite. It comes from the NaN position through from_bullet's z negation.
- **Where it starts** (not pinned). player_step (0x7BDA0) copies the position +0B0h to +40h (the working position) and m_last_pos +50h at its start (0x7BE62..0x7BE94). The sub-steps move +40h, and the end writes +0B0h as start + (dt / 0.05) of the move (0x7C169..0x7C797), then rounds +40h and the support normal +2C710h with `round_up` (0x7B7F0, which turns a NaN into a small finite value: re-kit). The position is the ghost object's world transform (the object at +70h, its transform +80h: set_transform 0x7F6D0 writes it with 0x70C20). The step writes it in place and never updates the object's AABB: only set_transform (0x9FF40) and the world's update do, both after the step (assign_physics_transform's 0x2D94C2 in list 4, the world's 0x750FC). `get_corrected_walk_vector`'s unguarded normalisation (0x7B97C..0x7B983) is not it: its NaN takes the unordered branch of the following `comiss` (0x7B9DD) and the walk is returned as it is. What is left is the sweeps (step_forward 0x7D590, step_down 0x7E1B0, step_up 0x7C900) with a capsule that stood up inside the ceiling.
- **The patch** (the Rust patch `controller_position`, patch 118; `rust/patches/src/controller_position.rs`, `vostok/controller.rs`, `controller_position.toml`): `controller.step_end`, a lohook at player_step's epilogue 0x7C7D7 (5 bytes: `pop edi / pop esi / pop ebx / mov esp,ebp`, branch-free; every path joins it, the skip at 0x7C1B5 too; EDI the controller). It reads the position and m_last_pos as their floats' bits (`Position`, finite only). A position with an infinity or a NaN in any float is written back to m_last_pos's bits: the step did not move the controller. A finite position, or a non-finite one whose m_last_pos is not finite either, is left. The restore happens before anything reads the position again: the ghost's transform is that position, and its AABB is next updated from it after the step. So no NaN reaches the broadphase, the speed, the bullets or the animation.
- **What changes:** only a step that would make the position non-finite. Every game runs every controller's step, and the decision depends only on the controller's own bytes, so the patched games agree. A simulation change (`../../crates/session/src/v026g/simulation_changes.tsv`, `next` row). A body caught as the bot was stays where it was (finite, can be shot, its next steps tried again) instead of falling as NaN for the rest of the match.
- **Checked:** `check_controller_position_026g.py` (Unicorn 2.1.4) runs the epilogue in the original exe and the patched one on a made-up controller and frame. 200 finite positions (the live bot's last one, zeros, signed zeros, extremes, denormals, random ones) leave the controller, the stack and the registers byte for byte as the original does. 42 positions with 0FFC00000h, 7FC00000h, a signalling NaN or an infinity in any float go back to m_last_pos with only those 12 bytes changed, and the original keeps them, so it fails the case. A non-finite position with a non-finite m_last_pos is left as the original leaves it. The patch crate's tests (`Position::parse`, `settled`).
- **The world check** (`srp-validate`, `world-frame`): +334h, m_last_pos and a bullet's origin are `Finite` again, an animation floats index is below U and every floats-table entry a number (`MaybeNan` gone). Revision-50 games wrote them NaN; the tightening is for the release after this patch's, once its first live recordings show no NaN.

### 3.72 A kicked game goes back to the lobby (written 2026-11-07, README patch 119, the next release's revision) — PROVEN in the code, on_match_disconnected and close_current_match run with Unicorn in both exes; not run in a game

- **The path of a kick** (PROVEN). srp's `Transport::kick` sends 0xFD, then the ordinary FA disconnect (a lost FD still ends the link: FA, the client's FB, `instant_disconnect(2)` 500 ms later, transport.md section 6). The client's `process_low_level_message` (0x3FDCF0) calls on 0xFD the functor at the connection's +0F0h when one is set (network_client sets none: connect_to_match 0x21BEB0 gives the link only its disconnect callback, +14h, and its packet callback), then `instant_disconnect(4)` (0x3FDF0A, the connection in ESI). That resets the connection (state +154h 3) and tail-calls the disconnect callback +0B0h with the reason (0x3FDFD7..0x3FDFF3): `network_client::on_match_disconnected` 0x21BE50, which clears that callback and calls `close_current_match(4)` through the vtable 0x9FFB14 +58h (0x21BE9A).
- **close_current_match** 0x27A790 (thiscall, `ret 4`). First its guard: when +1F1C60h is 0 it returns with nothing done, for every reason (0x27A7A4..0x27A7AA). That dword is the time rule's state the client keeps for the camera (written only by the time rule's tick of a first-played tick, 0x267AFB, by this function, 0x27A7CF, by the vtable's +14h 0x27B110 and the constructor): 0 from the connection until the first tick played after the first world (the world does not move before it, match.md section 2.1), 1 waiting for players, 2 the countdown, 3 in play, a resync keeping it, and 0 again after a close. Past the guard it is cleared and the reason picks (jump table 0x27A958, `ja` past 5 returns):
  - 0 (a timeout, 0x3FC0BC) 0x27A941: the world ended: `on_finish_match` (0x1F96F0, EAX the game world [this+14h]+18h): game_world::unload (0x1F8B40, which calls network_client::unload 0x27B4B0 through the vtable +28h: the match core +1F1C40h released), then game::switch_to_lobby (0x1ED1E0);
  - 1 ("disconnected_by_connection_lost") and 5 ("disconnected_on_expired_multipacket_ordered_message", 0x3F4C9E) 0x27A867: the log line `network_client::close_current_match [%s]` (the name: 0xA075F4 for 1, 0xA075A4 for 5, else 0xA075D8 "disconnected_by_initiator"; filtered only while [0x1F1D60C] is set), then at 0x27A930 `discard_playing_order(lobby_client(), true)` (0x219960 is this + 1E0h; 0x2717E0 sends `31 <order u32 lobby client +1E57A8h> FF`), then 0x27A941;
  - 2 ("by initiator") 0x27A828: 0xE0 on the match link, then as 1 (match.md section 25);
  - 3 (the 0xEA of the own place) 0x27A806: on_finish_match and the results (0x29AAF0 on the lobby menu [game+5390h]);
  - 4 (0xFD) 0x27A94C: the return. Nothing else: the link already closed, the world left as it was.
  So a kicked game in a match stayed in its world, the state 0 and the match core kept, for good.
- **What the lobby does with `31 .. FF`** (srp, `play.rs::leave`, `left_match` true): it clears the player's match and connect, sends the lobby state (`client_state(Lobby)`), and the results screen if that match has ended and its results are unseen. The game's own end is on_finish_match's lobby. No text is shown: no dictionary key or lobby movie handler is tied to it; the lobby is as after any match (`st_disconnected_from_lobby` is the lobby link's, not the match's).
- **The patch** (`KICK_TO_LOBBY`, `patch_026g.py`; every full build): the entry 4 (0x27A968) is 0x27A930 instead of 0x27A94C. At 0x27A930 the stack and EDI (this) are the case's: the log block before it is balanced (`add esp,28h`), and its buffer's flag [esp+0Ch] is read only at 0x27A920; EBX (the reason) is not read after it. The log line is left out: its name would be "disconnected_by_initiator", the player's own leave. The other entries are as they were; the entry's base relocation stays (an address for another).
- **Each state a kick can come in** (PROVEN in the code unless tagged):
  - in play, waiting or the countdown (state 3, 1, 2): `31` to the lobby and the world ended, as a lost connection. srp's two kicks are here: inputs refused again and again (a game that sends inputs plays) and the restore limit (judged from hash reports: it played).
  - in a resync (between 0xE5 and 0xE8, the world frozen): 0xE5 does not touch +1F1C60h, so as in play. on_finish_match then runs on a world that waits for its 0xE8, as it does at a timeout there (reason 0, any game whose link dies in a resync) [LIKELY safe on that ground; not run].
  - the handshake (0xE3, 0xE4 not yet taken), a level loading, a loaded level waiting for its first world (state 0; the match core is set only by on_match_ready, 0x27AA70, when the level's queries are done): the guard returns, for a kick as for every other reason. Nothing changes there: the game stays on the loading screen or in the free camera, as with a lost link or a timeout before. srp kicks such games since #1492 (`Removal::NoWorldToJoin`: a late joiner waiting for its first world; `Removal::NoWorldToResync`: a game back in its match on a new connection, +1F1C60h zeroed by the previous close). Patch 120 (section 3.74) ends them.
- **Also read:** the 0xEA handler of the own place sends `31 .. FF` itself (0x27C74E..0x27C75A) and tail-jumps `close_current_match(3)` (0x27C774), so a game that never had a world (match.md section 24's farewell) tells the lobby it is back but stays where it is: the guard. In a journal played back ([0xA8394C] set and [[0xA83948]] 2) close_current_match ends the game (`vostok::debug::terminate` 0x113580, "No more records in the journal", 0x27A7D5..0x27A7EE).
- **What changes:** the end of a kicked game only. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_kick_lobby_026g.py` (Unicorn 2.1.4) runs on_match_disconnected to its `ret 4` in the original and the built exe on a made-up network client of the game's vtable (close_current_match and lobby_client run as they are; the link's +14h, discard_playing_order, on_finish_match, show_match_statistic and the log stubbed and written down), for the states 0 to 3, the log on and off. Reason 4: the original ends nothing in any state; the build tells the lobby (`31`, the lobby client, true) and ends the world in 1..3, exactly reason 1's calls less its log line, and nothing in 0, as reason 1. Reasons 0, 1, 3, 5 give the original's calls in the build; ESP, EBX, ESI, EDI, EBP as the caller left them, and the state 0, in every run. **Not run in a game.**

### 3.73 Forest Protection's glow and the leg quarters (written 2026-11-05, the quarters 2026-11-06; README patch 111, the next release's revision; the rules: `artefact-skills.md`, "Forest Protection" and "Leg quarters") — PROVEN in the code, the player tick, the effect's query and callback, the clock and the cook run with Unicorn in the built exe; captured in a local two-client match

- **The condition** (PROVEN). The anomaly hit (0x332810): a hit with an owner (hit+20h) on a player whose damage-zone count (+2E4h, `inc` 0x319967 in damage_zone_core's enter, `dec` 0x31980B in its leave) is above 0 is x `apply_modifier(kit, 41, value, 1)` (0x33285C..0x33286A): `incoming_weapon_damage_in_anomaly`, max(0, 1 + sum) of the current kit (+115h). The glow shows while that factor is below 1, the count above 0 and the player alive (+33Ch): read from the world, so every game shows it on every player. Nothing reads the skill's id (Forest Protection, 523 since 2026-11-07, was 511): modifier 41 alone.
- **Playing an effect on a player** (PROVEN). A player's game_effect_player (+358h) plays a list (+2Ch the first node, each +4Ch the next; a node's +0 its effect, +30h its time calculator; `add` 0x2DE090). An emitted effect's +10h is the game_effect_resource that made it (0x329072). The player's own calculator is its +394h, a default clock its hit effects are played with (0x32A37A). `game_effect_player::remove` 0x2DE350 (EAX the effect player, ECX an effect it plays) is how damage_zone_core stops its inside effect (0x31A255): re-kit rows, not used.
- **In the simulation, not after it** (found in the local match): an effect added at `game_world.after_move` is gone at the next frame (a rollback restores the effect list from the world's history and the re-simulation does not add it again), so it was emitted again every frame and never seen. Added in a player's simulation tick it is in the history, as the artefacts' own glow (added at their activation) is.
- **The resource** (PROVEN). A game effect resource is class 109 (the cook's constructor 0x2EC6EB; damage_zone_core_cook asks its `game_effect_on_inside` so, 0x311339); a request's path is the effect's name, its config `gameplay/effects/effect_<name>.options` (translate_query 0x2EC86C). The first result's resource is at queries_result+12Ch (damage_zone_core_cook::process_resources 0x311396), its count +D0h (0x3113BF). A restored effect names its resource by pointer when it has no registry index (+118h -1, 0x2E5BB6), so the kept resource outlives every effect of it.
- **The patch** (the Rust patch `forest_glow`, `rust/patches/src/forest_glow.rs`; the native side `vostok/effect.rs`): `battery.carrier_tick` (base_player::tick, every player every simulation tick, order 3 after the battery carrier's and Resonance's re-selection): at the first one the effect `forest_protection` is asked (`vostok::resources::query_effect`, tag 1), its callback (`resources.query_done`) keeps one reference for the process; then a player that shows the glow and plays no effect of that resource gets one, at its time (+324h), kind 2, with its own calculator (+394h). `medical.effect_clock` (order 2 after Medic's): for an effect of the kept resource the calculator's player (+394h back) decides: interval 0, time 0 (the artefact's frozen glow), ended when the player no longer shows the glow; any other effect goes on to the native calculation. `medical.effect_capacity` (order 2): 20 instances for `forest_protection`.
- **The leg quarters** (2026-11-06): besides Forest Protection's glow, `artefact_leg_<spring|lifebone|onyx>_<1..4>` (pack artefact-glow@13). At the tick, a kind's passive copies counting for the player (`world::Player::passive_copies` in `vostok/artefact_skills.rs`: own carried copies giving their passive and `shared`'s passives, Resonance's own counting and room, at most 4; none when dead or out of the roster) light quarters 1..count; the player's calculator ends quarter n when the count is below n. The thirteen effects are one query of thirteen class-109 requests and no user data (as the artefact cook's three, 0x25E91A); result i's resource is at queries_result+12Ch + i x 2E0h. `kept_clock` takes the kept set and the effect's index.
- **Who sees the quarters** (2026-11-06): the game's local player (the world's game's network client's +4, `world::Player::local_player`) decides, read at each tick and in the calculator into `Quarters` (Shown or Hidden): Shown when its current kit has Artifact Sight (513, modifier 40 bit 12, patch 109's `Skills::sight`), or with no local player (a spectator, a replay); Hidden otherwise, its own quarters included. Forest Protection's glow is not gated. Its effect is on the arms since pack artefact-glow@10 (a dark-grey smoke around the arms since @12), and every effect of the patch is a composite with a first-person twin without the point light and haze.
- **The viewer's kit** (2026-11-07, the owner's test: Artifact Sight stopped showing after a kit switch): the network client's local player (+4) is one kit's object and stays it after a respawn in another kit (each kit of a place is a player object of its own, its kit byte +115h fixed at 0x2D6A20; the game itself takes only its place, 0x243940). The gate reads the local player's place's current kit's object (core_active_player 0x2D0AB0: the place entry's +0Ch kit), the local object only when the place has none (`world::Player::viewer_artefact_skills`).
- **A place's third-person presenter** (2026-11-07, PROVEN in the code; the owner's test: after B's respawns with a kit change, B's legs lit on B's game, not on A's): a player's game_effect_player hands its effects to the presenter its +390h names (game_effect_player +38h), and a third-person presenter (0x297570; one a place, held at [player+F478h]+22CCh + place x 220h) plays them on the player its set_player (vtable +20h, 0x297750: particle presenter +8h's +8h, sound presenter's +0C0h) was last given. set_effect_presenter 0x1F3740 (ESI the player, EDI the holder) clears the old holder's presenter (vtable +4), sets the new one's player and, on a change of holder, the effect player's +38h and presents its effects again (game_effect_player::represent 0x2DE560, `ret 4`: clear, then each effect of +2Ch on at its time). player::initialize 0x1F2540, which the respawn's spawn runs on the place's current kit's object at every spawn (0x316E70, vtable +1Ch), calls it only while +390h is the player's own default (+3A8h, 0x1F255E), i.e. at that object's first spawn; deserialize 0x1F39A0 the same. So after kit 1's first spawn, a respawn in kit 0 leaves the place's presenter playing on kit 1's object, out of the world: every other game shows none of the player's effects (stock and ours) until kit 1 is played again. The fix (`world::Player::take_its_presenter`, at the start of the glow's tick): the place's current kit's player whose effect player names its place's holder (not the first-person presenter the camera's attach gives, 0x242C6C, nor its own default) while the presenter plays on another object gets it back through set_effect_presenter and represent; logged `forest_glow: place N's presenter back on its current kit`. Read from the world at each tick, so a late join's load and a rollback are covered as a spawn is. Patch 117 (README "A presenter ignores an effect it does not hold", main's #1467) is another stock bug of the same presenters: a stop or update of an effect a presenter holds no entry of (after base_player::remove or this hand-back cleared it) erased before the list; it guards that, this gives the presenter back to the right object, so both stay. `check_forest_glow_026g.py` sends both presenters such a stop after the hand-back.
- **Shared with Medic:** the emitted effect, Medic's static timed clock and the cook's instance count moved from `vostok/medical.rs` to `vostok/effect.rs`. hooks_026g.py: two patches' handlers of one callback site are not a chain, and a callback is not in the span audit (a callback rewrites nothing).
- **What changes:** an effect only: nothing a match computes reads one (kind 2, the local visual stream); no row in `simulation_changes.tsv`.
- **Checked:** `check_forest_glow_026g.py` (Unicorn 2.1.4, the built exe, the medical checks' player fixture): the tick chain and the default clock chain as the game runs them; the query once (forest_protection, class 109, one request, tag 1) and the callback through the game's invoker (one reference kept); played exactly while alive, in a zone and a rank in the current kit (both kits, two places, ranks 0 and 1, zones 0 and 1, dead), once, with the player's calculator; that calculator ends it when the condition ends and leaves other effects to the native; 20 instances, Larkspur's still 20. `check_medical_skills_026g.py`, `check_battery_progress_026g.py` (query_resources stubbed in its fixture), `check_music_026g.py` (the first track's tag is 3 now), `check_artefact_carry_026g.py` pass. `cargo test`, `cargo clippy --all-targets`. A local match (two clients, a render-only edit list of spawns at level_05's radiation zone): the glow on the protected player, seen by the other (`private/renders/artefact-tree/`).

### 3.74 A match closed before it played (written 2026-11-07, README patch 120, the next release's revision) — PROVEN in the code, each site run with Unicorn in both exes; the load-then-close of a loading level LIKELY safe (below); not run in a game

- **The lifecycle of a match on the client** (PROVEN):
  - the lobby's 0x82 (lobby_client 0x274A95: status +1E5790h := 2) calls network_client::connect_to_match (vtable +10h, 0x21BEB0): the link's disconnect callback (on_match_disconnected) and connected callback set, the handshake's phase +1F1C64h := 0 (0x21C07C). It returns early only for the link's own session (0x21BED5);
  - 0xE3: phase 1 (0x27A348); 0xE4: process_static_match_info (0x27B880): lobby_menu::switch_to_level_loading (0x27BEA0, which shows the loading screen, show_loading_screen 0x2203A0, and disables the off and settings buttons), then query_players (0x27AED0), which calls game_world::load (0x27B09E) with on_match_ready (0x27AA20) as its callback; phase 2 (0x27A38D). game_world::load sets the loading flag +4E20h (0x1F8CB4). The lobby scene stays the active one;
  - the queries done, game_world::on_project_loaded (0x1F8650) keeps the scene's resources and then, for a client with bandwidth (network_client's vtable +20h, 0x372420: always) whose lobby status is 0 (the lobby), unloads the world, hides the match making and clears the loading flag, and returns without the callback (0x1F8AF3..0x1F8B21). Else it calls on_match_ready (0x1F8B30): the match core +1F1C40h set, set_game_project (0x27AB1F: game::switch_to_game_world 0x1ED170, so lobby_menu::on_deactivate hides the loading screen, 0x21D54A, then the loading flag cleared, 0x1F862F; the portal system queried, 0x1F8580), and 0xDA (0x27AEAE);
  - the first world and the first tick played: +1F1C60h 1..3 (0x267AFB). Every close past the guard ends with on_finish_match: game_world::unload (network_client::unload: core released, phase 0) and game::switch_to_lobby. So after a close: state 0, no core, not loading, phase 0, the same as a handshake's phase 0;
  - the 0xEA handler skips the message with no core (0x27C6A2): in the handshake and while loading it closes nothing and tells the lobby nothing;
  - the menu's leave_match is close_current_match(2) (0x1FF70C); its logoff is network_client::disconnect (vtable +14h, 0x27B110: with the state 0 it closes nothing, not even the match link's callback) then switch_to_login (0x1FF736);
  - srp's lobby answers `31 .. FF` with 0x85 00 (`play.rs::leave`) and sends 0x85 00 unasked when a match is over (`queue_status`, the match's end). 0x85 00 sets the status 0 (read_status_info 0x270112) and lobby_menu::on_client_status_received (0x21D7D4) hides the match making, and calls game::switch_to_lobby when the lobby menu is not the active scene (the world is not unloaded there).
- **The patch** (`unplayed_match`: `rust/patches/src/unplayed_match.rs`, `vostok/match_close.rs`; sites `unplayed.*` in `sites_026g.tsv`). One state, `Closed`, `Open` or `Abandoned(reason)`, and one transition function over five events:
  - `unplayed.connect` (0x21C07C, 10 bytes): `Open`;
  - `unplayed.sign_off` (0x27B110, 6 bytes): `Closed` (a logoff gives the match up; a later link drop must not switch the login screen to the lobby);
  - `unplayed.close_guard` (0x27A7A4, the guard's cmp, 6 bytes; EDI the client, [EBP+8] the reason): the state not 0: `Closed`, the game's path. The state 0 and `Closed`: the guard's return (closed already: after a 0xEA close a later kick stops here). The state 0 and open: with the match core set (loaded, no first world) `Closed` and the exit `played` (0x27A7B0, past the guard: the reason's own path, the jump table); loading: `Abandoned(reason)`, the guard's return; neither (the handshake): `Closed`, `discard_playing_order(lobby client, true)` (`31 .. FF`), the guard's return;
  - `unplayed.load_end` (0x1F8AF3, the abort's cmp, 7 bytes; EAX the lobby client): an open or abandoned match whose lobby status is 0: the exit `load` (0x1F8B24, the callback: on_match_ready), `Abandoned` (reason 0 when it was open). Otherwise the game's test;
  - `unplayed.ready_end` (0x27AEBF, on_match_ready's pop edi / pop esi / pop ebx / mov esp,ebp, 5 bytes; [ESP+18h] the client, 0x27AA39): `Abandoned(reason)`: `Open`, then close_current_match(the client, reason) (engine row `engine_close_current_match`), which the guard takes past it (the core set), and the epilogue.
  New engine row: `engine_discard_playing_order` (0x2717E0, stdcall). New fields: network_client `game` (+14h), `play_state` (+1F1C60h), game_world `loading` (+4E20h), lobby_client `status` (+1E5790h), the frames `close_match_frame` (reason, EBP+8) and `match_ready_frame` (client, ESP+18h).
- **Each state** (PROVEN in the code; the check's runs):
  - the handshake: `31` once; nothing else (no world exists; game_world::unload of a world never loaded in the session hands 0x22140 the world's scene reference, 0 before the first load, 0x1F8C83..0x1F8C8E: not proven safe, so not done). srp's 0x85 00 then hides the match making; the lobby scene was the active one throughout;
  - a level loading: the close waits for the load's end, then the reason's own close. srp's 0x85 00 before the load ends: the load goes on and closes as a timeout (or the reason that came first);
  - loaded, no first world (NoWorldToJoin, NoWorldToResync after a new connection, a 0xEA farewell, the menu's leave): the reason's own close at once, as a played match's;
  - played (1, 2, 3, a resync): unchanged; closed: unchanged.
- **Why not end a loading level** (the alternative not taken): the resource queries have no cancel, their callbacks (on_project_loaded with on_match_ready bound to the client) run whatever happens; the game's own abort is the lobby status 0 at the load's end, and it leaves the loading screen up on the lobby scene (show_loading_screen(false) is only lobby_menu::on_deactivate's, a scene switch that the abort does not make). Letting the load finish and closing then is the game's normal end of a loaded match: a scene switch to the world and back, every step one the game makes after any match.
- **LIKELY, not proven:** the close at on_match_ready's end runs inside the load's callback, right after the world is shown: the game's own abort unloads inside the same callback (0x1F8AFC), and set_game_project switches scenes there, so both kinds of step have a precedent there. The portal system set_game_project queried (0x1F8580) may arrive after the world is unloaded: on_portal_system_loaded (0x1F91D0) sets the world's +4D3Ch and the kept render and sound scenes, which unload does not release; never seen, as no match ends that soon after its load in the original.
- **Not handled:** a close by the menu's leave_match while in the handshake (the lobby scene has no such menu item that I found; not checked) would tell the lobby `31` and leave the match link up. Not run in a game.
- **What changes:** the end of a game whose match never played. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_unplayed_match_026g.py` (Unicorn 2.1.4) runs, in the original and the built exe, connect_to_match's span, on_match_disconnected to its `ret 4`, on_project_loaded from its abort test to the abort's unload or the callback, on_match_ready's epilogue to its `ret 4` and network_client::disconnect, on a made-up network client (discard_playing_order, on_finish_match, show_match_statistic, the link's calls and the log stubbed and written down), the patch's state carried between them: the handshake (reasons 0, 1, 2, 4, 5: `31` once), loaded (every reason: its own close, once), loading (every reason but 3, with and without a 0x85 00: nothing, the load on, the close at on_match_ready's end, once), a 0x85 00 alone while loading, no match open, a logoff, played states 1-3 (patch 119's path, then the guard), and a game back on a new connection kicked before its world. The original ends nothing in any state 0 case. The patch crate's `step` tests.

### 3.75 The resources helper and render arenas' defaults: 32 and 320 MiB (written 2026-11-09, README patch 124, the next release's revision) — PROVEN in the code, both option reads and registrations run with Unicorn in both exes; the sizes measured in a game as options; the built exe not run in a game

The owner's runs (2026-11-09, the rev54 test build, one headless client and 19 server bots in recorded live players' gear, live content, an empty `streamed_textures`, about 800 camouflage/decal bakes in the load): 0 of 4 loads got through, two with `out of memory in arena "resources helper allocator"` (7 787 344 of 8 388 608 bytes used at the dump), two with `out of memory in arena "render"` (206 315 000 and 207 461 880 of 234 881 024 used: a large bake's block no longer fits). With `-rh_allocator=32 -render_allocator=320` beside the launcher's `-mt_allocator=768 -minimum_resources_memory_size=768`: 3 of 3 clean, the startup dump showing 33 554 432 and 335 544 320 bytes. Logs: `private/local-clients-bake-stress/runs/before5-t3..t5`, `before-rh-t1..t3`.

- **The helper arena** (PROVEN). `vostok::memory::preinitialize` (0xE0F20 .. 0xE1111; 0.21d 0xAE85F, 0.10b `memory.cpp`), past the resources-manager test (byte [0xA71F77], 0xE1054): `lea eax,[esp+0Ch]` / `push eax` / `mov esi,0A80380h` (the key rh_allocator, "set maximum memory for resources helper allocator, Mb"; its name at +210h, 0xA80590) / `mov dword [esp+10h],800000h` (0xE1099, the default in bytes in the u32 the reader writes to) / `call 0x141B0` / `test al,al` / `mov eax,[esp+0Ch]` / `je` / `shl eax,14h` (a value given, MiB). Then the record {0xA80088 the allocator, size, 0, 0x9E5B9C "resources helper allocator"} goes to `register_allocator` (0xE21C0) at 0xE10D7. 0.10b had `8*Mb` there with no option.
- **The render arena** (PROVEN). `vostok::engine::engine_world::engine_world` (0x13660 .. `ret 10h` 0x13C09; 0.21d 0x12735, 0.10b `engine_world.cpp`, there `256*Mb`): after "engine" (64 KiB), `push ecx` (&[esp+18h]) / `mov esi,0A7C088h` (render_allocator, "set minimum memory for render allocator, Mb"; its name at +210h, 0xA7C298) / `mov edi,0E0h` (0x13A95, the default in MiB) / `call 0x141B0`; a value given: `cmp edi,0E0h` / `sbb` / `neg` / `neg` / `lea eax,[edi-0E0h]` / `and` / `sub` (0x13AA7..0x13ABB): EDI = max(value, 224); then `mul` by 100000h into a u64, the allocator engine_world+228h, the name 0x9DB590 "render", `register_allocator` at 0x13AF4. "Minimum" is that floor.
- **The reader** (PROVEN). `is_set_as_number<unsigned int>` 0x141B0 (0.21d 0x12EF0; ESI the key, entry ESP+4 the u32, `ret 4`) calls `is_set_as_number` 0xDDF20 (0.21d 0xAC7B6; EDI the float): the key's state (+224h) 0 parses the command line, 1 (absent) returns 0, 3 (a number) copies the float (+20Ch); another state asserts. The float is truncated (fistp, control word OR 0C00h) into the u32 only when it returns 1, so the caller's default stays otherwise.
- **The address space** (PROVEN in the logs and the sum; the rest of the sizing INFERRED from 0.10b `memory_win.cpp`, its messages in 0.26g). `memory::allocate_region` (0xE1120; 0.21d 0xAE992) hands the registered arenas to `platform::allocate_arenas` (0xE9580), which sums them (0xE98A0..0xE98AE) with 8 MiB for each thread's stack ((threads x 2 + 8) x 8 MiB, 0xE98C6) as "engine(fixed)" and reserves them (one block, else region by region; a region that does not fit asserts), the resource arenas sized from the address space left after the fixed arenas, at least `minimum_resources_memory_size` (768 MiB, patch 37), and the video budget from what remains (CHECK_OR_EXIT "Not enough memory" when not even the minimum fits). In the logs: the engine's arenas 1 944 846 328 -> 2 070 675 448 bytes (+120 MiB), the resource arenas 512 + 256 MiB in both, the video budget 1 848 233 992 -> 1 722 507 272 bytes, of the 4 GiB of the large-address-aware process. The 120 MiB are reserved and committed at the start (VirtualAlloc MEM_RESERVE | MEM_COMMIT), resident only when used. A 2 GiB process was already short with patch 37's floor; nothing changes for it.
- **Nothing else reads the old sizes** (PROVEN for the immediates): the size goes to the registration record and from it to the arena; no other `.text` immediate 800000h is a helper-arena size (the others: a thread's stack, 0xE37BA; 8 MiB a stack added to the fixed sum, 0xE98C6; flags), none 0E000000h. The allocator 0xA80088 is used through its vtable.
- **The patch** (`ARENA_DEFAULTS`, the builds with the late join): 0xE1099 `C7 44 24 10 00 00 80 00` -> `C7 44 24 10 00 00 00 02`; 0x13A95 `BF E0 00 00 00` -> `BF 40 01 00 00`. No base relocation under either. Past 32 or 320 MiB the arena still ends the game ("not enough memory for arena [...]", out_of_memory_with_crash 0xE4D70). A command-line value gives the size it gave before; a render value under 224 still gives 224.
- **What changes:** two arenas' sizes. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_memory_defaults_026g.py` (Unicorn 2.1.4), both spans to the registration call in the original and the build, the native 0x141B0 with 0xDDF20 stubbed (absent, not a number, values); the self-test's general write rules (test_writes) on the default build; the default build against the build without `ARENA_DEFAULTS`: 4 bytes (file 0x2E96, 0x2E97, 0xD049F, 0xD04A0) and the PE checksum. **Not run in a game.**

### 3.76 The game reports its memory (written 2026-11-09, README patch 126, the next release's revision) — PROVEN in the code; the walk and the codec host-tested; not run in a game

The rules are in `memory-report.md`. What the report reads, and why it calls nothing of the engine's:

- **The arenas' list** (PROVEN). [0xA808FC] points at a fixed_vector of allocator_data records, {begin, end, capacity end}. `dump_statistics` 0xE1370 loads it at 0xE1379..0xE1385 and steps 18h a record (0xE13F1). A record is {+0 the allocator, +8 the arena size u64, +10h the arena's start, +14h its name}, the same as 0.10b `memory.cpp`. `allocate_region` 0xE1120 adds "resources (managed) allocator" with the allocator 0x21E51E8 (0xE1220) and "resources (unmanaged) allocator" with 0xA800B4 (0xE1262).
- **The engine's "used"** (PROVEN). `dump_statistics` calls each allocator's vtable +8h (total_size) and +0Ch (allocated_size) (0xE13AC, 0xE13B9), the figures of its "memory stats for arena" lines and of the out-of-memory dump (0.10b `out_of_memory_with_crash`). For `doug_lea_allocator` (vtable 0x9E68DC) both hand the mspace at +14h to `internal_mallinfo` 0xFF200: total_size is its +14h `usmblks` (max_footprint, 0xE5240), allocated_size its +1Ch `uordblks` less 1E0h (0xE5300..0xE5310), the mspace's own chunk. internal_mallinfo takes no lock. It walks every chunk from `align_as_chunk(seg.base)` while the chunk is in the segment, is not top and is not the fence post 7, adding each chunk without its in-use bit (2) to the free bytes, which start at topsize + 28h (0xFF239..0xFF2C0). The allocator also takes the arena's owner thread id for the call (0xE51B8..0xE51D3).
- **Why not call it** (PROVEN in the code; the failure not seen). The arenas have no lock and are used from several threads: the render thread, the resources thread, sound. A chunk header read in the middle of a split or a merge can be any word inside a free chunk. Size 0 never moves the walk, so it loops for ever, and the swap of the owner thread races with the owner's own calls. `vostok::memory` walks the same way itself, reading only words inside the arena, after `VirtualQuery` says the arena is committed and readable. A walk that meets a size under 16, leaves the segment off a boundary or passes 2^20 chunks is unknown (`srp_validate::memory::Mspace::usage`). A walk that ends cleanly can still be slightly stale: top and topsize are read before the walk, and another thread may move the top or split a chunk while it runs.
- **The mspace** (PROVEN, dlmalloc 2.8). `create_mspace_with_base` 0x101280 calls `init_user_mstate` 0x101190. The state sits 8 bytes into the base, its chunk 1E0h (head 1E3h, 0x1011C6). seg.base +1BCh is the base, and seg.size +1C0h, footprint +1B0h and max_footprint +1B4h are all the capacity (0x1011E2..0x1011F4). So **a fixed-base mspace keeps no high-water mark**. top +18h and topsize +0Ch are what follows the state, less the 28h foot (0x101251..0x10125D), and seg.next +1C4h is 0 (the memset of 1E0h, 0x1011B6). The out-of-memory callback is at +1D4h and its parameter at +1D8h (0x1012D4).
- **The count from the free lists** (PROVEN in the code, 2026-11-29). Walking every chunk of the heaps took 18 to 20 ms of the game's thread at each report (a match's first world and its close; the render heap 16 ms of it), and 170 to 430 ms where the render heap's pages had been swapped out: the walk reads a word of every chunk. The count reads the free chunks only: the report took 3.5 to 4 ms in the same rig (the render heap 2.2 ms, the VirtualQuery pass over the address space 1.1 ms), and its figures were the walk's in all 16 arenas at both reports. The report now counts the same free chunks where dlmalloc keeps them (`Mspace::usage`), a word read a free chunk: the designated victim (dvsize +8h, compared with a small request at 0x101372), the 32 small bins at +28h (a bin's chunk 8 bytes a bin, its first chunk at +8h: `lea eax,[esi+ebx*8+28h]` and `mov edi,[esi+ebx*8+30h]` at 0x101411..0x101418) and the 32 tree bins' roots at +130h (`mov ecx,[ebx+eax*4+130h]` at 0x100394), each tree node's ring (fd +8h) and its children (+10h, +14h), of the bins whose bit smallmap (+0h) or treemap (+4h) sets. A small bin's list alone does not say it is empty: mspace_malloc takes a bin's last chunk by clearing its bit (0x10141F..0x10142E) and leaves the bin's fd at that chunk, which is then in use or merged into another (unlink_first_small_chunk; the first rig run of the count without the maps found such a stale list in 7 of the 10 heaps). Every free chunk but the top is in one of them (dlmalloc 2.8 has no fast bins), so the figures are the walk's. A list that leaves the heap below the top, meets a chunk in use or of another bin's size, or passes 2^20 chunks is unknown, as a torn walk is. Patch 127's profile keeps the walk: it wants the free blocks in address order.
- **The other kinds** (PROVEN in the code). `managed_allocator` (vtable 0x9E602C): total_size is [+30h], allocated_size [+30h] - [+28h] (0xE0E40, 0xE0E50). These are two counter words; 0.10b says `total_size() - get_free_size()`, and it defragments, so there is no free block to report. The multithreaded arena ("global multithreaded", 0xA8001C, vtable 0x9E6000): total_size is [0A2B5254h], the region's size (0xEB5F0); allocated_size walks ptmalloc3's arenas from 0x1BFAC90 with internal_mallinfo and no lock (0x107260). Its region {base 0A2B5250h, size, free 0A2B5258h} gives ptmalloc3 pages from a first-fit free list (0x10F8C0, under the spin lock 0x1BFAEBC in 0x106A90) and takes them back (0x10F980). size - free is the bytes taken, two words. Every other kind (the process heap 0x9E6058, the resources links 0x9E6084, ...) is told as unknown.
- **The video budget** (PROVEN). `platform::allocate_arenas` 0xE9580 writes the detected video memory (u64 0x1B3A1F0) and the budget (u64 0x1B3A1F8) at 0xE991D..0xE992E and 0xE9C4C..0xE9C5C (0xE9CF3 when it is set from a value). dump_statistics prints the budget as "video memory stats for engine" against the detected size (0xE195D..0xE198D).
- **The address space**: `VirtualQuery` (the exe's import, IAT 0x870168) from 0 to the end, summing MEM_FREE regions.
- **The send**: patch 97's 0xE0 path, made one (`Connection::room_for` / `carry`, for its receipts too): every part at once when the pool has room for them and late join's 16, or none.
- **The server's transport**: a native datagram can keep its multi bit, and in a multi datagram an 0xE0's length is the extension's own. `udp-transport`'s `carrier_len` takes a report's from `srp_validate::report::carrier_len`, the codec's: header 15 bytes, the moment and count 2, 46 a record, 1 to 10 records. An older server cannot measure it. It reads the E0 as an empty leave and refuses the whole multi datagram (id FFh), so the server ships with the patch or before it.
- **Sites**: `world_load.loaded` (order 3, after patch 97's receipt and patch 109's skills) and `match_recovery.close` (order 1; patch 97's own clear is now order 2). Both were already hooked; no new site.
- **What changes:** two snapshots a match on the game's thread, the log lines, and the carriers. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `srp-validate`'s tests (the codec, the generic carrier against receipts and an older server's chunk parser, the heap walk on made-up arenas, torn and endless walks included); the patch crate's tests (the once-each state machine) and Clippy; the match server's test (a report and its copies logged once a part, another match's not at all, no one kicked). Unicorn: none. The reader only reads memory and calls VirtualQuery, and no game code is changed but the two hooks' chains (`hooks_026g.py --check`, `link_026g.py --write`). **Not run in a game.**

### 3.77 An engine thread's stack: 2 MiB, not 8 (written 2026-11-09, README patch 128, the next release's revision) — PROVEN in the code (spawn run to CreateThread with Unicorn in both exes); no frame above 2 MiB on a players' path but `-net_stats`'s (every `_chkstk` read); RUN in a game under Wine (the stacks 2 MiB, the deepest 540 KiB; 3 of 4 stress loads clean, the fourth full in the multithreaded arena as one of two loads with 8 MiB); not run on Windows

The memory audit of 2026-11-09 (`private/memory-audit/report.md`, item 1; under Wine, the bake-stress rig: one headless client, 19 server bots in recorded live gear, map 61, 777 camouflage/decal bakes, about 5 minutes in the match, a 24-thread CPU): 57 anonymous mappings of 8184 KiB plus a guard page, 456 MiB of the process's 4 GiB; the deepest touched 536, 384, 144, 76 and 68 KiB, 51 of 56 never above 64 KiB, in two runs.

- **The size** (PROVEN). `vostok::threading::spawn` (0xE3770 .. `ret` 0xE381D; 0.10b `threading_functions.cpp`, there `8*1024*1024 + stack_size`): EAX the name for the log (0: the debugger's, entry ESP+4), ECX the function, entry ESP+8 the hardware thread, entry ESP+12 tasks awareness, caller-cleaned. It fills a thread_entry_params on its stack (+20h the names, +28h the hardware thread, +30h processed, +34h tasks awareness), then `mov edx,800000h` (0xE37BA) / `mov ecx,edi` / `call 0xE0930`, and yields (SwitchToThread, else Sleep(0)) until the new thread sets processed. 0.26g drops 0.10b's requested size: every thread gets the same 8 MiB.
- **CreateThread** (PROVEN). `vostok::threading::spawn_internal` (0xE0930, 0.21d 0xAE43F): CreateThread(NULL, EDX, 0xE0910, ECX, 0, &id) at 0xE094A (import 0x870124); on failure GetLastError and FormatMessageA into the log (0x111ED0); the handle closed (0xE0A4E); EAX the id. Flags 0, no STACK_SIZE_PARAM_IS_A_RESERVATION: the size is the commit, and the reserve is the commit rounded to 1 MiB since it is above the exe's SizeOfStackReserve (1 MiB, SizeOfStackCommit 4 KiB). 2 MiB is then reserve and commit.
- **The threads** (PROVEN for the callers; the count from the run). The 11 calls of 0xE3770: splash (0x1246F), sound (0x1996C), network (0x19C2C), logic (0x19F8D), the editor's (0x1B144, `initialize_editor`), process termination (0x1B635), hdd and dvd (0x1B979, its helper 0x1B8B0 called twice), res_man (0x1BFBC), res_cook (0x1C0C6), test watcher (0xE67F8) and the task pool (0xFC4F1, `thread_pool::initialize` 0xFC350, "task #%d" 0x9E8A7C). The pool is made at 0xE427A (`thread_pool::thread_pool` 0xFC090, `ret 0Ch`) for 2 x min(32, cores) task threads (0xE425E..0xE4272). The only caller of spawn_internal is spawn (0xE37C1). The game's main thread runs the render (0.10b `engine_world::tick`) on the exe's 1 MiB; the logic thread runs `game::tick` (game vtable 0x9FAC8C slot 8, 0x1EC890).
- **The fixed budget is kept** (PROVEN, unchanged). `platform::allocate_arenas` (0xE9580) adds (threads x 2 + 8) x 8 MiB (0xE98C2..0xE98CB, 8 MiB at 0xE98C6) to "engine(fixed)" before it sizes the resource arenas and the video budget from the address space left. Untouched, so both come out byte for byte as before; the 6 MiB a thread freed are simply free. Lowering that term too (INFERRED, never seen) would also keep a CPU of 64 or more threads from the "Not enough memory" exit: (64 x 2 + 8) x 8 = 1088 MiB counted there, where the pool's cap of 32 makes only 2 x 32 + 9 threads.
- **Frames** (PROVEN for the frames; LIKELY for the callers' reach). MSVC calls `_chkstk` (0x429F20; `push ecx` / `lea ecx,[esp+4]` / `sub ecx,eax` ..., touching each 4 KiB page from the top down) for every frame above a page: 1754 calls with `mov eax,<size>` just before. Above 256 KiB: `survarium::network_client::draw_match_stats` 0x27F780, 5AB554h (5.8 MiB); `vostok::render::static_render_surface::add_shadow_vertices` 0x16E550, 260024h (2.4 MiB, its two vectors on the stack); `vostok::render::on_fs_iterator_materials_ready` 0x1176E0, 8C15Ch (560 KiB); three `vostok::render::scene::gather_streamable_textures` 0x1553C0, 0x154E70, 0x155300 (4568Ch, 4501Ch, 45014h); then nothing above 72 KiB (the probes at 0x3BF26B 1202Ch, 0x3C24F5/0x3C2B65/0x3C31D5 11280h, 0x3DCB9B 111DCh, 0x28D33B 102CCh). The 21 other calls: small constant sizes (4 to 28h) and one `alloca(0+18h)` in game_world_core::move (0x2D2EAB).
  - draw_match_stats is network_client's vtable slot 6Ch (0x9FFB80). Its one call, `game::tick` 0x1EC94C, is taken only when the network client is there (game+53ACh) and the byte game+5870h is set; `game::game` sets it (0x1E9B84) when the command-line key `net_stats` (0xA9CBE0, "net stats", state +224h not 1) is given. With patch 128 `-net_stats` overflows the logic thread (a crash). No launcher, script or test of ours passes it.
  - add_shadow_vertices is static_render_surface's vtable slot 0Ch (0x9F2B14). In 0.10b its one caller is `shadow_batched_geometry::build` (0.26g 0x1C15E0, vtable 0x9F6D80 slot 4), whose only object is the scene's (scene+410B6Ch): in 0.26g that offset appears only in the scene's constructor (0x14F6D9) and destructor (0x14FD14), and 0.10b never calls its build. Not called through any other path found.
  - Neither ran in the measured game: a `_chkstk` of 2.4 or 5.8 MiB would have touched that much of a stack.
  - Deep recursion: the exe's recursion guards are Scaleform's ("256 levels of recursion", "max level of 255 nested calls"), on the main thread. Not proven: how deep other chains go on an engine thread outside the measured game (replays, late join, the death camera, other maps).
- **The patch** (`THREAD_STACKS`, the builds with the late join): 0xE37BA `BA 00 00 80 00` -> `BA 00 00 20 00` (file 0xD2BBA; the one byte 0xD2BBD). No base relocation there. A thread that needs more than 2 MiB of stack now crashes on its guard page.
- **What changes:** the stacks' size. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_memory_defaults_026g.py` (Unicorn 2.1.4) runs spawn from 0xE37BA into spawn_internal to its CreateThread call: (8 MiB, flags 0) in the original, (2 MiB, flags 0) in the build. The self-test's default-build variant (test_bins, test_pe, test_writes, the late join's checks; test_windows needs Windows) passes. The default build against the same build with 8 MiB: the one byte and the PE checksum. Run (2026-11-09, the bake-stress rig as above, revision-54 test content, main + this patch against the same build with 8 MiB, the stacks read from `/proc/<pid>/maps` and `pagemap` every 5 s): with 2 MiB, 52 or 53 anonymous mappings of 2044 KiB (2 MiB less the guard page) and none of 8184 KiB; the deepest touched 536 or 540 KiB, the next 476 and 396, 49 of them 64 KiB; the game's address space below 4 GiB at most 2757 to 2773 MiB in the match against 3085 MiB with 8 MiB (53 stacks of 8184 KiB, the same 536 KiB deepest). Four loads with 2 MiB: three clean (about 5 minutes in the match, ended by the rig), one (stacks2m-t1) stopped 17 s after Play with `not enough memory for arena [global mt allocator]` (794 986 344 of 805 306 368 bytes used). Two loads with 8 MiB: one clean, one (stacks8m-t2) the same full multithreaded arena 17 s after Play (800 357 624 bytes used), then an ACCESS_VIOLATION: a load of this rig that fills that arena, with either size, not the stacks. Logs: `private/local-clients-bake-stress/runs/stacks2m-t1..t4`, `stacks8m-t1..t2`. **Not run:** native Windows, replays, late join, the death camera, other maps, `-net_stats`.

### 3.78 The global multithreaded arena: at least 1024 MiB, the stack term 2 MiB (written 2026-11-09, README patch 129, the next release's revision) — PROVEN in the code (the key's read and the stack term run with Unicorn in both exes); the render's reads of the video budget PROVEN in the code; RUN in a game under Wine (6 of 6 stress loads clean); not run on Windows

The bake-stress runs of 2026-11-09 for §3.77 (one headless client, 19 bots in live gear, map 61, an empty `streamed_textures`, about 780 bakes): 2 of 6 loads stopped 17 s after Play with `not enough memory for arena [global mt allocator]` (794 986 344 and 800 357 624 of 805 306 368 bytes), with either stack size. The memory profiler (patch 127, PR #1568, not merged) in the same load: a peak of 760 of 768 MiB in one run (618 in another), mostly one 410 MiB transient from `vostok::resources::query_result::finish_translated_query` (0x109EFD), about 350 MiB live from `engine_world::cooker_thread`.

- **The size** (PROVEN). `vostok::memory::preinitialize` (0xE0F20): `lea edx,[esp+0Ch]` / `push edx` / `mov esi,0A80150h` (the key mt_allocator, "set maximum memory for global mt allocator, Mb", its name 0x9E5AD0) / `mov dword [esp+10h],1000000h` (0xE0FFA, the u32 preset) / `call 0x141B0` / `mov esi,[esp+0Ch]` / `test al,al` / `jne` / `add esi,16800000h` (0xE100F, no key: 16 + 360 MiB; patch 37: 16 + 752) / `jmp` / `shl esi,14h` (a value, MiB) / `call 0xE6690` (`vostok::testing::run_tests_command_line`, inferred: +16 MiB when true; it loads its own EAX) ... `mov [esp+18h],esi` (0xE1029, the size of the record {0xA8001C, size, ...} registered next).
- **The patch** (`MT_ARENA`): 0xE0FFA `C7 44 24 10 00 00 00 01` -> `C7 44 24 10 00 04 00 00` (the preset 1024); 0xE100B..0xE1019 `84 C0 75 08 81 C6 00 00 80 16 EB 03 C1 E6 14` -> `B8 00 04 00 00` / `3B F0` / `0F 42 F0` / `C1 E6 14` / `90 90` (`mov eax,400h` / `cmp esi,eax` / `cmovb esi,eax` / `shl esi,14h`): ESI is the key's value or the preset, raised to 1024, then bytes. It replaces patch 37's 0xE100F write; patch 37 keeps the resource floor (0xE9985). No base relocation under any. Above 4095 the `shl` overflows as before.
- **The stack term** (PROVEN for the bytes; the budget's arithmetic from the logs). `platform::allocate_arenas` (0xE9580; 0.10b `memory_win.cpp`): the registered arenas summed (0xE98A0..0xE98AE), then `mov eax,[1F1D634h]` (the hardware threads) / `lea eax,[eax+eax+8]` / `mov ecx,800000h` (0xE98C6) / `mul ecx` added: "engine(fixed)" (0x1B3A208, logged 0x9E7578). 0xE98C6 `B9 00 00 80 00` -> `B9 00 00 20 00`, patch 128's `THREAD_STACK_MIB`. The engine then sizes the resource arenas (their floor, `minimum_resources_memory_size`, 768 MiB: in every log here exactly 512 + 256) and the video budget from the address space left: the logged budget moved by exactly the fixed sum's change (patch 124: -120 MiB; this patch on 24 threads: +256 MiB of arena, -336 MiB of term, the budget 1 723 125 768 -> 1 806 557 192 bytes).
- **The video budget's readers** (PROVEN in the code). After the arenas, `get_local_video_memory_size` (0x106300, 0xE9C3F) gives the adapter's memory, stored to u64 0x1B3A1F0 and 0x1B3A1F8; the second sizing leaves the budget in 0x1B3A1F8 (where it is written then was not traced; the logged value is it). The budget is printed by the startup dump (0xE195D, "video memory stats for engine", a share of 0x1B3A1F0). `engine_world` (0x15574) passes 0x1B3A1F8 to 0x13C40 (`set_render_allocator`, inferred), then 0x18800 -> `render::world::world` (0x1EF90) -> `render::engine::world::world` (0x117820) -> 0x116590 -> `render::device::device` (0x3B9F40, device+1B0h/+1B4h) and `render::resource_manager::resource_manager` (0x3BBAC0, +10h/+14h). device+1B0h is read only against thresholds: above 1 GiB, level 2, else 3, where an "automatic" byte (+271h) is set (0x190508, 0x190815, 0x19377B, 0x193FB3, 0x1941B5, 0x194BDF, 0x1C96E0, 0x1C9868, 0x1C991D; 0x11AB9C the same test); 0x3CF260 (by a quality setting: 2048 above 1 GiB, 1024 from 640 MiB, else 512; called at 0x14A133 and 0x1726B3); the renderer's statistics in MiB (0x13D766); 0x11A210's pool (0x116774). Nothing reserves it. 1643 and 1723 MiB (address-space-limited, 24 threads) are above every threshold. **On machines limited by RAM** (INFERRED from the code and 0.10b, not run): `calculate_desirable_resource_arenas` (0xE8DC0) also bounds the budget by the physical memory (0x1B3A1D0) less the kernel's (0x1B3A200, at least 512 MiB) less "engine(fixed)" less the 768 MiB floor, and stops the start when that less "engine(fixed)" is under 320 + 768 MiB. Patch 129 changes "engine(fixed)" by 256 - 6 x (2n + 8) MiB (+160 on 4 threads, +112 on 8, +64 on 12, +16 on 16, negative from 18), patch 124 by +120: with the kernel at 512 MiB, the reported RAM under which the budget is under 1 GiB (auto level 3, 0x3CF260's 1024 not 2048) goes, live revision 53 -> with 129 -> with 124 and 129, 3519 -> 3679 -> 3799 MiB on 4 threads, 3583 -> 3695 -> 3815 on 8, 3711 -> 3727 -> 3847 on 16; under 640 MiB (0x3CF260's 512) 3135 -> 3295 -> 3415 on 4 threads; the start refuses under 2815 -> 2975 -> 3095 MiB on 4 threads, 2879 -> 2991 -> 3111 on 8, 3007 -> 3023 -> 3143 on 16. So a 4 GiB PC reporting about 3.5 to 3.8 GiB on 16 threads or fewer can get the lower level, and a 3 GiB PC reporting about 2.8 to 3.1 GiB can refuse to start. Not changed here (README patch 129).
- **The launch lines** no longer pass `-mt_allocator`; the exe owns the number. A launch line of before (`-mt_allocator=768`) gets 1024 from this exe; an exe of before gets 768 (patch 37) from any line.
- **What changes:** one arena's size and the budget's stack term. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_memory_defaults_026g.py` (Unicorn 2.1.4): 0xE0FF0..0xE1029 with the key absent, not a number, 256 to 1536 and 2048 (the original's 376 MiB and values; the build's 1024 and max(value, 1024)); 0xE98BD..0xE98CD for 4, 8, 24, 32 and 64 threads ((2n + 8) x 8 MiB in the original, x 2 MiB in the build). The self-test's default-build variant (test_bins, test_pe, test_writes, the late join's checks) passes. Run (2026-11-09, the bake-stress rig as above, main + this patch, revision-54 test content, a 24-thread CPU): 6 of 6 loads clean, about 5 minutes in the match each, 3 without the key and 3 with `-mt_allocator=768`; each log shows the arena at 1 073 741 824 bytes, the engine's arenas at 2 339 110 904 (+268 435 456), the resource arenas 512 + 256 MiB and the budget 1 806 471 176 to 1 806 782 472 bytes. Sampled every 5 s from `/proc/<pid>/pagemap` and `maps`: the arena's touched extent at most 558, 571, 600, 621, 656 and 816 MiB (816 past the old 768 MiB end), the address space below 4 GiB at most 3001 to 3037 MiB (§3.77: 2757 to 2773 with 768 MiB, 3085 with 8 MiB stacks). Logs: `private/local-clients-bake-stress/runs/mt1024-t1..t3`, `mt1024-768-t1..t3`. **Not run:** native Windows (its address space and the budget there), replays, late join, other maps.

### 3.79 Texture streaming's per-frame bookkeeping in Rust (written 2026-11-09, README patch 137, the next release's revision) — PROVEN in the code (both functions run with Unicorn in both exes, every byte the same; the x87 model against this CPU's x87); not run in a game

The perf profiles of the owner's live revision-54 game (2026-11-09, the render thread, 76 728 samples) put about 8 % of the render thread in two pieces of texture-streaming bookkeeping that run every frame and redo the same work: scene::update_streaming_data 2.21 %, the proxies' texel_factor 2.85 %, bound_sphere 0.39 %, last_render_time 0.13 %, the slot +14h 0.17 % (and part of math::sqrt's 1.21 %); strstr 1.90 %, get_texture_video_memory_size 0.14 % and about a third of `_Rb_global::_M_increment`'s 1.13 % (its other callers are texture_storage's walks).

- **update_streaming_data** (0x155980 .. `ret` 0x1559FE; PROVEN). EAX the scene; its one caller is process_streaming (0x1540DE), every frame while the scene has a streamable texture, whether or not the streaming worker then runs. The scene's vector of streamable textures (+126158h, end +12615Ch, 148h bytes each) has at +110h a list of records (`streaming_texture_instance`, 24h bytes: +0 the proxy, +4 the next, +8 the proxy's owner, +0Ch the bound sphere, +1Ch last_render_time, +20h texel_factor; made by 0x153D90, freed to the scene's pool at +138h by process_pending_remove_texture_instances). For each record it calls the proxy's vtable +0 (bound_sphere, the sphere through an out pointer), +4 (last_render_time, ST0), +8 (texel_factor, ST0), copies the proxy's +4 and calls +14h. The streaming worker (texture_streaming_async_worker::update_wanted_mips 0x1C2120) reads the records.
- **The proxies** (PROVEN). The exe has three classes of `streaming_texture_instance_proxy_base` (its RTTI; made at 0x15591C, 0x155385, 0x154F65): a model surface's (vtable 9F7060h, +0Ch its render_surface_instance), a decal's (9F70A0h, +0Ch the decal) and a grass patch's (9F7080h). A surface's: bound_sphere 0x1C8CD0 copies the instance's +10h; last_render_time 0x1C8B80 `fld [+48h]`; texel_factor 0x1C8B90 is the render_surface's streaming_texture_factor (+38h, +4Ch) times the largest of the lengths of the first three rows of the instance's world matrix (+50h): three calls of math::sqrt (0x38960, `fld` / `fsqrt`), the second against the third by `fcomip` (the third still in ST0), the first against that by `comiss`; +14h 0x1C8CB0 clears the instance's byte +4Ch (which +10h 0x1C8CA0 and the constructor 0x158C83 set). A decal's: the centre of its box (+74h, min then max) and the distance to its min; time 0 (`fldz`, 0x1C8D20); texel factor max(half x, half z) x 0.5. A grass patch's: the centre 0, radius 3000.0 ([0xA2D8A0]), time 0, factor 1.0 (`fld1`). +14h of both is `ret` (0x1AF330).
- **get_texture_video_memory_size** (0x3BE280 .. `ret` 0x3BE2C7; PROVEN). EAX the resource manager (renderer::render 0x13D73E loads the global 0x226047C); its one caller puts the result, in MiB, in the renderer's statistics (+9AA0h, 0x13D76B; nothing else reads it in the code). It walks m_texture_registry (an STLport map by name, header at +8809Ch, `_M_increment` 0x405490 a node) and adds the texture's m_mem_usage (+124h, +30h) of every name without "$user$" (0xA25DA4), each found with the CRT's strstr (0x422380, a byte at a time).
- **The patch** (`texture_streaming`, Rust; `vostok::streaming`): both functions whole in Rust, a lohook at each start leaving by its `ret` (`streaming.update`, 10 bytes; `streaming.texture_memory`, 8 bytes). The records are walked in the native's order; each proxy is read once by its vtable into what it answers for (`Proxy`: the surface's sphere, time, matrix rows and factor; a decal's box; a grass patch), and `record` is the three classes' methods: no virtual call, one square root for a surface's factor (the square root is monotonic and correctly rounded, so the native's choice made on the squares, then one root, is the same float; the sums in the native's SSE order). Another vtable is a broken record and a crash, as the native's call through it. The registry is walked by the same successor rule; a name is searched 16 bytes at a time (SSE2, aligned loads: a block holding a byte of the name never crosses a page), each place of '$' before the NUL a candidate.
- **The x87's rules** (PROVEN on this CPU). What the native writes through `fld` / `fstp` and `fmul` is reproduced bit for bit: a signalling NaN loaded by `fld` comes out quiet (Intel SDM, FLD's #IA); `fmul` of two NaNs gives the one with the larger significand, the positive one of two equal (SDM vol. 1 table 4-7; SSE gives the first); a product of two floats is exact at the control word's 53 or 64 bits (the MSVC runtime's 27Fh, Direct3D 11 leaves it), so its one rounding is the store's, `mulss`'s; at 24 bits a product in the denormal range could round twice (never set by the game).
- **What changes:** the render thread's time in these two functions; every record, mark and sum the same. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_texture_streaming_026g.py` (Unicorn 2.1.4): update_streaming_data on 12 made-up scenes (40 textures, about 160 records, proxies of the three classes shared between lists; the values random and special: signed zeros, infinities, quiet and signalling NaNs, denormals, squares that overflow or vanish), each under the control words 27Fh and 37Fh, and two empty vectors: every byte of the made-up memory the same in both exes (the records, the marks, nothing else written). Unicorn's x87 keeps a signalling NaN signalling through `fld m32`, unlike the CPU: the surface's time and factor get no signalling NaN there, and the host tests run the native's own instruction sequences (texel_factor with its inlined sqrt, `fld` / `fstp`) on this CPU's x87 against `record` on 200 000 random and special inputs under both control words (`cargo test`, `vostok::streaming`). get_texture_video_memory_size on 13 registries (0 to 500 names; "$user$" and its near misses at every place, every alignment, inline in the node or elsewhere, one ending on a page's last byte with nothing mapped after it): the same sum, nothing written. The name search's host tests: every place and alignment against strstr, matches across a block, nothing read past the NUL's block.
- **Measured** (2026-11-09). Instructions (Unicorn, a match's size: 1000 streamable textures with 9000 records; 3000 textures named as the game's): update_streaming_data 1 038 066 -> 763 048 (74 %), get_texture_video_memory_size 750 965 -> 358 326 (48 %). Cycles on an AMD Ryzen 9 5900X (the exe's sections mapped at their addresses in an i686 Linux process, the function called with EAX, rdtsc, the median of 300 runs; of 30 with the caches flushed): update_streaming_data with its objects scattered over 24 MB 1.33 -> 0.83 million (-37 %), caches flushed 6.89 -> 5.18 million (-25 %), its objects in allocation order 0.91 -> 0.51 million (-44 %); get_texture_video_memory_size scattered 489 -> 234 thousand (-52 %), flushed 2.12 -> 1.45 million (-31 %), in order 266 -> 90 thousand (-66 %). What remains is mostly the walk's cache misses (record, proxy, surface instance, matrix, render surface; node, name, texture). **Expected:** about a quarter to two fifths of update_streaming_data's 5.8 % and a third to two thirds of the registry's 2.4 %: about 2 to 4 % of the render thread. **Not run in a game.**
- **Only when read** (2026-11-28; PROVEN in the code, measured in a replay). The rev75 replay of match 4424 (16 players) still had update_streaming_data at 6 to 8 % of the render thread and get_texture_video_memory_size at 2.5 to 3.2 %, both every frame.
  - *The records' readers.* A record is written by its constructor (0x153D90: slots 0, 4, 8 of the proxy) and by update_streaming_data; it is read by texture_streaming_async_worker::update_wanted_mips (0x1C2120: the sphere, last_render_time, texel_factor, and the proxy's slot 0Ch) and its links and proxy by the list's own upkeep (gather_streamable_textures' insert 0x1552C0, remove_texture_predicate 0x153EA0, process_pending_remove_texture_instances 0x155A70 by the proxy's +4, the vectors' moves). The owner's copy (+8) is read by nothing found. Every other +110h of a 148h element in the exe is another vector's texture pointer (0x1536F0, 0x153730, process_ready_streaming_textures 0x154B76).
  - *When the worker reads them.* process_streaming (0x154020) erases the done in-flight textures (0x15409A), returns when the scene has no streamable texture, calls update_streaming_data (0x1540DE), then returns through process_ready_streaming_textures (0x1549DC) when a streamed texture is still in flight (+1CA164h, 118h bytes each, 0x1540FB) or a loaded one waits (+210170h, 124h bytes each, 0x154120); only else it goes on to texture_streaming_async_worker::start (0x154981), with no other way out. The worker runs from that start until the wait at the next process_streaming's start (0x15405B, or right after the start when the job is not asynchronous, 0x1549B2); gather and the pending removal wait for it too (0x1551E4, 0x155A09). So the records are read only between a launch frame's update and the next frame's wait, and update_streaming_data leaves both vectors as they are: the turn is known at its start.
  - *The surface's streaming mark* (render_surface_instance +4Ch): set by the instance's constructor (0x158C83) and the proxy's slot 10h, cleared by slot 14h (the update), read by slot 18h (0x1C8CC0). No code calls slot 10h or 18h: a proxy is reached only through a record and the scene's vector of proxies to free (+2A2188h: gather's push 0x155000, the removal's free 0x155B03), and their users call slots 0, 4, 8, 0Ch and 14h; no other code in the render module reads byte +4Ch. Clearing it less often changes nothing read.
  - *The statistic's reader.* renderer::render puts the sum, in MiB, in the debug group's "texture video memory" (statistics +9A08h, a statistics_value<double>, its value +98h = +9AA0h, 0x13D76B). statistics::start (0x15D860, every frame from renderer::render) pushes each value into its 16-frame history (+0C8h) and 32-frame least and most, and zeroes it (statistics_value<double>::start 0x15DAF0); the values are printed only by the statistics' render (0x15C2E0), from engine::world::draw_render_statistics (0x118F00), which game::tick queues only while r_show_detailed_statistics (0x1F1D9C9) is set (0x1ECCED). Nothing else reads +9AA0h.
  - *The patch.* `streaming.update` reads the two vectors at its start (`vostok::streaming::turn`): with either non-empty it returns at once (`Turn::Finish`), else it runs the whole update as before (`Turn::Launch`). `streaming.texture_memory` sums the registry only while r_show_detailed_statistics is set, else answers 0: the overlay's average starts from zeros for 16 frames after it is turned on (the least for 32), and shows the same value after.
  - *Checked:* `check_texture_streaming_026g.py`: the launch frame's update every byte the same as the original's (28 scenes, as before), 4 scenes with a texture in flight or loaded where the build writes nothing; the sum the same with the statistics drawn, 0 without.
  - *Measured* (2026-11-29, the rev75 replay of match 4424, 16 players, headless, the in-process sampler over 180 s, two runs before and three after): the worker launched on 79 to 85 % of the updates (5919 and 5555 of 7000, 6725 of 8000 updating every frame), so most frames still update. The worker's requests (texture, resident and wanted mips) hashed at each launch: two runs of the lazy build share 86 of their 181 and 165 distinct request sets, a lazy and an every-frame run 101 and 114: the replay runs by the clock, so no two runs launch on the same frames: two runs of one build differ as much as the two ways do. Of the render thread's CPU, update_streaming_data 9.4 and 9.7 % before, 7.8, 7.2 and 8.7 % after; get_texture_video_memory_size 2.6 and 2.3 % before, 0 after: the two 11.9 % before, 7.9 % after. A table that read each shared proxy once an update (a surface's proxy serves a record per streamable texture) was tried on top and was slower (10.2 to 10.7 %): not taken.
- **The pending removal by the record's copy** (2026-11-28; PROVEN in the code). process_pending_remove_texture_instances (0x155A00; 1.2 to 1.5 % of the render thread in the rev75 replay, 92 % of it its own walk) runs for each removed object (remove_streamable_texture_instance 0x155C90 pushes one owner and calls it at once): for each streamable texture and each owner, the texture's list walked once, comparing the owner with each record's proxy's +4 (0x155A82..0x155A86: a load of the record, then of its proxy). The record keeps a copy of that owner at +8, and it is always the proxy's: the record's constructor (0x153D9C) and update_streaming_data (0x1559DD) copy it, and a proxy's +4 is written only by its constructor, before any record of it exists (0x15591C, 0x154F65, 0x155385). Nothing else can write either: a record is reached only through a texture's list (+110h: update, gather's insert, this walk, remove_texture_predicate, the worker's read, the vector's moves of the head) and the pool's free list (scene +138h: the allocation 0x156F40, this walk, the predicate), a proxy only through the records and the scene's vector of proxies (+2A2188h: gather's push, this function's find and free). `streaming.pending_remove` (a lohook at 0x155A2C, after the wait for the worker) runs the first loop in Rust by the copy, in the native's order: the removed records pushed on the pool's free list in the same order (their +0 the next free one, their +4 left as it was), the pool's count less one each, the kept ones linked up again; it leaves at 0x155AE5, the native's second loop (the find of the owner's proxy in +2A2188h, its erase and free), which reads EBP alone. No proxy is read in the walk. Checked: `check_texture_streaming_026g.py` runs the whole function in both exes on 8 made-up scenes (owners shared between proxies, 0 to 7 removed and one no record has), every byte the same. Measured (2026-11-29, the replay above, 180 s of the sampler): 0.44, 0.54 and 0.58 % of the render thread before (0.07 to 0.09 ms a frame), 0.10 and 0.04 % after (0.016 and 0.006 ms).
- **Not changed** (follow-ups). process_pending_remove_texture_instances still walks every record for each removed object (now without the proxy's load, above); an index from owner to records would make a removal cost its own records, a change to gather_streamable_textures, the predicate and the vector's moves too. texture_storage::occupied_memory and total_allocated_memory (0x3D3420, 0x3D33E0; renderer::render's statistics, 0.2 % and their part of `_M_increment`) walk the texture pools each frame the same way.
### 3.80 The animation's sines, cosines, atan2 and knot search, faster and the same (written 2026-11-09, README patch 136, the next release's revision) — PROVEN in the code (every float of sin and cos, 2.4 billion atan2 pairs, against this CPU's x87; each site run with Unicorn in both exes); not run in a game

A perf profile of the live revision-54 game while shooting (the owner's, 2026-11-09): the simulation thread about 49 % of a core; of its samples `vostok::math::sin` (0x38FF0) 3.9 %, `cos` (0x39000) 1.3 %, `atan2` (0x79C40) 1.1 %, `time_channel::domain` (0x3B3340) 3.2 %. sin, cos and atan2 are `fld` / `fsin` (`fcos`, `fpatan`) / `ret`: about 100 cycles each (25 ns a call on a Ryzen 5900X; a double-precision polynomial 6 ns). Their callers on that thread are the animation's (the caller scan of the profile, E8 calls weighted by the callers' samples): `quaternion::quaternion(float3 angles)` (0xED2E0, from `mix_rotations` 0x3B1C10, the mixer 0x39F860 and `process_event`; a sine and a cosine of each half angle), `quaternion::quaternion(axis, angle)` (0x74290) and `get_axis_and_angle` (0x74300; 2 atan2(|xyz|, w)); Bullet's `integrateTransform` (0x8B2D0) a few.

- **The trig sites** (PROVEN, read in the exe). Every one of the nine calls stores its ST0 as a float at once: 0xED30F/0xED31F/0xED32F/0xED33F/0xED34F (`fstp dword [esp+..]` next), 0xED35F (one `movss` load, then `fstp dword [esp+18h]`), 0x742A5 and 0x742B5 (`fstp dword`), 0x743B2 (`fadd st0,st0` / `fstp dword [ebx]`: a doubling, exact, so the stored float is twice the rounded one). Each is a Rust `call` hook (`animation_math.rs`): `vostok::trig`'s answer, or the game's own function when it gives none. Not hooked: `integrateTransform`'s sine goes into an x87 `fdiv` unrounded (0x8B451), and the main thread's callers are not this patch's.
- **Why the floats are the x87's** (`vostok::trig`). The double result (fdlibm's kernels after a Cody-Waite reduction by pi/2 in two parts, or fdlibm's atan) is within about 2^-50 of the true value; the x87's within 2^-55 where it is used: |x| <= 64 (fsin/fcos reduce by a 66-bit pi, an absolute error under 2^-60 there), a reduced result under 1/32 refused (near a zero that absolute error is a large relative one), atan2 only for y > 0 and x != 0, finite. Both round to the same float unless the true value lies that near a midpoint between two floats, so a double whose 29 bits under the float's mantissa are within 2^18 of their midpoint (2^-34 relative) is refused too. Under 2^-20 the sine is x and the cosine 1 (as floats). The margin assumes Intel's documented accuracy for other CPUs; the tests show it on this one: every float (sin and cos, 2^32 each) and 2.4 billion atan2 pairs (unit quaternions' |xyz| and w, any bits, small y, |y| near |x|) give the x87's float bit for bit (`cargo test -- --ignored`, i686, 34 s); with no margin and no near-zero refusal at all the Ryzen's x87 still matches every float up to 64, so the margin is slack. Refused: 0.1 % of the floats up to 64 (the near-midpoints and near-zeros), all the rest above.
- **The entry** (`hooks_026g.py`, `engine_026g.py`). `engine_sin`, `engine_cos`, `engine_atan2`: cdecl rows called directly, their result `ST0` (a float a function called in its own convention returns as C does; a thunk with an ST0 result is refused). A `call` hook takes `f32` arguments and an `f32` result: the shim returns it in ST0 and `RUST_CALL` leaves ST0 as the shim left it. A shim makes the thread token only when an argument needs it.
- **The knot search** (PROVEN, `animation_math_026g.asm`). `time_channel<float4>::domain` (EAX the channel {knot count n, offset of its memory: n float4 domains, then n knots}, XMM2 t, [esp+4] the current domain, `ret 4`; its only caller `evaluate_frame` 0x3B31A6) clamps t to the first and last knots and tries j = (current + i) mod n, i = 0, 1, ..., a `div` each try, until knots[j] <= t <= knots[j+1] (the source's bound `i < n - 1` is gone: an unsorted channel with no such j never returns, nor did it in 0.10b's UNREACHABLE). The code hook at its start (5 bytes, `mov ecx,[eax]` / `mov edx,[eax+4]`, nothing branches into them) runs the same tries: j = current when current < n (one `div` otherwise), then j + 1 and 0 at n, and 0 where current + i wraps past 2^32; the same clamp, compares and reads; on return EAX = EDX = j, ECX = n, XMM0 the clamped time, XMM1 knots[j+1], the domain stored, as the original leaves them.
- **What changes:** the time these take. Every float the game computes is the same, so nothing a match computes changes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_animation_math_026g.py` (Unicorn 2.1.4) runs the game's own functions whole in both exes on the same inputs: quaternion(angles) on 20000 angle triples (the animation's range, up to 200, 0, -0, multiples of pi/2, tiny, NaN, 1e30, 64 and just above), quaternion(axis, angle) on 5000, get_axis_and_angle on 5000 quaternions (unit, near identity, w 0), domain on 30000 made-up channels (1 to 40 knots: sorted, with equal knots, unsorted; NaN or anything after the last knot; t inside, outside, on a knot, NaN; current inside, past n and near 2^32), evaluate_frame on 2000 bones of nine channels: 0 differ (the floats written bit for bit; domain's EAX, EDX, ECX, XMM0, XMM1, XMM2, the stored domain, the kept registers, ESP; 2578 channels with no such domain (unsorted, or one knot and what follows it below t) search forever in both). Unicorn's fsin is QEMU's, so this proves the plumbing both ways (the fast answer and the game's own function through the same callers); that the fast answers are a real x87's is the crate's test above. Instructions (not cycles: one fsin is about 100 cycles, the patch's call about 90 simple instructions): quaternion(angles) 126 -> 669 a quaternion (six calls), domain 2 469 951 -> 2 057 507 over the searches that end (no `div` a try; one only when current >= n), evaluate_frame 955 -> 827 a bone. `cargo test` and `clippy --all-targets` of the patches crate, check_engine_026g.py and check_hooks_026g.py pass.
- **Expected saving** (from the profile, not measured in a game): the nine sites hold almost all of the simulation thread's sin/cos/atan2 calls (6.4 % of its samples); about 9 ns a call instead of 25 saves some 4 % of that thread; the knot search's `div` per try, perhaps a third of its 3.2 %. Not run in a game.
### 3.81 The console command `where` (written 2026-11-09, README patch 133, the next release's revision) — PROVEN in the code, the registration, update_camera and the console's execute run with Unicorn in both exes; not run in a game

The owner, 2026-11-09: a console command that writes to the log and the console where the character is and where it looks, and (after the first test in a game, the same day) the map. `~`, then `where` (any text after it is ignored):

```
where: map v021d_level_03/day_2 (id 61) pos -51.899 5.414 12.914 eye -51.900 7.114 12.914 dir 0.697 -0.150 -0.702 yaw 135.2 pitch -8.6
```

`map` the loaded match's project as the data names it (what content edits: `projects/<it>/client_project`) and its maps_dict id; `map -` in the lobby, in a world without a match or before the engine runs (no id when the client gives no options). `pos` the camera's player's simulated place (+40Ch's translation, the coordinates the map projects use), three decimals; `eye` the camera's place (the view's translation), only when it is not `pos` to the millimetre; `dir` the view's forward (its third row) as a unit vector; `yaw` its heading in degrees from +Z towards +X (0 to 360), `pitch` its angle above the horizontal, one decimal. A view older than a second ends with `(N s ago)` (the lobby after a match, a player not drawn); before any view the line is `where: no camera yet`. The line goes to the game's log, so to the console's lines and `Survarium_<user>.log`, and to `srp_patches.log`. It shows only what the camera shows, so it ships always on.

- **The command** (PROVEN). `cc_delegate::cc_delegate` (0xEC780; EDI the object, EDX the name, entry ESP+4 the delegate, ESP+8 the status byte +1Ch, ESP+12 the kind +14h; `ret 0Ch`) makes a console_command (+0Ch the list's next, the new head of 0x1F1D66C; +18h 1; +1Dh 1; +20h an empty on-executed delegate), then cc_delegate's vtable 0x9E7C0C and a copy of the delegate at +40h (0x28F040: an empty one, its manager 0, stays empty). The object is 60h bytes (attach_to_player's at 0xA2AE350, its guard at 0xA2AE3B0). cc_delegate's vtable has seven slots: the destructor 0xEC7E0, execute 0xEC830 (+4), status 0xEC4B0, info 0xEC800 ("function call"), syntax 0xEC500, fill_command_args_list 0x75AF0 (`ret 4`), save_to 0x15A4B0 (`ret 8`: never in user.cfg). `console_commands::execute` (0xEB980, cdecl line, filter, mask) cuts the name at the first space, finds the command by name (0xEB7C0, a plain walk of the list from the head, so a command registered at any time is found), runs it only when filter is 2 or its +18h, and its kind has a bit of the mask; with no arguments and the status byte set it prints the status instead; else it calls vtable+4 with the arguments (0 for none, 0xEBB98). The console (`console_impl::on_text_commit` 0x1D5F0) logs `~<line>` and calls execute(line, 2, 2) (0x1D6DB); user.cfg's lines have mask 2 too. No stock command is named `where` (no such string in the exe).
- **The game's log** (PROVEN). `log_message` (0x111ED0, varargs) copies the channel with a colon after it, makes a helper on its stack (`helper::helper` 0x111C90: EAX the boost function the line goes through, ECX the context word [0x1F1D610], entry ESP+4 the helper, +8 the template 0x21E73B8 (its 228h bytes copied in), +0Ch the file, +10h the line, +14h the caller's name, +18h the channel, +1Ch the level; `ret 1Ch`; EAX the helper), then `helper::write` (0x111D10: ESI the helper, entry ESP+4 the format, +8 the va_list; `ret 8`): under the critical section 0x1F1D8D0, vsnprintf_s into 4000h bytes and each line through the function. Every caller builds the function on its stack as {0x9DAF4C | 1, 0, [0x1F1D614]} (empty when [0x1F1D614] is 0: nothing written, 0x111E4D) and, while [0x1F1D60C] is set, asks has_passed_filters(channel, level) first (0xEB9E9). The console's tick (0x1D0D0) draws the logging core's lines ([0x1F1D608]), which is how a command's message reaches it. Both helper functions take fixed arguments, so the engine library calls them (`engine_log_helper`, `engine_log_write`); `vostok::console::game_line` makes the function and the helper as log_message does, the format "%s" and a va_list of the one text: channel "game", level 4 (info), file and caller "srp".
- **The map** (PROVEN in the code). `network_client::query_players` (0x27AED0) looks the match's game mode config up by its maps_dict id (match_options +577B4h; 0x21F910), takes `mode.match_making_params.map_name` (0x27B051..0x27B06D, the strings 0x9FF2FC, 0x9FF304, 0x9FF318) and assigns it to the game's buffer_string +55E0h (0x27B085, `buffer_string::assign` 0x127C0) before game_world::load; the replay's query does the same (0x218F08..0x218F3C). The game's constructor makes that string over 200h bytes at +55ECh (0x1E9291) and nothing clears it, so in the lobby it still names the last match: the patch says `map -` unless the engine world's game (0x1F1D310, +2D0h) has a match in its world (+18h, +4D4Ch: set for a live and a replay match, 0 again at the unload, as patch 109's match_core reads it). The id is the client's own options' (`match_options`, base_network_client vtable +34h: network_client 0x219990 [+1F1C48h]+0Ch, replay_network_client 0x2189E0 +1Ch). Read at the command, on the console's thread: a match ending at that moment could make it read the last one's name (LIKELY harmless: the string's room is the game's, never freed).
- **The view** (PROVEN). `player::update_camera` (0x1F3480, from `player::mt_draw` 0x247847 for every drawn player, so maybe on a task thread: `mt_player_draw`) returns at once for a player whose +0F470h (the camera's input handler) is 0; for the camera's player it gives `update_inverted_view` (0x2422B0, at 0x1F364B; patch 46's death_view in our exe) the eyes' transform (+44Ch, modes 0 and 4) or the body's raised 1.4 m (the others), and that writes the handler's view (+48h, a row-vector 4x4: right, up, forward, place): the eyes' transform as it is in modes 0 and 4, else its third-person step, whose place is the point less the distance (+354h) times the third row plus 0.2 times the first (0x2423B2..0x242407: the third row is forward). The site `camera.viewed` is the instruction after that call (0x1F3650, `mov edx,[ebx+0F478h]`, 6 bytes, EBX the player): the patch keeps the player's place and the view there, with GetTickCount's time, in a `vostok::Lock`: the draw runs on the logic thread or a task of it, the console's execute on the thread of the console's window input (LIKELY the main thread, which runs engine_world; not traced), so the two may differ and the lock is what makes the read safe either way. So "the character" is whichever player the camera is on: the local player, the one spectated (mode 4), a replay's attached player.
- **The patch** (`rust/patches/src/console_where.rs`, `console_where.toml`): `configs.start` (order 6, after patch 112) registers the command once (`vostok::console::Command::register`: the constructor with an empty delegate, status 0, kind 2, then the object's vtable the generated copy `console_where_methods_vtable`, the game's RTTI and slots but execute, `[[vtable]]` of the image row `cc_delegate_methods`); the copy's execute (`cc_delegate.execute`, the callee `engine_cc_delegate_execute`, thiscall) is `on_execute`, which never calls the game's (its delegate is empty); `camera.viewed` is `on_viewed`; `vostok::world::loaded_map` reads the map at the command. 2455 bytes of patches.code.
- **What changes:** one more console command and a lohook that reads the camera every frame. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Seen in passing** (PROVEN in the code, not tried): the replay's `attach_to_player` (0x218ACC) and `pause` (0x1E96C0) are cc_delegates of kind 1, and the console's lines run with mask 2, so execute skips them (0xEBAA7) without a word; `replay_sur.md`'s list of console commands may not work from `~`.
- **Checked:** `check_console_where_026g.py` (Unicorn 2.1.4): `where` registered once at the list's head (the original has none) with its fields and the copy's slots; `where` through console_commands::execute before any view ("no camera yet"), the helper ours fills field by field the one the game's own log_message fills for the same line, the sink's function and an empty one, the filters asked ("game", 4); the original's "unknown command [%s]"; update_camera in modes 4 and 2 leaves the original's view bit for bit, then the line's numbers are the view's (to their decimals), with and without arguments, and 10 s later "(10.0 s ago)"; the map: a live client's (`map v021d_level_03/day_2 (id 61)`) and a replay client's options through the game's own getters, `map -` for a world with no match and the engine not running. The self-test's per-hook rules on the default build (test_call_shapes, test_rust_hooks, test_rust_code, test_writes) pass, the slot reached through the game's own caller; `check_engine_026g.py` proves the four new library rows; the checks sharing the sites (language, hud_options, music, mouse_pitch, lobby_scene, death_camera, ragdoll) pass, hud_options' and lobby_scene's lists of configs.start's registrations now with `where` at their head. `cargo test` and `cargo clippy --all-targets` in `rust/` clean. **Not run** in a game: the console's window, the log file, a spectator, a replay, the free camera.
### 3.82 The ported 0.21 maps render the 0.21 way: wet surfaces, rain drops, grass and water (written 2026-11-09, README patch 130, the next release's revision) — PROVEN in the code (0.26g and 0.21d), the compiles, the map's sites, compile_begin and the water's compile run with Unicorn (0.21d's own drop parameters run in its exe); not run in a game

The owner, 2026-11-09: exact 0.21 rain on Vostok Radar Station v0.21 (`v021d_level_03`), "patch our own render specifically for those 0.21 maps", the native maps unchanged. The research (scratchpad of that day, `re-exe.md`, `re-shaders.md`, `re-grass.md`): the falling rain (stage_rain's sprite drops) already runs 0.21's code in 0.26g (the same CPU pass, the same drop shader code); what differs is the wet pass's pixel shader, two small CPU differences, three engine textures and grass's vertex shader. The content pack (another branch) ships the 0.21 shaders and textures under new names, the projects' and materials' keys, and the resource-side shader changes (fog, sky, water fog, the composition's rain darkening, the tone curve), none of which is here.

- **The two effects' twins** (PROVEN). `effect_manager::create_effect<T>` (wet 0x17CC90, rain 0x1AE110; EAX the manager, EDI the slot) makes a new effect from a static descriptor each call, through an asynchronous query unless the manager's force_sync byte is set (`reset_renderer` builds the renderer with async effects; 0.10b `render_engine_world_pc_dx11.cpp`), so no window around a creation can tell one compile from another. Neither descriptor is ever recompiled (vtable slot 1 is the base's `should_recompile_when_global_changes`, 0x54E10, `xor al,al`). So each compile makes its twins after its own techniques, on every map, and a stage picks one at its draw. A compile runs twice (caching, then building) on a resource thread with its own `effect_compiler` (EBX).
  - `effect_wet_surface::compile` (0x1CE100) makes 0 wet, 1 write_normal, 2 copy. At its epilogue (`wet_surface.compiled`, 0x1CE5BE: `pop edi / pop esi / pop ebx / mov esp,ebp / pop ebp`, ESP as after the prologue's pushes) the first arrival of a compiler goes back to technique 0's start after those pushes: 0x1CE118 (begin_technique, inlined) when the compiler is building, 0x1CE13B (its skip) when caching, as 0x1CE116's `jne` would; technique 0 needs EBX and EBP alone (ESI and EDI are set in it). The three run again, 3..5; at the second arrival the compile returns. In the second round technique 0's begin_pass gets `wet_surface_v021d` as its PS (`wet_surface.begin_pass`, 0x1CE16C, `push esi / movq [eax+8],xmm0 / push ebx`: ESP the PS name pushed at 0x1CE142). Technique 3 is technique 0 but for that name: the same VS, configuration, 11 textures, depth, cull and stencil. 4 and 5 equal 1 and 2 (effect_manager dedups passes and techniques).
  - `effect_rain::compile` (0x1D3B90) makes 0 rain (never applied) and 1 the sprite drops. At its epilogue (`rain.compiled`, 0x1D3E30) the first arrival goes back to technique 1's start (0x1D3D12) with ESI 0 (technique 1 starts with it: 0x1D3D34, its configuration's zeros), technique 2 then the twin. In the second round its t_rain_drop block (`rain.drop_texture`, 0x1D3DC7, before the block's `fld1 / push 1 / push ecx`) is the patch's own set_texture (0x3D98B0, stdcall, `engine_set_texture`) with the block's arguments (1, 1.0, ESI, -1, ESI, the texture, `t_rain_drop`, the compiler), the texture `ported/v021d/engine/rain_drop`, and the `bound` exit after the call (0x1D3DE3), where the stack and the x87 are as the block leaves them.
  - Rounds are kept per compiler (a compiler compiles one effect at a time; at most 64 at once, more stop the game). No site of these has a base relocation under it (the build refuses one).
- **The map** (PROVEN for the scene; the key is the content pack's). A project whose config root has `srp_renderer_v021d` true (`project.insert` 0x285750, after the lamps', order 2) makes its scene the 0.21 map's: the render scene its game scene holds (game_scene+4, the scene_ptr a visual's insert passes to `scene_renderer::add_model`, 0x285FB6, and `game::tick` draws, 0x1ECD2D). `project.removed` (0x285614) and `project.destroy` (0x285330) of that project end it; another project's do not; a later marked project takes over. The lobby's projects stay loaded during a match and the Room lobby has its own rain, so a stage compares the frame's scene (`renderer_context+416Ch`, which `renderer::render` 0x13D010 stores at 0x13D210 before the stages) with the map's, never a time or a flag. The state is one enum (`Native` / `V021d { project, scene }`) behind a lock: the game thread writes it, the render thread reads it four times a frame.
- **The draws, on the map's scene** (PROVEN).
  - `pre_rain.wet_gate` (0x17CB1B, `cmp dword [eax+0E8h],0`, the render options' shading quality): the `wet` exit to the cvar test (0x17CB28), so the copy and wet passes run at any shading quality, as 0.21d's execute (0x10C857) runs them; the r_rain_render_wet_surface_effect test stays.
  - `pre_rain.wet_apply` (0x17CB90, `mov eax,[esi+18h] / xor ecx,ecx`): EAX the stage's effect, ECX 3, the `apply` exit to res_effect::apply (0x17CB95). The copy (technique 2) stays.
  - `rain.drop_scales` (0x1ADF7D, before the copies of rain_u_scale*0.05 and rain_v_scale*0.4 into rain_drops_parameters1.zw): those two locals become 0.21d's, `h(f(h(u))*f(h(0.05)))` and `h(f(h(v))*f(h(0.4)))` (0.21d 0x12339C..0x123434), `h` 0.21d's `half::half` (0x3E9CE: round half up, overflow to infinity, a small value shifted by the count's low five bits) and `f` its `half_pod::operator float` (0x3E966), both written bit for bit in Rust; u and v from the frame's scene view (+2E8h, +2ECh, the environment's +1D0h, +1D4h).
  - `rain.drops_apply` (0x1ADFA4, the layer loop's head): EAX the stage's effect, ECX 2, the `apply` exit (0x1ADFAC).
- **Grass** (PROVEN in the code; the material key LIKELY kept by the effect config's merge). `material.begin_pass` (0x1CD1B6, `mov eax,[esp+2Ch] / push esi / push ebp`, compile_begin 0x1CD0B0's one begin_pass): for a grassmesh pass (configuration byte 6 & 3Fh = 0Bh) whose merged config tree (`[esp+3Ch]`) has `srp_grass_v021d`, the VS family argument (`[esp+2Ch]`, read by that mov and never after) becomes its `_v021d` twin when it is one of vertex_base, vertex_base_shadow, vertex_base_shadow_batched, vertex_base_lpv, vertex_base_unwrap, vertex_base_bake_decal_occlusion, vertex_base_z_shifted (`GRASS_SHADERS`; the content pack ships those seven, each `shaders/sm_4_0/<twin>.vs/` + 67 `_`). Per material, not per map: material effects compile asynchronously and again on an options change, and the material's config is part of its compile data, so the choice holds whenever it compiles; native materials have no key.
- **Water** (PROVEN in the code; the key the content pack's to add). `water.normal_texture` (0x1E603C, after compile_begin's return in `effect_fstage_simpe_water_materials::compile` 0x1E5FE0, the forward_water and forward_water_local_reflections passes): for a material whose config tree (`[ebp+0Ch]`) has `srp_water_v021d`, the t_normal_map block is the patch's set_texture with `ported/v021d/engine/water_waves2` (0.21's 1024^2 against 0.26g's 256^2) and the `bound` exit (0x1E6058). Per material, as grass.
- **God rays, once a frame** (PROVEN in the code; the 0.21 comparison the porter's). `stage_atmosphere::execute` (0x1A4200) ends with the god-rays pass (0x1A5520, stdcall, its stage the one argument, `ret 4`; profiler scope `scattering_mask_pass`; it draws only when the scene view's +154h byte is set and the render options' +DCh is at least 1), called once at 0x1A5133 (`push ebp / call`, its only reference) for each of the renderer's two atmosphere stages: the sky's (stage+ACh 0, the one that updates the scattering lookup at 0x1A42B7) and the geometry's (1, which first fills its scattering target, 0x1A50C9). So 0.26g adds the rays to the sky twice; 0.21d applies them once. The porter's parity work (`docs/weather-021-parity.md`, "Withdrawn duplicate-ray engine experiment") traced two `god_rays_apply.ps` draws with the same generator output, each adding about (0.55, 0.21, 0.016) linear to the sky facing Vostok's evening sun, and skipping the sky stage's call brought the sun-facing view from 9.59 to 5.74 (display-RGB MAE against the frozen 0.21 capture); it was not taken then because the owner did not want renderer patches, which the owner has since asked for. `atmosphere.god_rays` (0x1A5520, the entry's `sub esp,14h / push ebx / mov ebx,[esp+1Ch]`, ESP+4 the stage): for the sky's stage on the map's scene (its renderer context's scene, as the other sites) the `skipped` exit to the pass's `ret 4` (0x1A575C), the stack as at the entry; otherwise the pass runs. The other weathers' rays are weak (Vostok and Mamayev rain: intensity 0.11), so it matters on the evenings.
- **Not done**: `engine/scroll_rain_0` is bound only by effect_rain's technique 0, which nothing applies in either build: no redirect. The 0.26g composition's rain darkening is the content pack's shader change. 0.26g's rain shadow casters (a material-effects check, an option +12Dh, an instance +61h) are not 0.21d's; not changed.
- **Content it needs** (the release ships both): `shaders/sm_4_0/wet_surface_v021d.ps/` + 67 `_`, `textures/ported/v021d/engine/rain_drop` (and `water_waves2` for a marked water material), the seven grass VS twins, the key `srp_renderer_v021d: true` in the two 0.21 projects' config roots, `srp_grass_v021d` in the ported grass material's `material/g_stage/effect`, `srp_water_v021d` in the ported water materials'. The twins compile at every start on every map: a missing wet shader or drop texture takes the engine's missing-resource path on every map (LIKELY a logged error, as 0.10b's resource_manager logs one; not tried).
- **What changes:** what the 0.21 maps' frames draw. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_rain_v021d_026g.py` (Unicorn 2.1; with the 0.21d exe for the drop parameters; the god-rays pass's entry for both stages, marked and not) under `align_probe_026g.py`; the self-test's test_writes, test_rust_hooks, test_rust_code and test_call_shapes on the default build; `check_lamps_026g.py` (the project sites' chain); the patch crate's tests and Clippy. **Not run in a game.**

### 3.112 The console command `collision` (written 2026-11-16, README patch 156, the next release's revision; only in private rooms and replays 2026-11-28; the rules: `collision-view.md`) — PROVEN in the code, the registration, the console's execute, update_camera over a made-up physics world (shapes laid out as the game's), the two options reads and the render site run with Unicorn in both exes, the BVH query stubbed; not run in a game

The owner, 2026-11-16: a console command that shows the invisible collisions and the collisions in general, each group in its own colour. The first build drew the broadphase's boxes; after playing it: "this doesn't give people idea on what is collision and where". It now draws the shapes themselves as lines. Then (the same day): names for the filters ("why 2 a and 8, those are not good UX?"), each filter showing what stops it, and the options printed when it is turned on. `collision` turns it on (every group) and off; `collision walk` shows what stops walking (the walk group 2 and the solid group 0Ah), `collision shot` what stops bullets and the camera (shot 8 and solid), `collision solid` the solid group, `collision anomaly` the damage zones; the name shown again turns it off, another switches. 2026-11-17 (after revision 63): `fill` after any of them (or alone) fills the surfaces too, to find holes, and the room is twice as large (131072 lines).

- **No stock debug draw to turn on** (PROVEN). bullet_physics_world's vtable (0x9E2EBC) keeps 0.10b's order: the destructor 0x74A00, tick 0x75550, initialize 0x74B20, destroy 0x74F20, set_renderer 0x750C0 (the Bullet world's setDebugDrawer, vtable +8), debug_draw_world (+14h: 0x1AF330, a bare `ret`; 0.10b's drew every object through Bullet's debugDrawObject), draw_object 0x750D0 (the Bullet world's debugDrawObject, its vtable +14h), ... No console variable names a physics debug draw, and the exe has no btIDebugDraw implementation (no RTTI of one) for debugDrawObject to draw through; its own mesh branch would ask for every triangle of a mesh (Bullet's infinite box). So the patch walks the shapes itself.
- **The objects** (PROVEN). The physics world's +3Ch is its Bullet world (btDiscreteDynamicsWorld; 0.10b's m_dynamicsWorld is +34h). m_collisionObjects is the btAlignedObjectArray at +4: size +8, data +10h (updateAabbs 0xA01E0 walks it). An object: +10h m_worldTransform (three basis rows of four floats, the origin), +0C8h its broadphase proxy (0 outside a world), +0CCh its shape, +0D8h m_collisionFlags (1 static: updateSingleAabb 0x9FF40 sets a static object's box at once, 0xA0109). The broadphase (+4Ch) is a btAxisSweep3 (RTTI of 0x9E44A8); its setAabb (0x94C00, `ret 10h`) writes the proxy's aabbMin +10h and aabbMax +20h (Bullet's frame, z the game's -z); the proxy's +4 is the filter group.
- **The shapes** (PROVEN; 0.10b's collision_shapes.cpp makes them: create_bt_primitive's btSphereShape, btBoxShape, btCylinderShape and btCapsuleShape, create_btBvhTriangleMeshShape, create_compound_shape's btCompoundShape of primitives with or without a mesh child). A shape's +4 is its type: 0 box, 8 sphere, 10 capsule, 13 cylinder, 21 btBvhTriangleMeshShape, 31 compound (the exe's RTTI has no other shape a level object could be but btConvexHullShape and the triangle shapes, which the game does not make for them). btConvexInternalShape: m_localScaling +10h, m_implicitShapeDimensions +20h, m_collisionMargin +30h (getMargin 0x74190). A box's surface is its dimensions plus the margin (btBoxShape::getAabb 0xA97B0); a sphere's radius dimensions.x times scaling.x (its getMargin 0x74280); a capsule's m_upAxis is +40h, its radius dimensions[(up + 2) % 3], its half height dimensions[up] (btCapsuleShape::getAabb 0xA5B10); a cylinder (btCylinderShape, vtable 0x9E4B9C, the Y axis's; no btCylinderShapeX or Z in the exe) is its dimensions plus the margin, radius x, half height y. btCompoundShape: m_children's size +10h, data +18h, 50h a child (its transform, +40h its shape; setLocalScaling 0x8AD90 scales each child's shape and origin, so a child's transform and shape are as the compound is scaled).
- **A mesh's triangles near the eye** (PROVEN). btBvhTriangleMeshShape::processAllTriangles (0xA8660, the shape's vtable +38h; thiscall (callback, aabbMin, aabbMax), `ret 0Ch`) asks its BVH (+40h; btQuantizedBvh::reportAabbOverlappingNodex 0xC26C0) for the triangles in the box, in the shape's space (the mesh interface's scaled vertices), and its node callback (processNode 0xA86A0) calls the callback's vtable +4, processTriangle(triangle, part, index), with the triangle's three btVector3 (0xA8969). The patch's callback is ours: 8 bytes, its vtable a copy of btConvexTriangleCallback's (0x9E4F90: the destructor 0xC55B0 and processTriangle 0xC5600, `ret 0Ch`; RTTI 0xA3D4DC), processTriangle the patch's (`triangle_callback.process`), the second word the address of the query's visitor (`vostok::shape`). The query only reads the mesh and its BVH.
- **Damage zones** (PROVEN in the code; the owner, the same day: "can we draw anomaly damage zones too?"). A map's damage zones are the loaded project's (game_world +1D88h, set_game_project 0x1F83FE): its vector at +19Ch..+1A0h (project_cooker_simple::on_damage_zones_loaded 0x22E55F pushes each zone, a reference held). A zone is a survarium::damage_zone (constructor 0x2989D0: its vtables at +0, +108h, +10Ch, +408h), damage_zone_core at +0 with its collision_sensor at +108h, as generic_anomaly_core::activate_damage_zone (0x31B9A0) passes it to collision_sensor::insert (0x3080B0): the sensor's geometries +14h (the zone's +11Ch), their count +18h (+120h), m_is_active +1Ch (+124h; insert sets it, deactivate_damage_zone 0x31B9F0's damage_zone_core::deactivate removes it). A collision_geometry's ghost is its +18h (a vostok bt_ghost_object), the ghost's Bullet object its +18h, put in the world with the geometry's group (+20h) and mask (+22h) while sensing and kept with its transform and compound shape (0.10b collision_geometry::load: create_compound_shape of the zone's meshes) while not. The patch draws each zone's shapes (vostok::world::for_each_damage_zone) red while active, dim red (60h) while off, the zones within the radius and read before the level, so the cap never drops them; a hash of the zones' states is part of where a read was made, so a zone going on or off is read again. LIKELY: the format's red is the low byte, so red is red (the other colours do not depend on it).
- **The groups** (PROVEN in the code and the data). The map's `collision_objects` carry `cgroup`/`cmask` 2/4 (walker meshes, boundaries, lids), 8/10h (the hittable meshes, camera walls; STALKER foliage 8/20h) and 0Ah/14h (both): every 0.26g map's. The code's own: a living player's hit model 40h/11h (base_player::activate_physics 0x2D995A, its deserialize 0x2DBAE5), a character controller 824h/3 (its constructor 0x7B4B7; insert 0x7F4A0), a battery 0A18h/418h (victory_item_core::activate_physics 0x301CFA), a thrown grenade 818h/8 (grenade_core::throw_grenade 0x303C75), the lobby's decal markers 20h/20h and 800h/800h.
- **What is drawn** (the patch's rule). A static object (flag 1) of a group the filter shows (2, 8 or 0Ah) whose broadphase box is within the radius of the eye: its shape's lines where its transform puts it (a compound's children at the compound's transform times theirs), a mesh's only for the triangles whose box is within the radius (the BVH asked with the eye's box in the mesh's space), an edge the triangle shares with the one just before it (two equal corners) left out. The radius is 20 m; a read that does not fit its room (131072 lines, fewer with the fill) is read again at 10 m, then 5 m, and at 5 m cut where the room ends. Each group its own colour (walk green, shot magenta, solid white: red and blue alike, so the vertex format's order of them does not matter). Never a player's hit model (40h, whatever its flags), a controller, a battery, a grenade: the view shows the map's collision only, which every player has.
- **The thread** (PROVEN by the call order, ragdoll.md section 1). The lines are read at `camera.viewed` (patch 133's site, its handler first), in player::mt_draw after game_world::tick's move, on the thread that steps the physics world: nothing adds or removes an object then (LIKELY for mt_draw's other tasks: they ray-test, they do not add). Only while a match's world is shown: game_world's active byte (+0D4h; base_game_scene::on_activate sets it, game_world::on_deactivate clears it), which the game's thread writes and which lives in the game for the whole run, so the render thread reads it too (`vostok::world::match_shown`); the lobby's characters' cameras never start a read. A read is made on a start or a filter's change, when the eye moved more than 0.5 m since the last, a damage zone went on or off, or in another world (the first build read every frame: the radius flipped with the eye's sway and a frame's lines were drawn once, so the render frames between two reads showed none). One state enum (Off, Starting, On with the last read's place and radius, Reading while the spare is out) and the rooms' own (Unmade, Home: shown and spare, Lent: the spare out), in a `vostok::YieldingLock` (the render thread holds it through its draws): the two rooms (4 MiB of vertices each, 262144; shared indices: 64 KiB of 0..32767 for the lines, 128 KiB for the fill) are VirtualAlloc'd once, outside the lock, all or none (`vostok::memory_profile::reserve`, never an engine arena: the multithreaded one was full in the bake-stress runs, §3.78); a read takes the spare out, fills it outside the lock and shows it only when the view still waits for that read (else it goes back unshown and the start stays due, its census with it). The render thread draws the lines shown every frame while a match is shown; off, it takes the lock and compares once. Each end is moved toward the read's eye by the more of 1 cm and 0.5 % of its distance (the owner's screenshots: lines on walls dashed). The radii are 20, 10 and 5 m; a read starts at the last that fitted (one larger when it used under a quarter of the room) and stops at the first that is not cut (a line refused, not merely the room full); objects, compound children and primitives are skipped by their bounds, a mesh's triangles by theirs, and a full buffer skips the rest of the walk. Without the rooms the console says `collision: no room for its lines, still off`.
- **The draw** (PROVEN in the code; how it looks not seen). renderer::render (0x13D010) draws its debug lines twice: after the scene's on_draw_scene(true) (boost::function1<void,bool> 0x205E0 at 0x13D9BC, while the cc_bool 0xA71DB7, on by default, is set) with system_renderer::draw_lines' technique 0 (0x13DA08), and after the interface with technique 3 (0x13DCAE). draw_lines (0x11CD10: EAX the vertices' end, entry ESP+4 the system renderer [2260480h], +8 the vertices, +0Ch and +10h the u16 indices, +14h the technique; `ret 14h`) asks is_effects_ready (0x11C900) and draws a line list (the backend's render_indexed 0x3C92F0, topology 2) of 10h-byte vertices (xyz, the colour). The vertex stream is 100000h bytes (+74h, 0x11C265; the index stream +8Ch the same), and its lock (0x3D7640) starts over at 0 when a lock does not fit but never checks a lock against the stream, so the patch calls draw_lines with 32768 vertices at most (half the stream) and the same indices 0..32767. The site `render.debug_lines` is the first pass's span after on_draw_scene (0x13D9C1, `mov edi,[esp+1Ch]` / `mov edx,[edi+6334C4h]`, 10 bytes, nothing branches into it), where the game's own queued lines are drawn next with the same technique: the depth target and the view are the scene's. That technique 0 tests depth is LIKELY (0.10b's scene::flush draws that pass with the depth used; the other pass clears it first).
- **The fill** (PROVEN in the code; how it looks not seen). system_renderer::draw_triangles (0x11E370; entry ESP+4 the system renderer, +8 and +0Ch the vertices and their end, the same 10h-byte vertices as draw_lines', +10h and +14h the u16 indices, +18h's low byte the override; `ret 18h`) picks a technique of the colored effect: the override set, 3; else 2 while the color write (+150h) is off, else 1 in grid mode (+140h), else 0; the constructor sets +140h 0 (0x11C33B) and +150h 1 (0x11C342), so 0. It draws a triangle list, then the same again with technique 4 (0x11E4BC). The techniques (effect_system_colored::compile 0x16B2C0): 0 "color" / "color", alpha-blended (state_descriptor::set_alpha_blend(true, SRC_ALPHA 5, INV_SRC_ALPHA 6), 0x16B35D) with the descriptor's other defaults (state_descriptor::reset 0x3E2DC0: fill solid 3, cull back 3; depth enabled and written, LESS, LIKELY from the defaults 0x3DE0E0); 1 "color_top" / "color_doted", depth enabled, written, LESS_EQUAL; 2 color write none (effect_compiler::color_write_enable 0x3D9D80): depth only; 3 "color_cover", blended, with the positions texture and engine/ssao_rotate; 4 "color" / "color_wireframe", blended, fill WIREFRAME 2 (0x16B608). So the fill blends, is depth-tested and writes depth, and culls back faces: the patch gives each triangle both ways round (indices (0,1,2),(0,2,1) a triangle, 32766 vertices a draw), and the game's pass 4 draws its edges again, translucent. The patch draws the fill first, at the same site, then the lines; a filled corner moves toward the eye by half a line end's step, so the fill lies over the surface and under its lines. A triangle's colour is the group's times 0.4 + 0.6 |n.y| (n its unit normal), alpha 77. A box's faces are filled (12 triangles), round primitives are not. The lines take the room from its start and the triangles from its end, the room full when they meet (`vostok::debug_lines::LineBuffer`), so neither has a share of its own: a mesh read filled takes about 1.5 times the room of its lines, and the radius steps down sooner.
- **The colour** (LIKELY). draw_lines' vertices hold the colour as a u32; the render stages pass 0xFF0000FF for 0.10b's red light boxes, so red is the low byte (R8G8B8A8). The three colours do not depend on it.
- **The patch** (`rust/patches/src/collision_view.rs`, `collision_view.toml`; `vostok::world::PhysicsWorld::for_each_object` and `CollisionObject::{pose, shape}`, `vostok::shape`, `vostok::debug_lines`, `vostok::geometry::{Aabb, Pose}`; `vostok::console::Line`, moved from patch 133): `configs.start` (order 9) registers the command as patch 133's (the copy `collision_view_methods_vtable`); `camera.viewed` (order 2, patch 133's order 1) makes the lines; `render.debug_lines` draws them (`engine_draw_triangles`, `engine_draw_lines`); the copy `collision_view_triangles_vtable` and `on_triangle` are the mesh query's callback (`engine_process_all_triangles`). hooks_026g.py: two patches' copies of one vtable slot are not a chain and do not overlap (a vtable hook writes only its own copy); the hook types TriangleSink, Triangle and u32. About 13 KiB of patches.code and the two pointers; the arena 0x14144C bytes of its 0x180000.
- **Only in a private room's match or a replay** (the owner, 2026-11-28: "collision fill only works in private lobbies", then: the line view must not be allowed everywhere either; the rule: `collision-view.md`, "Where it works"). The whole command, every filter, lines and fill. The server says it: srp's block after the options gets the entry 8, one byte 1 (`static_info::SRPX_PRIVATE_ROOM`, `Privacy::PrivateRoom`), in every 0xE4 of a match the lobby made for a room with a PIN (`MatchKind::PrivateRoom`, and `MatchKind::WithBots(BotsFrom::Room)`, told from Play vs Bots' `WithBots(BotsFrom::Play)` for it: paid alike, as against bots), its late joiners' too (`registry::privacy`); `srp-validate`'s options check and the server's reader take it once, of that one value, in any mode. Two more lohooks, order 8 after the other patches' at the two options reads: `static_info.options_read` reads the entry (an entry of another tag or length stepped over, a cut one ends the block, as every patch reads the block), `replay.options_read` makes the match shown a replay. The state's third part, `Shown` (Public, PrivateRoom, Replay; Public until the first options are read), is what the last options read say. A request that would turn the view on or switch its filter where `Shown` does not allow it is refused (`collision: only in private rooms and replays`; no rooms made for it; `Collision::asked`); turning it off and the usage are as anywhere. No read is made there (`next_read`). An options read that changes whether a view on is allowed starts it again (nothing of the last read shown; a read out is dropped when it comes back): read, with its legend, once allowed; to a match that does not allow it, `collision: only in private rooms and replays: nothing drawn in this match`. A live game's spectator is the live match's (network_client): its options are a match's. Older exes step over the entry (no patch refuses an unknown tag; the client's 0xE4 check bounds only the LZMA2).
- **What changes:** one more console command and two lohooks that check a lock a frame; two at the options reads. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_collision_view_026g.py` (Unicorn 2.1.4): `collision` registered once (the original: unknown command), its vtable's slots; `collision` on with the options' four lines, the room VirtualAlloc'd once (4 MiB twice, 64 KiB and 128 KiB), the census a line a group over a made-up world (a turned box, a compound of a sphere, a cylinder, a capsule and a mesh, a mesh; a hit model of group 40h with the static flag, a controller, a battery, a moving walker object, a far one, a shape of type 24, an object with no proxy); processAllTriangles asked for each mesh with the eye's box (20 m) in its space, through a callback whose vtable is the copy (btConvexTriangleCallback's RTTI and destructor, processTriangle ours), its stand-in calling processTriangle as processNode does; the render site's span then calls draw_lines once with the system renderer, technique 0 and indices 0..n: the box's 12 edges at its turned corners, the sphere's 36 lines on its radius, the cylinder's 28, the capsule's 52, the near triangles' edges of both meshes and not the far one's, each in its group's colour in the game's frame; once; the span's registers as the original's; a strip 15 m away drawn (its shared edge once), a triangle 26 m away not; `collision shot` (shot and solid), `collision 8` the usage and the options, `collision walk` (walk and solid), again off, `collision solid`, `collision` on and off; `collision walk fill`: one draw_triangles with the system renderer and override 0 before the lines, the walk box's 12 face triangles and the solid mesh's near 2, the indices each triangle both ways round, alpha 77, the box's floor and ceiling full green and its sides 40 %; `collision fill` (every group filled, the options with it), again off; the options reads run whole (process_static_match_info from its pushes through the game's own match_options::deserialize past the site, a replay's chunk 1 to its `ret 8`, check_blackout_026g's runs at addresses of the check's own): before any options `collision`, `walk`, `anomaly`, `fill` and `shot fill` refused, nothing turned on, no room made, the usage as before; after a public match's options (a block without the entry) refused; after a private room's (the entry after an unknown tag) every check of the view; a filled view then given a public match's options says so once, reads and draws nothing, another filter refused; another public match's says nothing; a replay's brings it back filled; a private room's after it keeps it with no read; the entry of value 0 is a public match's; `collision fill` there turns it off. A frame of more than about 7 000 lines cannot be run there: Unicorn re-executes a store of push's and loses the carry of the bounds check's compare before it (a false panic, the same at any address, any TCG buffer size); so the cap's step-down (`frame`) and the 32768-vertex draws (`LineBuffer::line_chunks`, `triangle_chunks`) are the crate's tests. `cargo test` and `cargo clippy --all-targets` of the patches crate, check_engine_026g.py (the new library rows), check_hooks_026g.py, check_console_where_026g.py and the checks sharing configs.start pass. **Not run** in a game: the real BVH query over a game mesh, the lines themselves (colour order, depth test, the look, the cost), a replay, a spectator.

### 3.83 Ctrl+V pastes into the console's line (written 2026-11-17, README patch 157, the next release's revision; the rules: `console-paste.md`) — PROVEN in the code, the text edit made and every key taken through its own bindings with Unicorn in both exes, Windows' clipboard stubbed; not run in a game

The owner, 2026-11-17: "let's add ctrl+v to console".

- **The console's keys** (PROVEN). `console_impl::on_keyboard_action` (0x1EAA0, 0.21d's 0x1924F) keeps a pressed Esc or `~` (closes), Up and Down (the history), Tab (completion) and Caps Lock (0x3A) and gives every other key to the ui (0x1EDFC), which gives it to the line, a `vostok::ui::ui_text_edit` (ui_world::create_text_edit 0x346610: 2B0h bytes, the constructor 0x347710).
- **The text edit's keys** (PROVEN). init_internals (0x34A5E0) makes its key bindings, each {+8 the key, +0Ch the kind (0 any, 1 down), +10h the modifiers}: two bits each, Ctrl bits 0-1, Alt 2-3, Shift 4-5, 0 up, 1 down, 2 either (the test 0x34B430 against the edit's +2ACh, which the Shift, Ctrl and Alt keys' own bindings set, 0x347B20). Its keyboard action (0x348A10, thiscall (?, key, kind), `ret 0Ch`) runs every binding of the key that matches, and keeps the last one taken for the key's repeat (+278h; 0x348AC0). A method binding's execute (0x34B4C0) calls its method with the edit as ECX. The bindings: Left, Right, Home, End (any modifiers), Ctrl+A select all (0x347FC0), Ctrl+C and Ctrl+Insert copy (0x348120), Insert overwrite (0x347FE0), Ctrl+Z undo (0x3483F0), Ctrl+Shift+Z redo (0x348490), Ctrl+X and Shift+Delete cut (0x3481F0), **Ctrl+V and Shift+Insert paste (0x3482C0, `mov ebx,3482C0h` at 0x34AA5C: the function's only reference)**, Backspace (0x348510), then a character binding a key (0x34A4C0: its two characters, Ctrl up, Alt up, Shift either; a letter's from the key's name when that is a letter of the user's locale, 0x34B579). So Ctrl+V types no v (Ctrl up only), and Ctrl+Shift+V reaches no binding.
- **The paste, the copy and the cut are stubs** (PROVEN). Each only logs `ui_text_edit::paste_from_clipboard not implemented` (channel `ui`, level 3; its `__FUNCSIG__` names it), as 0.21d's (0x21152B). The game imports user32's OpenClipboard, GetClipboardData and CloseClipboard (delay-loaded: 0xAEFEDC, 0xAEFED8, 0xAEFED4) for its Scaleform text fields (survarium::text_clipboard), none of them for this edit.
- **Typing** (PROVEN). A character binding (0x34B4D0) deletes the selection (0x3486A0, ESI the edit: the line without [+2A8h, +2AAh), the caret and the selection at its start), then inserts its character at the caret (0x348000, ESI the edit, `ret 4`: the line up to the caret, the character, the rest; or over the caret's character in overwrite mode, +2AFh) through set_text (0x3479D0, thiscall on the edit's +4, `ret 4`) and moves the caret one on (set_caret_position 0x3488A0, thiscall (position, select), `ret 8`). set_text does nothing for a text equal to the line (_stricmp 0x426F29); else it cuts the text at the max length (+2A4h, 0FFh from the constructor), assigns it to the line (a buffer_string at +48h over an inline 200h bytes), fires event 5 (text changed: the console's tips, console_impl::on_text_changed), clamps the caret and pushes an undo step {the text, the caret before the change} (+280h; not while an undo or a redo runs).
- **The patch** (`rust/patches/src/console_paste.rs`, `console_paste.toml`; `vostok::text_edit::{TextEdit, EditChar, Typed}`, `vostok::clipboard::text`): a lohook at paste_from_clipboard's start (`console_paste.paste`, 0x3482C0, 9 bytes; its exit `pasted` the function's `ret` at 0x34838F, the stack as at the site). It opens the clipboard (no window), takes CF_UNICODETEXT, locks it and reads it as UTF-16 to its zero, no further than GlobalSize (kernel32's, by GetProcAddress: not imported) says, an unpaired surrogate U+FFFD; unlocks and closes. The text's first line (to a control character, U+2028 or U+2029), its printable ASCII characters alone, at most 511, is the paste. With any, and room on the line (the max length, at most the buffer's 1FFh, less the line without its selection): the game's delete of the selection when there is one, then one set_text of the line with the characters that fit at the caret, then the caret after them (set_caret_position with select 0: no selection). Nothing else: no text, no room, an empty first line, an open clipboard elsewhere change nothing.
- **What changes:** Ctrl+V and Shift+Insert paste in the console's line (the paste is the text edit class's: any of its lines). Every other key's binding is untouched. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_console_paste_026g.py` (Unicorn 2.1.4): the text edit made by the game's own ui_world::create_text_edit (its constructor and bindings) over a made-up world, the keys through its keyboard action: W H E R E, Shift+V, plain V, Ctrl+Shift+V, Ctrl+C, Ctrl+A, Ctrl+X, Ctrl+Z, Home, End the same in both exes; Ctrl+V in the original logs its line and changes nothing; in the build it pastes at the caret (one text-changed event, one undo step), over a selection (deleted first: two events), the first line alone (CR LF, LF, a tab, U+2028), non-ASCII left out (Cyrillic, é, an emoji, a lone surrogate), cut to 255 and to a max length of 10 with the line kept, nothing for no text, an empty first line, no room or a clipboard another program holds (the selection kept); the clipboard opened once and closed, its memory unlocked first, read only to its zero or GlobalSize's end; Shift+Insert pastes too. Stubbed: the allocator, the key names (none), the repeat's clock (0x106A00), log_message, and Windows.
- **Not tried:** a game; Wine's clipboard with its X11 and Wayland drivers.

### 3.84 The first-person eye stays out of the level's surfaces (written 2026-11-17, README patch 158, the next release's revision; the rules: `head-clearance.md`) — PROVEN in the code, update_camera with the eye's hooks and the view's update run with Unicorn in both exes, ray_test stubbed; not run in a game

The owner, 2026-11-17, crouched under a fallen log on level_06/day_8: "the head (and camera) can very easily clip into textures", "there are many places like this", "the fix should be general".

- **The eye** (PROVEN). update_camera (0x1F3480) gives the view, in the handler's modes 0 and 4, the player's +44Ch (computed_head_transform 0x2DA4B0: bone Item times +40Ch; EAX at 0x1F3643, `camera.eye`), which update_inverted_view (0x2422B0) copies into the view (+48h) as it is. The near plane is 0.05 m times the zoom (0x9CC878; `battery-hit.md`), 65 degrees vertical. Seen with `where`: the eye 1.06 m over the feet crouched (1.5 m standing), 0.13 m ahead of the controller's axis; the capsule is 1.1 m crouched and 1.8 m standing (gameplay/players/default.player), so crouched the eye is in the capsule's round top, 2-4 cm from what the capsule touches, and the near plane's corners (0.07 m out) cross it. At the owner's place the log's underside (`level/06/object_5`) is 1.18 m over the ground, its drawn, bullet and walker meshes one surface; an object with shot but no walker collision lets the capsule in.
- **The patch** (`rust/patches/src/head_clearance.rs`, `head_clearance.toml`; `vostok::camera::given_eye`): a second lohook at `camera.eye` (order 2, after the ragdoll's, now order 1). For the camera's player's own eye (EAX its +44Ch: not the ragdoll's): one ray (`PhysicsWorld::shot_ray_test_past`, its filter its own, group 10h, mask 8: the level's shot collision, the lobby camera's filter, every object of which has get_triangle_material; it goes on through triangles of the leaves' game materials 24, 44 and 49, read with get_triangle_material as on_step reads its ground's, from 1 mm behind each, 16 at most) from 0.4 m under the eye on the body's up (+41Ch) over its feet (+40Ch's place) to the eye and 0.12 m past it; a hit puts the view's eye 0.12 m short of it on that way at once (`camera::look_from`, the eye's turn kept), and the pull eases back at 6/s (1 - e^(-6t)) when the way clears. 0x1F3643 is shared: the ragdoll's hook first.
- **What changes:** the view alone, in modes 0 and 4. The eyes' transform, the shots, the hit models and the controller are the game's; the warmup's orbit and the ragdoll's eye untouched. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_head_clearance_026g.py` (Unicorn 2.1.4): update_camera from its entry in both exes to 0x1F3650 for modes 0, 4 and 3, with no physics world, and a stand-in ray_test (a plane across the way, or nothing): the original's view and registers with nothing in the way; one ray from 0.4 m under the eye, 0.12 m past it, group 10h mask 8 on the player's world; a surface 0.47, 0.32 and 0.05 m out puts the eye at once 0.12 m short of it (at the start for the last); it eases back by e^-0.6 in 100 ms, and after a while the view is the original's bit for bit; mode 3 and no world: the original's, no ray. `check_ragdoll_026g.py` passes with the shared site (its ray stub answers the eye's ray with nothing). `cargo test` and `cargo clippy --all-targets` of `patches` clean. **Not run** in a game.

### 3.85 The console's output scrolls (written 2026-11-17, README patch 159, the next release's revision; the rules: `console-scroll.md`) — PROVEN in the code (0.26g against 0.10b's console_impl.cpp, console_impl_input.cpp, ui_scroll_view.cpp), the three hooked functions run on the game's own scroll view with Unicorn in both exes; not run in a game

The owner, 2026-11-17: "I also wish scrolling in console was supported".

- **Where the lines are** (PROVEN). The console draws the game's log file, not a buffer of its own: `console_impl::tick` (0x1D0D0, 0.10b's line for line; `this` and the scene view on the stack, `ret 8`, called by game_console::tick 0x1C740) reads `core::g_log_file` (0x1F1D608: the run's `<application>_<user>.log`, made anew at each start, `logging.log_named`) under its transaction: its line count (+4438h), `goto_line` (0x112740) and `read_next_line` (0x1129A0). The file keeps the place of every 256th line (+40Ch..+410h; goto_line seeks the line >> 8th, then reads past the rest), so the history is every line of the run, nothing kept in memory but that index. The view shows floor(height / 20) of them (the view is half the base screen less 30 pixels high: 17 lines at 768), each a ui_text 20 pixels high (0xA2D7E4), coloured by `<Warning>` and `<ERROR>`.
- **The view** (PROVEN). The output is a `vostok::ui::ui_scroll_view` (console +18h; ui_world::create_scroll_view 0x3466A0, 1D4h bytes, the ctor 0x349540): the scroll_view interface at +0 (vtable 0xA1DCCC), its window at +4 (0xA1DCFC: its size at +14h..+1Ch, so the height at the view's +18h), the flags at +44h (bit 1 follow the last line, set by the ctor), the pad at +48h (its position y the view's +54h, its size y +5Ch), the bar at +88h, the v scroll at +1C8h (a ui_scroll_v_source, vtable 0xA1DCB0, its step +8). The v scroll's position is the pad's y: 0 at the top, -(length - height) at the end (ui_scroll_bar::move 0x34BD50 clamps it there); set_position (0x349CA0) moves the pad through its window's set_position and the bar follows (0.10b's on_pad_pos_changed).
- **The tick's two ways** (PROVEN, 0x1D179..0x1D5A6). It reads the v scroll's |position| and the follow flag. Not following and the position as last time (+0Ch, within 1e-5): it only adds the new lines' height to the last item (the tail), so the view stays where it is. Otherwise (the position moved, or following and the count changed): it clears the view and fills it again, a spacer as high as the position (following and more lines than shown: count x 20 - height + the line's 18, the newest line the view's last), floor(height / 20) lines from line floor(position / 20) (at most count - shown), a tail for the rest; it keeps the count (+34h), the position (+0Ch) and sets the step 20. Following, the view's recalc puts the pad at the end (move_end). So the flag and the pad's position are a scroll's whole state; the stock console never clears the flag, and nothing moves the pad but the view's own keys (Up, Down, Home, End while the view has the focus: Caps Lock moves it from the line, 0x1EB1E; Up and Down never reach it, the tips take them first).
- **The input** (PROVEN). The console's input handler is the game console's +268h (vtable 0x9DC030; create_game_console 0x1A6D5), added to the input world when it opens (on_activate 0x1C760, +26Ch's vtable+10h) and removed when it closes; its input_priority is 5 (0x2080C0), before the game world's 7 and the player's 10, and the input world stops at the first handler that answers 1 (the keyboard 0x3B9B47, the mouse 0x3B9F10). Every slot answers 1: on_keyboard_action (slot 0, 0x1C7F0, the kind moved to EAX for console_impl::on_keyboard_action 0x1EAA0, AL 1 on every path), on_gamepad_action, on_mouse_key_action and on_mouse_move (0x1C810: x, y and the wheel's z given to the dialog, whose handler takes nothing). So while the console is open no key and no wheel turn reaches the game; the player's handler, whose on_mouse_move keeps the wheel (+348h), never sees it.
- **The patch** (`rust/patches/src/console_scroll.rs`, `console_scroll.toml`; `vostok::console_view::{ConsoleView, ConsoleKey, ConsoleWheel, opening, Shown, Place}`): three lohooks, each before the stock code, which then runs as before. `console.key` (0x1EAA0, 9 bytes): a key's down (kind 1) of Page Up (C9h) or Page Down (D1h) moves the view a page (the lines shown less one), End (CFh, so Ctrl+End too) or Enter (1Ch, the line's commit, before the command's lines) puts it at the newest line. `console.wheel` (0x1C810, 6 bytes): z / 40 lines (three a notch of 120), a smaller turn one line, forward up. `console.activate` (0x1C760, 6 bytes, before patch 107's `console.opened` at 0x1C77E in the same function): the newest line. A move up clears the flag (set_follow_last_line 0x349C60) and sets the pad at the new top (set_position), at least 0; a move that reaches the end (length - height, read again each time, so new lines while up move it) sets the flag and the pad at the end. A view the tick never filled (step 0) does not move. The patch keeps no state: the next tick fills the view where its pad is.
- **What changes:** the console's output scrolls. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_console_scroll_026g.py` (Unicorn 2.1.4): the game's own create_scroll_view makes the view (its ctor, pad, bar and v scroll), left as the tick leaves it (1000 lines, step 20, the pad at its end following, or at a top not following); on_keyboard_action, on_mouse_move and on_activate run on a made-up console around it (its dialog, line and input world stubbed). In both exes every key and move is taken (AL 1) and EBX, ESI, EDI, EBP kept; the original never moves the view. The build: the wheel 3 lines a notch, 1 for a turn of 15, none without a turn; Page Up and Page Down 16 lines; the flag cleared up and set at the end; End, Enter, the opening to the newest; held and released keys, Left, A, Home nothing; the top stops at 0; a longer pad's end; a log the view holds, a view never filled: nothing. The state read back through the game's get_follow_last_line, get_position and get_length.
- **Not tried:** a game. The tick itself is not run (the log file).
- **Other patches on the console:** patch 157 (Ctrl+V, `console_paste.paste` in ui_text_edit) touches none of these functions; patch 107's console text (#2146) hooks game_console::on_activate and on_deactivate at other bytes (0x1C77E, 0x1C7D3): the two lohooks in on_activate do not overlap.

### 3.86 Map ids over a byte (written 2026-11-16, README patch 154, the next release's revision) — PROVEN in the code, both options reads and the six readers run with Unicorn in both exes (`check_map_id_026g.py`); not run in a game

The owner, 2026-11-16: maps_dict ids wider than one byte (14 of 0..254 were free). The dictionary is 32-bit (`maps_dict[].id` a T_INT; `items_dictionary::map_descriptor_by_id` 0x21F910 compares a dword), but the match options carry the map as one byte.

- **The byte** (PROVEN). `match_options::deserialize` (0x1F0E70: EAX the reader, entry ESP+4 the options, ESP+8 the items dictionary; `ret 8`; called only at 0x27B928 and 0x1F096C) stores it at +577B4h (0x1F0EAD). Besides that store the field is named by six instructions, each `movzx r32, byte [r+577B4h]` (7 bytes): `game_world_ui::initialize_match` 0x234CFD, `network_client::query_players` 0x27AFA7, `process_static_match_info` 0x27BC26 (the "Map : %s (%d)" log) and 0x27BE8B (the id pushed to switch_to_level_loading), `refresh_quest_ui_data` 0x2A3603, `game_world_core::game_world_core` 0x2D01F3 (its map_descriptor_by_id call 0x2D01FA). A scan of `.text` for the displacement finds nothing else.
- **The word** (PROVEN). +577B8h, a dword before the score weights, is the game's "match maker id": read once, by the static info's log (0x27BB57, `mov ecx,[esi+577B8h]`), written by nothing (no displacement but that read; the options are copied whole or not at all).
- **The patch.** `patch_026g.py`'s `MAP_ID_READERS` turns each reader into `mov r32, [r+577B8h]` and a nop (the same modrm, the same length; no relocation under them). `map_id.rs` fills the word at both options reads (`static_info.options_read`, `replay.options_read`, order -1: before patches 65, 86, 83, 88 and 142, so the breadcrumbs and `where` read the whole id too): srp's block's tag 4, a u16 over 255 whose low byte is the options' byte, else the options' byte. An old server's match and an old replay (no tag) load as before.
- **The server** (`survarium::v026g::dictionary::MapId`, a u16) writes the low byte and, for an id over a byte only, the tag before the mode's entry; ids of a byte send the same bytes as before. `srp_validate::messages::options` checks the whole id. A client without the patch would load `id & 0xFF`: the release that ships it raises the minimum revision, so no older client plays a map over 255.
- **Not changed.** The lobby's rows are decimal text (`int()` in the movies); the PvB choice's start (`size × 1000 + map`, the movie's PVB_SIZE_STEP) names ids up to 999, and the server refuses to list a bot map over it. A room's pool holds 256 entries at most (its bitmap, `lobby::rooms::POOL_BITS`), a limit of its own. The crash breadcrumbs' header keeps the id's low byte (version 1; the match entry has it whole).

### 3.87 Face choice: each player drawn with srp's face (written 2026-11-09, README patch 123, the next release's revision; the rules: `face-choice.md`) — PROVEN in the code, each site run with Unicorn in the built exe and the head beside the original's; not run in a game

- **How 0.26g draws a character** (PROVEN): profile_skin_visual_cook::on_configs_loaded (0x204560), the cook of a profile's look (its query's profile at EBP+10h, a lobby profile or a match place; its name at +8h), fills a skeleton_combined_cook_data (F328h bytes, [esp+1Ch]): records from 1 a model each of the kit's armour, in the slot table's order (0xA79870: gloves, torso, boots, pants, helmet, mask, back), each tagged 1 + its index (helmet 5, mask 6), an item's `additional_models` records of their own with its tag; then the head, record 0, from `gameplay/bodyparts/default` `body_parts.head.data` (0x205659..0x2056E6: base_model and part_name, tag 0), unless an item's `remove_head_model` took record 0 (the je at 0x205653). The combined skin's name, the resources' cache key, is a `%d_` (dict id) or `0_` a slot with the camouflages (0x2051AC, 0x204A7A), queried at 0x20579F: the head is not in it. First person hides the records tagged 0, 5, 6, 7 (player::set_head_visibility 0x1F37A0).
- **The patch** (`faces`: `rust/patches/src/faces.rs`, `vostok/skin_cook.rs`, `vostok/lobby_menu.rs`'s `OwnAccountRead`/`SquadMemberRead`, `vostok/options.rs`'s `Places`, `vostok/match_message.rs`'s `Proposal`; eight lohooks):
  - `lobby_client.own_account` (0x27030B, process_own_account after exp_next_level, 8 bytes; EBX the client, ESI the reader): srp's byte after `0x87`, the account's own face, kept with the account profile's name (+1E6344h + 8); with srp's second byte, the faces' count, both given to the lobby movie (`root.srp_faces`: the Face button and the faces' window know them from the lobby's first frame). The movie is the lobby menu's (client +1E56C0h the game, +5390h its lobby menu, +690h the movie's holder): the menu the dispatch gives the account to next (on_client_status_received 0x21D720 at 0x274B92, which fills the same movie), so it is there whenever an account comes;
  - `lobby_client.squad_member` (0x274C01, the 0x88 handler after the revision, 6 bytes; ESI the reader, EDI the member's profile, before on_squad_member_profile_arrived copies it to the member's lobby character, 0x222FE0 -> lobby_character::setup_profile 0x284B10): the member's face by its name, the eight told last (a name told again is the youngest);
  - `static_info.options_read`, `replay.options_read` (order 5, after patches 154, 65, 86, 83, 88 and 142): srp's block entry 5 (a byte a place) kept by place, with where the options' places are (the options' start, 45FCh a place, 20 of them); no entry, every place face 0; the last match's faces replaced;
  - `match_dispatch.message` (0x27A31F, order 2 of its chain, after patch 114's check, order 1): a late joiner's proposal (an `E4` of `FF 'L' 'J' 01`): its place, its name, its profile stepped over as `player_profile::deserialize_static` reads it (each item's length by the `stack` byte (+22Ah) of its entry, looked up among the dictionary's own entries (+130h, the count +134h, 3A0h each), as `late_join_validate_026g.c`'s `item()` does; the network client's game +53A4h), then srp's block after it: none, face 0; `SRPX 05 01 <face>`, that face; the face kept at that place of the match shown and by the name among its late joiners (the late join cooks the joiner's characters from its own copy of the profile, `query_players` in `late_join_026g.asm`, a place of the options only once installed), and the block taken off the message (the reader's size 7 less), since the late join's code (`prepare_hook` -> `lj_prepare` -> `late_join_validate_profile`) takes the bytes to the reader's end as the profile and refuses one with bytes after it. Other bytes after the profile: logged, left for that check to refuse;
  - `game_world.deactivate` (0x1F9520, game_world::on_deactivate's start, order 2 after patch 66's): the match's or the replay's scene left, its faces forgotten;
  - `skin_cook.head` (0x205662, `lea eax,[esp+0A8h]`, 7 bytes: past the head key's `mov edi,9FD770h`, which a base relocation covers; exit `made` 0x2056F0): with `body_parts.heads` in the data, the head made in Rust instead of the native block: the face of the cook's profile: one at a place of the options shown (its address the options' + n x 45FCh, n under 20) has that place's, whatever its name; any other is the lobby's, the account's own or a squad member's by its name, else 0; `heads[face]`, else `heads[0]`; its `data_mask` under a mask record (tag 6), else its `data_helmet` under a helmet record (tag 5), else its `data`, a missing variant its `data`; base_model, part_name and material into record 0 as buffer_string::assign (0x129BB0) does, tag 0; each of its `additional_models` (hair) a record after the kit's, tag 0 (hidden in first person with the head), the count +1, none past the 20 records; `f<face>_` added to the skin's name for a face but 0. Without `heads`, or when even `heads[0]` has no model: the native head (Continue).
  - `skin_cook.item_data` (0x204B36, `mov esi,[esp+10h]` / `mov eax,[esi+108h]`, 10 bytes, the join of 0x204B26 and 0x204B2F, no jump into it): a worn item, its entry's key chosen in EDI (`data`, or the torso's and the pants' `data_<model_type>`), cfg_child of the item's root by it next (0x204B40, no test that the key is there), the 24-byte node copied to [esp+20h], which the records' base_model, part_name, material, remove_head_model, model_type and additional_models are read from (0x2051C0..0x20561C; camouflage and decals are read from the root's `data` again, 0x204BD0, 0x204E54). For a helmet (profile slot 0, [esp+60h]) or a mask (slot 1) whose config has `data_head_<face>` as a table, EDI is that key (a static string, `faces.rs`'s `ITEM_KEYS`), the face the head's (the same tables: the profile's face when `heads` lists it, else face 0, which has no key of its own), and `f<face>_` added to the skin's name, which the head then does not add again (a `remove_head_model` item takes the head, not the face's other items). Any other slot, face 0, data without `heads`, or a config without the key: EDI as the native chose it;
  - The faces are kept in a `Lock` (the cook is a resource callback), a table per thing: the account's own, the squad's 8, the match's 20 (a late joiner's place and name too).
- New fields: skin_cook_frame `item` (+10h) and `slot` (+60h), items_dictionary `entry_count` (+134h), item_entry `size` (3A0h), player_profile `name` (+8h), lobby_client `own_profile` (+1E6344h), the frames `skin_cook_frame` (ESP: cook data +1Ch, body_parts +0A8h, skin name +348h) and `skin_cook_args` (EBP: profile +10h), skeleton_combined_cook_data (`parts` +234h, `part_count` +F324h) and its part (C0Ch: base_model, part_name +114h, material +228h, tag +C08h). No engine row.
- **Not handled:** a results screen's player (0x93) is a lobby profile: the account's own or a squad member's face, any other player's face 0.
- **What changes:** the look only. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_faces_026g.py` (Unicorn): the sites in place; data without `heads` byte for byte the original's head; each variant, the hair records, the skin's name, the lobby's faces by name and the match's and a replay's by place (the account's own place the match's face, a lobby profile the lobby's), an entry shorter and longer than the roster, a face the data lacks, every record in use, a `0x87` without srp's byte; a late joiner's proposal at the dispatch (the chain with patch 114's check): its face at its place and, for its own copy of the profile, by its name; an item the dictionary does not have leaves the proposal as it is, and item_by_id is never called; a worn item's entry (`skin_cook.item_data`, run past the entry's copy): data without `heads`, face 0 and a config without the key as the original's `data`, a mask's and a helmet's `data_head_<face>`, the skin's name named once, a torso's key left, a face the data does not list face 0's `data` as its head, a match's place by its options, a key that is no table `data`; the block taken off (the reader 7 bytes shorter, the span replayed), none without a block, other bytes left and logged; not run: `game_world.deactivate` (patch 66's handler is first in its chain; the faces forgotten there are the crate's unit test). `check_message_check_026g.py`, `check_hooks_026g.py`. `cargo test`/`clippy` of the crate. Not run in a game.

### 3.88 The render's geometry pools, and buffers with the same bytes sharing a range (written 2026-11-20, README patch 164, the next release's revision) — PROVEN in the code, the three sites run with Unicorn in both exes over a made-up pool; RUN in a game under Wine (the faces memory test's 10 v 10)

- **The pools** (PROVEN): resource_pools::allocate_geometry_pool (0x11AA10, called by resource_pools::initialize 0x11A250, which logs "geometry pool size") makes two hw_buffer_pools (0x3D40D0, 2090h bytes of the render arena each): the index pool, 20 chunks of 1 MiB (`push 1` / `push 100000h` / `push 14h` at 0x11AA37), and the vertex pool, 22 chunks of 4 MiB (`push 0` / `push 400000h` / `push 16h` at 0x11AA6D): 108 MiB. A chunk (0x3D3C70, C028h bytes of the render arena) is a D3D11 buffer of usage DEFAULT with no CPU access, bound as vertices (1) or indices (2): video memory, not the process's address space; each pool has one staging buffer of a chunk's bytes (usage STAGING, CPU read and write). renderer_cook::create_resource copies the pools to the resource manager (+881ACh vertices, +881A8h indices). resource_pools::initialize takes their bytes out of the texture pool's budget (0x11A54B: the texture pool is the video budget less the geometry pools, the screen targets and 2980000h).
- **A buffer of a pool** (PROVEN): untyped_buffer::untyped_buffer (0x3D10F0) puts a buffer that is neither dynamic nor staging into its kind's pool (hw_buffer_pool::allocate 0x3D43E0: each chunk's free ranges gathered, the best fit taken, the bytes copied in: the chunk copied to the staging buffer, mapped, memcpy, marked for renderer::sync_pools). Its range is {chunk, first, last}, first a multiple of its stride, inside one chunk; res_geometry::apply (0x3D1740) binds the chunk's buffer with the range's first byte as the offset (backend::set_vb 0x11B5E0, +8h). A chunk keeps its ranges in a buffer_vector of 1000h and pushes with no room test (allocate_range 0x3D3E43): a chunk's 4097th range is buffer_vector's assertion (int3 0x3D465D). The memory test's busiest chunk held 1310 (main) and 1227 (faces), most of them a character's small decal buffers.
- **A full pool** (PROVEN): allocate returns 0; untyped_buffer logs "No enough memory in vertices pool, size:%d, stride:%d, type:%d, is_dynamic:%d, staging:%d!, fragmented memory: %.2f of %2.f" (the bytes the pool's ranges hold, hw_buffer_pool::used_memory 0x3D43A0, of its chunks' bytes) and makes the buffer its own D3D11 buffer (CreateBuffer with the same usage and bind flags, its bytes the initial data; the resource manager counts them, +881A0h vertices, +881A4h indices); its range stays zeros, so it is bound at offset 0. The game draws it the same. It costs a D3D11 buffer and a driver allocation a buffer, and the log line, which walks every range of the pool. A CreateBuffer that fails is untyped_buffer's assertion (0x3D1671): the game ends.
- **Why faces fill it** (RUN): profile_skin_visual_cook makes a skin a combined model; skeleton_combined_model_cook::query_resources_by_data (0x128260) asks each part's `<model>.skinned_model/render/<part>/converted_model` as raw bytes (class 3) and the skin makes every part's mesh again from them (skeleton_mesh_gpu_skinning_*::load 0x1CD400..0x1CD9D0 -> resource_manager::create_buffer 0x3BF0E0). So a skin holds a copy of each part's vertices and indices, and two skins with the same torso hold it twice. A face is in the skin's name (patch 123): two players in the same gear with other faces are two skins. In the memory test (10 gear sets of 3 kits, each worn by two players with other faces) the pools held the same bytes in every run whatever kits the players chose: every kit's skin is made at the load, 30 on main and 60 with faces. The vertex pool held 70.7 MiB on main and 91.9 MiB with faces (indices 12.9 and 17.0 MiB): 25 MiB for 30 more skins, about 0.8 MiB a skin in some 16 buffers. The faces' own models are a few MiB of it (the whole faces@5 pack's meshes are 14.7 MiB, every face and every mask's model for it).
- **The patch** (`geometry_share`: `rust/patches/src/geometry_share.rs`, `vostok/memory.rs`; three lohooks): a pooled buffer's bytes are never written after allocate copies them in (its users bind the range and read it), so buffers with the same bytes, stride and pool can hold one range. A table of 2048 ranges of 8 KiB or more (the smaller are a character's many decals) under a lock (the game's threads make and give back buffers), each with its pool, stride, bytes' count, two SipHash-2-4 values of its bytes (128 bits) and how many buffers hold it:
  - `geometry_share.allocate` (0x3D43E0, allocate's start, `sub esp,10h` / `push ebx` / `mov ebx,[esp+18h]`, 8 bytes; exit `shared`, its `ret 14h` at 0x3D44FA): bytes a kept range holds get that range (written where allocate writes it, AL 1), the pool not asked;
  - `geometry_share.pooled` (0x3D1178, untyped_buffer's pooled path where both pools' calls join, `mov ecx,[esi]` / `mov eax,[ecx+0C00Ch]`, 8 bytes; EDI the buffer, EBP its frame): a range not kept is kept, held once (the table full: counted, not kept);
  - `geometry_share.deallocate` (0x3D4510, deallocate's start, `sub esp,14h` / `mov ecx,[eax+8]`, 6 bytes; exit `kept`, its bare `ret` at 0x3D455C; EAX the range, which untyped_buffer's release 0x3D1680 gives back when the buffer's references reach 0, deallocate's only callers 0x3D16A2 and 0x3D16BA): a range another buffer holds stays in its chunk; the last holder's goes back to the pool and out of the table.
- The pools keep the game's sizes. The memory profile (patch 127) tells both pools and the sharing in each snapshot (`memory-profile.md`).
- **What it costs:** the table, 96 KiB of the arena (`patches.state`); no other address space, no video memory. A buffer of 8 KiB or more is hashed when it is made (allocate copies the same bytes).
- **What changes:** where the geometry is, not what is drawn. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_geometry_share_026g.py` (Unicorn): the three sites over a pool of one chunk in the build and the original (the same bytes get the kept range, the chunk untouched; other bytes and a small buffer the game's allocate; a range kept while another buffer holds it, the last one taken out of the chunk by the game's deallocate; the original asks its chunks each time). `cargo test` of the crate (the table, the hash).
- **Run in a game** (2026-11-20, Wine and DXVK, the faces memory test: one headless client and 19 server bots on map 61, 10 gear sets of 3 kits each worn by two players with other faces, decals; the exe of main 10e6f3319 and of this branch, both with the pools' lines of the memory profile; the faces@4 data): three runs of main and of the branch, one of each of the others, the same figures in each to the byte:

  | | main | main, patch 164 | faces, no sharing (the pool grown to 30 chunks to see the need) | faces, patch 164 |
  |---|---|---|---|---|
  | skins made at the load (every kit's) | 30 | 30 | 60 | 60 |
  | vertex pool, the world in / 8 min later | 70.2 / 70.7 MiB | 58.0 / 58.5 MiB | 91.4 / 91.9 MiB | 62.6 / 63.1 MiB |
  | index pool | 12.9 MiB | 10.6 MiB | 17.0 MiB | 11.2 MiB |
  | buffers sharing a range | - | 286 in 1422 ranges, 14.4 MiB not copied | - | 652 in 1530 ranges, 34.7 MiB not copied; the table never full |
  | "No enough memory" lines | 0 | 0 | 0 (the stock pool: 1203-1368, `private/faces-memory-test/`) | 0 |
  | address space free, the world in | 1077-1082 MiB | 1095 MiB | 1061 MiB | 1081-1083 MiB |
  | managed arena (512 MiB), sampled every 5 s through two loads under 32 busy loops | 504.0, 503.7 MiB at most | | | 491.0, 504.4 MiB at most |

  The busiest chunk held 1248-1490 ranges in every build (4096 stop the game): a character's decals, under the patch's 8 KiB. The faces' own cost with the patch is 4.5 MiB of vertices and 0.6 MiB of indices. The managed arena is near full during every load, main's too: the faces memory test's crash at 511.4 of 512 MiB (`10 sec passed and no deallocation in managed arena`, a 4-minute load on a busy machine) is that arena not given back in time, not a cost of the faces.



### 3.89 A part of a tick moves a body at rest (written 2026-11-20, README patch 166, the next release's revision; the rules: `fall_damage.md` "A part of a tick moves a body at rest") — PROVEN in the code and in a match's recording, updateAction and player_step run with Unicorn on open ground; not run in a game

Players stood still with their keys held through bursts of fire, in every game alike, with no frame stalled and no input late (the owner, 2026-11-20, a 16-player match of revision 68).

- **The cause** (PROVEN, stock). `game_world_core::tick_events` (0x2D21E0) ends each step of the world at the next 50 ms boundary or at the next input's time (section 3.56), and each step ticks the physics, whose `updateActions` (0x9B810) calls `bullet_character_controller::updateAction` (0x7B730; ECX the controller, [esp+8] the step's dt, `ret 8`) once with the step's dt. updateAction: `ucomiss xmm0,[esi+2C704h]` (0x7B760: dt against the tick, 0.05) and `jnp 0x7B7A9` (0x7B76B) to `player_step` (0x7BDA0) when they are the same; for any other dt it compares the position (+0B0h) with `m_last_pos` (+50h) on the three axes (0x7B76D..0x7B7A7) and goes to `player_step` only when they differ, else straight to 0x7B7BA, which zeroes +20h..+3Ch (the desired walk vector, `bt_character_controller::set_desired_walk_vector` 0x356B00, and the air control vector, 0x356B90) as after every step. `player_step` writes `m_last_pos` := the position at its start (0x7BE7C), so the compare asks whether the body moved in its step before. In a tick stepped in parts a body at rest was therefore not stepped: its walk, strafe, jump, crouch and air control were dropped part after part, until a tick that was whole.
- **`player_step` for a part** (PROVEN). It splits off the up part of the walk asked for, takes |walk| / dt as the speed (under 3 m/s, 0xA7AB34, it probes with a walk of 3 m/s and scales the result back, 0x7C31F..0x7C360, 0x7C603..0x7C732), makes the tick's move (speed x +2C704h) through `step_up` (0x7C900), `step_forward` (0x7D590) and `step_down` (0x7E1B0) from the body's position, and sets the position to start + (end - start) x dt / 0.05 (0x7C13B the jump's, 0x7C603 the slow walk's, 0x7C734). Before any of it, at 0x7C1AE, `can_skeep_player_step` (0x7C7E0, EDX the controller) returns it at once when the walk vector's square is under 1e-5 (0x9CBA48), the velocity (+2C770h) is zero, no slide is needed (0x7BC20, 0x7BD10), +205h is clear, +203h equals +200h and the push (+2C730h..+2C73Ch) is zero. The walk asked for is a displacement of the step's own time: `base_player::set_physics_controller_walk_vector` (0x2D9060) takes the player's target less its place and cuts it to speed x the step's ms x 0.001 (0x2D9121..0x2D91D4).
- **The patch** (`STEP_PARTS`, in place, one site): 0x7B76B `7B 3C` (`jnp 0x7B7A9`) becomes `EB 3C` (`jmp 0x7B7A9`): every step runs `player_step`. 0x7B76D..0x7B7A7 is no longer reached. No base relocation under the site; no branch lands inside it.
- **What changes:** a body at rest that is asked to move in a part of a tick moves by that part's share; its crouch and its jump start there too. Whole ticks, bodies already moving and bodies asked nothing are as before. A simulation change (`simulation_changes.tsv` `next` row).
- **Checked:** `check_step_parts_026g.py` (Unicorn; `tools/check step-parts`): updateAction from its entry to its `ret 8` with the game's `player_step`, `can_skeep_player_step`, `get_corrected_walk_vector`, `get_slide_acceleration` and `need_slide_on_supporting_surface` on a made-up controller on level ground (the three sweeps stubs for open ground: `step_forward` adds the move). Whole ticks bit for bit the original's (walking 3.74 m/s, sprinting 5.28, slow 1.4, strafing; 5 s each); from rest under one cut a tick, a burst's cuts, 50 cuts a second and 1 ms parts the original does not move at all and the build is at the sum of its parts' displacements to a float's rounding (under 0.5 mm in 5 s; 5 mm with 5000 parts of 1 ms), never ahead of whole ticks (a part under 3.2 mm is not made); a moving body bit for bit the original's; a body asked nothing not stepped, its memory unchanged; a body that stops stays, and starts again inside the cuts. **Not run:** the sweeps (stairs, walls, slopes, the jump, the landing), which are `player_step`'s as before; a game.


### 3.90 No white hit marker for a hit through a wall (written 2026-11-21, README patch 167, the next release's revision; the rules: `hit-marker-walls.md`) — PROVEN in the code, the three sites run with Unicorn in both exes on made-up bullets, players and a hud; not run in a game

The owner, 2026-11-21: "white hit crosses are not seen when shot through walls (except for leaves)", "red ones are still shown when killed", "Through a wall, kill shows exactly what 'Kill marker only' shows"; then: through glass, foliage and cloth they show (a wall is a material of armor above 0).

- **The white marker** (PROVEN). `player::generate_hit_event` (0x1F3C70, player's vtable slot +40h; hit_impl calls it at 0x2D9ED1 after the damage) runs base_player's (0x2D9F40), then, for a bullet hit only (its 6th argument, 0x1F3CAA), writes the shooter's `inflicted_damage_collector` (the shooter by its place, the 2nd argument, through the world's get_player; its player +0F534h): another victim resets it (0x1F3CF6), +8 adds the pain lost over pain's maximum, clamped to 0..1, +4 the time, +0 the victim's place (0x1F3D35..0x1F3D76). It is world state (player::serialize 0x1F3983, deserialize 0x1F3AA7) and ages out 500 ms after its last hit (`player::tick` 0x246F10). `player::st_draw` gives the drawn player's collector to `game_world_ui::draw_damage_collector` (0x238230, call at 0x247467), which, when the victim or the fraction differs from its copy (+34Ch, +354h), takes the copy and for a fraction not 0 invokes `root.crosshair_enemy_hit(fraction, 200, false)` (0x23838C). Its only caller.
- **The kill marker** (PROVEN). 0x23CF20, from the kill event (0x2337D9), invokes `crosshair_enemy_hit(1.0 [0xA2D818], 200, true)` (0x23D02D); the movie draws a kill call the same with All and Kill marker only (#2022). No hook in it.
- **What a bullet went through** (PROVEN). check_collision (0x32D4E0) casts the ray, takes the object's hit receiver (0x32D70D; 0 for the level and props), gives a back face of the level to process_back_face_piercing alone (0x32D72F), and otherwise the triangle's material to bullet +4Ch (0x32D87B) and calls try_pierce (0x32D960, EAX the receiver). A pierce is AL 1 (0x32D886, then `mov ebp,2`). The bullet keeps no list of them: +84h counts pierces and ricochets, +88h ricochets (section 3.55). try_pierce reads the material's armor at its +4Ch (0x32D980) and lets every bullet through armor 0 for nothing (k = 1, 0x32D99E; section 3.96): in the live game.materials glass, glass_car, foliage, cloth, plastic and paper; glass_hard has 0.10.
- **The patch** (Rust `hit_marker_walls`, three lohooks of `sites_026g.tsv`):
  - `bullet.pierced` 0x32D88A (`BD 02 00 00 00`, mov ebp,2; only the pierce's way reaches it): a bullet of ranged ammo (+40h, its +4Ch) through no receiver (ESI 0) and a material whose armor (+4Ch's +4Ch, f32; `ucomiss`'s 0: -0 too, not NaN) is not 0 is noted by its id (+4) and fire time (+5Ch), the last 128 kept;
  - `damage_collector.hit` 0x1F3D76 (`F3 0F 11 46 08`, the clamped fraction's store; both clamp ways land on it): the shooter's mark (indexed by the 2nd argument, the site's ESP+18h) is walled (the collector ESI, its victim and time) when the bullet (EBP) was noted and no clear hit of the shooter is pending its draw, else a pending clear hit;
  - `damage_collector.draw` 0x238272 (`F3 0F 10 46 08`, movss xmm0,[esi+8], after draw_damage_collector took its copy, before the 0 test; nothing branches into it): a walled mark of what the collector (ESI) shows exits `quiet` at 0x2383A4, the epilogue a 0 fraction goes to, past the invoke; a pending clear hit of that collector is drawn and no longer pending. The copy is taken as in the original, so the next change is seen alike (a clear hit on a victim after a hidden one on another, the same damage as before, is drawn).
- **What changes:** the white marker of a hit through a wall. The marks are this game's alone; the collector, the bullets and every world are as they were: nothing a match computes changes (no `simulation_changes.tsv` row, no world format change).
- **Checked:** `check_hit_marker_walls_026g.py` (Unicorn; `tools/check hit-marker-walls`): the pierce from 0x32D886, the hit from 0x1F3D50 to its `ret 1Ch`, the draw from 0x24745B with the game's own draw_damage_collector and a stand-in invoke, in both exes: the marker for a clear hit, a surface of armor 0 (and -0), a body, a gun-stock, one clear pellet of a step in either order, a clear hit not drawn before a walled one, a clear hit on a victim after a hidden one on another; none for a round through a wall (concrete 0.23, glass_hard 0.10) or only walled pellets; another shooter's collector its own; the registers kept the original's; 0x23CF20's and the draw's bytes but the hook's the original's. The hud's harness (`scripts/hud-options/check.sh`, HudHarness): with All, a kill after a hit's white bars draws what Kill marker only draws. The marks are not rolled back with the world (`hit-marker-walls.md`, limits).

### 3.91 The forward effects draw as 0.44a5's (written 2026-11-21, README patch 169, the next release's revision; content pack forward-effects) — PROVEN in the code, both compiles run with Unicorn in both exes on made-up materials; not run in a game

The owner, 2026-11-21, of the Londons' blowing sand drawn as a pale rectangle: "we do proper conversion completely". The written proposal before it was `london-forward-effects.md`; what follows replaces it.

- **What 0.44a5 does** (PROVEN; re-kit `v044a5`). Its forward_default compile (0x4BC960) reads three switches 0.26g's (0x1D8F40) has no string for, each into the shader configuration that compile_begin turns into the program's key: `use_ttransparency_dxt1`, only when `use_ttransparency` is on, into byte 0Dh bit 6 (0x4BCA2E..0x4BCA68); `apply_distortion_to_emissive_only` into 0Dh bit 0 (0x4BCBAC..0x4BCBE9); `use_uv_tiling`, unless `use_sequence`, into 0Dh bit 7 (0x4BCC42..0x4BCC80), and with that bit `constant_tile_uv = (emissive_map_tiling_u_factor, emissive_map_tiling_v_factor, transparency_map_tiling_u_factor, transparency_map_tiling_v_factor)`, 1.0 for each one missing (0x4BD577..0x4BD6BE; 0.26g sends a float2 of constant_tile_u/v at every compile). Its particle_lighting compile (0x4BEFA0) reads `use_ttransparency_dxt1` the same way (0x4BF05A..0x4BF09A). Its fill_shader_configuration_macros (0x7CC580) and 0.26g's (0x3C9B80) lay bytes 0Ch and 0Dh out alike: 0Dh bit 0 CONFIG_USE_FUZZINESS, bit 6 CONFIG_USE_OLTA, bit 7 CONFIG_USE_DISPLACEMENT (0x3C9F8D, 0x3CA025, 0x3CA00B). The forward family reuses those macros for its own meanings: 0.32a4's and 0.44a5's `forward_base.ps` mask lists them, and their programs differ by them. `use_uv_scrolling` (0Ch bit 6) is patch 28's (section 3.26), the same in 0.44a5. `use_angle_attenuation_falloff` (byte 2 bit 5, CONFIG_ANGLE_DEPENDANT_ALPHA_TEST) has no macro in 0.26g's key order at all: no material of either London turns it on; the converter lists any that does.
- **What 0.26g lacks** (PROVEN in data). Its `shaders/masks` has CONFIG_USE_DISPLACEMENT in `forward_base.ps`'s list already (every key of players' has it 0) but not CONFIG_USE_OLTA or CONFIG_USE_FUZZINESS, and `offscreen_particle_lighting.ps`'s lacks CONFIG_USE_OLTA: a bit the mask does not list does not reach the key. `vertex_base_z_shifted.vs` lists CONFIG_USE_DISPLACEMENT; the donors' programs with it 1 differ from 0 for the particles' vertex inputs (they pass the tiled coordinates).
- **The patch** (Rust `forward_effects`, three lohooks of `sites_026g.tsv`; the material read once a site, through vostok's `MaterialFields` over the compile's config tree, into typed values: `Transparency` constant, map or DXT1 map, `Uv` sequence, plain or tiled with its factors):
  - `forward.compile_begin` 0x1D910D (`0F 95 C1 57 C0 E1 06`, setne cl / push edi / shl cl,6, among the pushes for compile_begin at 0x1D9126; the pushes of the two family names carry base relocations, so no hook goes over them): the configuration (ESP+0, the compile's [esp+50h]) and the config tree (ESP+4) pushed, the configuration's bytes but 7 final; byte 0Dh's bits 6, 7 and 0 as 0.44a5's compile leaves them, the others the compile's;
  - `particle_lighting.compile_begin` 0x1DB34B (`8D 44 24 48 50 53`, lea eax,[esp+48h] / push eax / push ebx, before compile_begin at 0x1DB35B): the tree at ESP+0, the configuration the compile's local at ESP+48h; byte 0Dh bit 6;
  - `forward.tile_uv` 0x1D964D (`57 8D 4C 24 68`, push edi / lea ecx,[esp+68h], solid_color_specular's set_constant<float4> at 0x1D9652, before the block that sends constant_tile_uv at 0x1D9657): a tiled material's float4 by set_constant<float4> (0x1A8900, a new engine_026g.tsv row). A set_constant keeps a name's first value: it searches the compiler's binding vector (+61C1Ch) by the interned name (0x3C3DD0 compares +8) and adds a binding only when none has the name (0x1D97C0..0x1D97CB, 0x1A8988..0x1A8993). So the block's set_constant<float2> of constant_tile_uv after it adds nothing, and the float4 is the constant, as 0.44a5 sets it once; with the material's own constant_tile_u/v the same.
  compile_begin (0x1CD0B0) writes the configuration's bytes 3 and 6 only (0x1CD0CD, 0x1CD12E) and then copies it for begin_pass (0x1CD19A), so the bits reach the key; both compiles run twice (caching, then building) with the same inputs, and the patch sets the same bits both times (a constant only binds while building, 0x1A895D, in the game's setters as in ours).
- **probe_diffuse_mult** (PROVEN in the code). 0.44a5's particle lighting programs read it, a constant 0.26g's stage registers no host for: 0.44a5's stage_lights constructor (0x471010) registers it (0x471EC4, its handle at +0F4h), and accumulate_particle_lighting (0x47A6A0) sets it each pass to the batch's probe's diffuse multiplier (+2C8h) times the render environment's `environment_probes_diffuse_intensity_multiplier` (+3A8h), 0 without a probe (0x47BF20..0x47BF36, 0x47BF8C), right before ambient_light_particle_multiplier. 0.26g holds both factors (the probe's at +328h, the scene view's at +290h: its deferred probe pass 0x181527 and its own particle pass 0x19770D multiply them for probe_parameters1.x) and binds the rest of the probe already (t_probe_cubemap_diffuse, probe_parameters0..3); its particle family has GLOBAL_PARTICLE_QUALITY in its keys, 0.44a5's has not, so 0.44a5's one program serves every quality there. Two more lohooks:
  - `stage_lights.constructed` 0x19015D (`B8 10 00 00 00`, after the constructor's last registration, m_shadow3's; EBX the stage): the host is registered as the constructor registers its own (shared_string::create 0xE0B50, the holder's assign 0x11170, register_constant_host 0x3C8BC0 with the backend [2260490h], the holder let go and destroyed at a count of 0); the backend returns the host already made for a name, so a second stage_lights gets the same;
  - `stage_lights.particle_probe` 0x19834B (`8B 4E 04 8B 81 70 41 00 00`, where the pass's two ways meet after the probe's constants; ESI the stage, EBX the backend, [EBP-24h] the batch's probe or 0): set_ps_constant (0x132A90) of {value, 0, 0, 0}; it writes only while the host is in the bound program.
- **The programs** (content pack `forward-effects`, resource-porter `build-shader-macro-pack`, its manifest `ports/forward-effects-026g.json`): `config_append` of CONFIG_USE_OLTA and CONFIG_USE_FUZZINESS to `shaders/masks`' `forward_base.ps`, and of CONFIG_USE_OLTA to `offscreen_particle_lighting.ps`; every program of players' two families under its wider key (the new macros 0); and every program of 0.44a5's three families (`forward_base.ps`, `offscreen_particle_lighting.ps`, `vertex_base_z_shifted.vs`) players then lack, at its 0.26g key, where 0.26g feeds it (the g-buffer programs' gate: each constant it reads one players' programs read, no longer than they are filled, `constant_tile_uv` 16 bytes now). 0.32a4's programs of a key 0.44a5 has too must be the same bytes, or the build stops.
- **The materials** (resource-porter `near_build`, `ports/near-build/client-fields-026g.tsv`): a ported material keeps the fields this patch and patch 28 read (before, only the fields 0.26g's stock materials have: the converter dropped `use_uv_scrolling` and the transparency's scroll directions too), and its other switches are judged without them.
- **What changes:** the forward and particle lighting compiles of a material with one of the three fields. No material players have sets any of them (the live db's 5707 materials, stock and patches to 68), so their effects compile as before. Rendering only: nothing a match computes or a world holds changes (no `simulation_changes.tsv` row, no world format change).
- **Checked:** `check_forward_effects_026g.py` (Unicorn; `tools/check forward-effects`): both compiles from their first instruction to their `ret 0Ch` in the original and the build, on materials as the loader makes them, with patch 28's check's stubs: the original's calls but for byte 0Dh at compile_begin and, for a tiled material, the float4 right before solid_color_specular's (the game's float2 still called after it); dxt1 without a transparency map, tiling with a sequence and particle_lighting's tiling change nothing; the callee-saved registers kept. The game's own set_constant<float4> and <float2> run on a made-up compiler with its binding search as it is: a bound name adds no binding, a new one does. stage_lights' constructor from 0x19015D and the particle pass from 0x19834B, the registration's and set_ps_constant stubbed: one host named probe_diffuse_mult, the holder let go, the value 1.5 x 0.8 with a probe, 0 without, nothing before the constructor; the registers after both spans the original's.
### 3.92 The aimed view is aligned to the gun's idle pose (written 2026-11-20, README patch 172, the next release's revision; the rules: `aim-pose.md`) — PROVEN in the code (0.26g and 0.45a6), the site run through the game's own calculate_aim_alignment with Unicorn in both exes; not run in a game

The owner, 2026-11-18 and 2026-11-20: how guns behave on a shot in scopes, as 0.45a6 shows it.

- **The lock** (PROVEN). `process_hands_ik` (0x2959D0; the held item's controller, vtables 0xA04C34/0xA0B3C4 slot +20h, called by `update_bones_matrices` 0x2FF76C in mt_draw's bone pass under the console bool `ik_on_hands` 0xA70EC4) in the first person, with the held weapon's aim progress (+5FCh) above 0, overwrites the user's `Weapon` bone with `calculate_aim_alignment`'s matrix (0x295AAD..0x295AFA; blended by the progress through 0xEF780 below 1), then runs the hand IK. `calculate_aim_alignment` (0x244D40: EAX the weapon, ECX the gun's bones, ESI out, the Item bone on the stack, `ret 4`; this one caller) is inverse(aim offset [+6A0h] x rotY(pi) x the aim locator [+7A8h] x its bone) x Item: `calculate_locator` (0x244D66) with the identity for the world and the bones of this frame. So the camera follows the locator's bone through every clip; the gun moves under it only by what its other bones do against that one.
- **0.45a6** (PROVEN; `tools/re-kit/v045a6`). The same lock (0x6E4D30 from 0x7585F0), but its alignment (0x6E5260) multiplies by a matrix kept at weapon+50E4h, read nowhere else and written only by 0x6E4EF0 (vtable +7Ch, called at the weapon's creation, 0x74FFAD): the aim locator's bone as the idle state's item clip poses it at time 0, on a mixer made on the stack (the identity for a locator on no bone). No blend below 1, no kick from the recoil state, no field-of-view term (0x669EA0).
- **The locator** (PROVEN). weapon+7A8h, 64h bytes (its place +20h, its bone +60h, FFFFh none): `load_weapon` fills it from the model's `aim` (0x243B16; the scope's locator copied when there is none, 0x243B28), the constructor writes its bone (0x243689), and `calculate_aim_alignment` reads it (0x244D5B). No other instruction names +7A8h..+80Bh; it is not serialized.
- **The idle pose, where the game has it** (PROVEN). The gun's bones come from its user's mixing tree (the player's animation player +750h, its tree +E100h: `update_bones_matrices` 0x2FF60F..0x2FF63E, the animated object the weapon itself, 0x2E2FA9). The tree's animations are records of B0h bytes (tree+10h, their count +20h), each with its node (+A8h) whose +30h is the object it poses (`bone_matrices_computer` 0x3B1956, 0x3B20C0). A weapon's state is its +330h, the state's id its +124h (the base constructor 0x31EB22): 3 for the three idle classes (0x30D412, 0x30F0C3, 0x30F923) and no other. The state slot is the weapon's fsm's (+320h; fsm::tick 0x38CA20 writes it, 0x38CAC9). Its writers: the fsm's tick from update_logic (0x2E0BE8) and weapon_core::initialize (0x2E2A88), both only inside `tick_active_object`, which only `select_animations` (0x2D9690) calls, and which then gives the tree the expression of the state it is left in (0x2D975D; `tick_animations` calls it before the player's tick and again after, 0x2D8F42, 0x2D9011); deactivate (0x2E2E1D: 0); on_player_death (0x2E33ED: the idle state, from base_player::tick 0x2DAA8D, whose tick_animations follows at 0x2DAADB); and a world's load (fsm::deserialize 0x38CCFE, with the tree's own deserialize_state 0x2DB7EE and no select_animations after: the two as the sending game had them). So the tree of an idle weapon holds its idle state's item clip (one handle of the expression 0x30FAC0 for the three idle classes; the recoil's lexemes are the user's, 0x2E1693); when it holds no other animation of that gun (a clip fading out is a second record, whatever its weight), that clip alone poses the gun. A loaded world is the one case where the game does not make this true itself.
- **The patch** (`rust/patches/src/aim_pose.rs`, `aim_pose.toml`; `vostok::aim::{AimedGun, AimLocator, IdleBones, Bone}`): one lohook, `hands_ik.aim_alignment` (0x295AA5, 8 bytes: `mov eax,[esp+1Ch]` / `lea esi,[esp+24h]`, replayed), reached only on the aimed first-person path. A locator on a bone, on a frame the idle clip alone poses the gun: its place becomes locator x that bone's matrix and its bone FFFFh. `calculate_aim_alignment` then gives the same matrix as before for that frame (the product it made itself), and from then on the idle pose's, whatever the bone does. Everything else passes through. Whether a gun is posed is its locator's own state (on a bone, or on none), which ends with the weapon. The patch keeps one thing (`KEPT`, a `Lock`: mt_draw runs on the game's thread or one task's): the gun it posed last, the bone and place its locator had and the place it wrote. On every later idle frame of that gun, its locator still the place written (a later weapon at that address has its model's), the pose is taken again and written when it differs: a pose from a world loaded off rest lasts until the next frame at rest.
- **Why not the clip at time 0, as 0.45a6:** that takes an animation player on the stack (its constructor, a lexeme, a target, the bones' computer), ten engine calls where the frame's own bones already hold the pose. They are the same while the idle item clips hold the aim's bone still: read in the live content (103 weapons, each idle clip sampled: 0.000 mm; the other idle clips of a pistol or a double-barrelled gun within 0.001 mm of the first; the fire clip's first frame within 0.03 mm).
- **What changes:** on a gun whose `aim` hangs on a bone its clips move (the ten ported guns on `offset`) the fire clip's kick is seen at full aim, in iron sights and scopes. Guns with `aim` on a still bone: the same picture. Nothing a match computes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_aim_pose_026g.py` (`tools/check aim-pose`): the site entered as the game reaches it, on a made-up weapon, user and tree, through the game's own calculate_aim_alignment, calculate_locator and matrix code, in both exes. The idle gun: the locator posed (locator x bone, FFFFh), the alignment the original's (2e-6). A kicked bone after it: the alignment the idle pose's; the original moves 21.6 mm with the kick. A pose taken with the bone kicked (a world that says idle off rest): posed again at rest on the next idle frame. The fire state, a second animation of the gun, none of the gun's, an empty tree, no tree, no user, a model's own locator on no bone on a weapon made where a posed one was: the locator untouched and the alignment the original's bit for bit. The registers at the return are the original's in every run. `cargo test -p patches aim_pose`.
- **Not tried:** a game on Windows. The blend below full aim (the same matrix goes in).

### 3.93 A part of a tick: its least walk and the speed read from it (written 2026-11-21, README patch 168, the next release's revision; the rules: `fall_damage.md` "A part of a tick: its least walk and the speed read from it") — PROVEN in the code, the two sites run with Unicorn in both exes, run in a game (the rig of revision 68)

Patch 166 runs every part of a tick (section 3.89). A part still differed from a whole tick in two places.

- **The least walk** (PROVEN). `can_skeep_player_step` (0x7C7E0, EDX the controller, called only by `player_step` at 0x7C1AE, EBP still `player_step`'s frame) squares the walk asked (+20h..+28h) into its local [esp+0Ch] (0x7C81D) and compares it with 1e-5 (0x9CBA48) at 0x7C830; under it, with the other conditions (section 3.89), the step is skipped (m_last_pos already set to the position, 0x7BE7C). A part's walk is its share of the tick's (`base_player::set_physics_controller_walk_vector` 0x2D9060: speed x the step's ms), so a part of 1 ms of a 3.1 m/s walk asks 3.1 mm and is skipped.
- **The measured speed** (PROVEN). `base_player::assign_physics_transform` (0x2D93A0; a tick delegate, `ret 0Ch`, its arguments the step's ms [ebp+8], its end time [ebp+0Ch] and the ends-tick byte [ebp+10h]) stores m_linear_horizontal_speed (+334h): the horizontal move x 1000 / ms into [esp+0Ch] (0x2D953D), then `fld dword [esp+0Ch]` / `fstp dword [ebx+334h]` (0x2D9541..0x2D954A). The byte: `atomic_tick` (0x2D1E20, EDI the step's end time from `tick_events` 0x2D22B9) sets `cl` to end % 50 == 0 (`sete` 0x2D1E32), stores it in its pushed dword (upper bytes left as they were) and passes it as the 4th argument of `tick_delegates` (0x2D1D20, `ret 10h`), which pushes it as every delegate's 3rd (0x2D1DF8..0x2D1E0B). Tick boundaries are multiples of 50: the world's base time +18FBCh is written only as 50 (0x2D00CD, 0x2D076A) and `tick_events` ends a tick at base + k x 50 (0x2D2264..0x2D2285). Readers of +334h found: `player_logic_stand_jump_state::initialize` (0x33705A, 0x3370BC: the jump's kind and its forward speed), `initialize_weight_for_on_site_animation` (0x337299: weight 1 - min(max(+308h, speed) / (+1B4h + 4 x kind), 0.99)) and `notify_actions_subscribers` (0x2D95CF, the anomalies' notice of a moving player).
- **The patch** (the Rust patch `tick_parts`, `rust/patches/src/tick_parts.rs`, two lohooks of `sites_026g.tsv`):
  - `controller.idle_walk` 0x7C823 (span 9: `mov eax,[esp+0Ch]` / `and eax,7FFFFFFFh`): for a part (0 < dt < the tick +2C704h; dt is `player_step`'s [ebp+8], reached through `can_skeep_player_step`'s saved EBP) the local becomes walk^2 / (dt / tick)^2, the walk a whole tick would be asked at the part's pace; a whole tick is left alone. The original instructions then run on the value.
  - `player.speed_measured` 0x2D9541 (span 10, the `fld` / `fstp`): skipped when the byte [ebp+10h] (low byte) is 0, so only the step that ends a tick writes the speed; the x87 stack as the original leaves it.
- **What changes:** every part of a walking body is made (a body creeping under 63 mm/s is at rest in a part as in a tick); a jump begun in a cut tick reads the speed the tick before ended with, as one begun in a whole tick does. Whole ticks bit for bit as before. A simulation change (`simulation_changes.tsv` `next` row).
- **Checked:** `check_step_parts_026g.py` (Unicorn; `tools/check step-parts`), extended: updateAction from its entry to its `ret 8` with the game's `player_step` and `can_skeep_player_step` (the hook's arena code run in place, `GetCurrentThreadId` stubbed); every part of a walking body made under one cut a tick, a burst's cuts, denser cuts still and 1 ms parts, each run at the sum of its parts' displacements and within 0.4 mm of whole ticks in 5 s (5 mm with 5000 parts of 1 ms: float rounding); a body creeping at 50 mm/s not stepped, whole or cut; at 80 mm/s every part of a burst made; the speed store from 0x2D9541 to 0x2D954B in 60 cases (speeds 0 to 5.28, three values before, the byte 0x01 / 0x00 with garbage upper bytes): the build writes when the low byte is set and keeps the value otherwise, EAX..EDI, ESP, the stack and the x87 top as the original's.
- **Run in a game** (2026-11-21, revision 68 with patch 166, with and without this patch, and the original; a scripted walker in one headless game, its every `player_step` traced, a world every tick, its ticks cut and uncut; figures in `fall_damage.md`): no step on the ground moved further than it was asked in any build (the fastest part 4.402 m/s, a whole tick 4.401); the jump after a short run-up flies at 3.157 m/s cut and uncut (3.476 with patch 166 alone under cuts, 3.457 the original); parts under the least walk not made: 98-262 a run with 166 alone, 0-4 with this patch (bodies at a wall). The world timings of a cut tick: a world is taken at a part's end, so speeds from two worlds' places jitter; the worlds' own speed field and the trace are the measure.
### 3.94 A bullet's armour penetration does not fall with distance (written 2026-11-21, README patch 173, the next release's revision) — PROVEN in the code, the site run through update_bullet_position with Unicorn in both exes; not run in a game

The owner, 2026-11-21: "make it so that penetration doesn't fall with distance". Damage keeps each weapon's own falloff.

- **The falloff** (PROVEN). A bullet carries its damage at +70h and its piercing at +74h, both used by try_pierce (0x32D960: a wall's k from +74h, then the receiver's hit reads both from the bullet) and so by `body_part_parameters::hit_by_type` (0x329FF0: D x (1 - clamp(A - P, 0, 1))). `update_bullet_position` (0x32EE90, every move, and check_collision's move to each hit point before try_pierce, 0x32D817) ends with u = clamp((speed - +7Ch) / (+78h - +7Ch), 0, 1) (the speeds at the weapon's two damage distances, `compute_damage_speed` 0x32C520 at birth); +70h = min(+70h, Dmin + (Dmax - Dmin) u) at 0x32F0E0, Dmax `weapon::damage` 0x2E1CF0 (bullet_damage +51Ch x k_damage ammo +8), Dmin `weapon::min_damage` 0x2E1C80 (x min_damage_amount +534h x k_min_damage_amount ammo +20h); and +74h = min(+74h, Pmin + (Pmax - Pmin) u) at 0x32F174, Pmax = bullet_pierce +520h x k_arp ammo +24h, Pmin = Pmax x +534h x ammo +20h (0x32F0E5..0x32F170; the weapon's melee data, ammo = weapon+53Ch, takes 1.0 for the weapon's values). So the floor and the distances are each weapon's and round's own (the weapon table's min_damage_amount 0.35 to 0.8, most 0.6; rounds' k_min_damage_amount 1 to 1.5), the same for damage and piercing.
- **Every write of +74h** (PROVEN, the whole exe's stores of it in the bullet's code): the constructor (0x32BB7B, Pmax), a record's load (0x32BCDE), try_pierce (0x32DAA1, x k of a wall, or through a body min_damage / damage), try_reflect (0x32E3C6, a ricochet: min(+74h, Pmin), with +70h = min(+70h, Dmin) at 0x32E36F) and update_bullet_position (0x32F174). Only the last depends on distance.
- **The patch** (`PIERCE_DISTANCE`, in place, one site): 0x32F174 `F3 0F 11 4F 74` (`movss [edi+74h],xmm1`) becomes the five-byte nop `0F 1F 44 00 00`. The computation before it is left (registers only; the epilogue follows). No branch lands inside the site; no base relocation under it.
- **What changes:** a bullet keeps its muzzle piercing at every distance, less what walls and ricochets take as before; its damage falls as before. Its piercing also decides which walls it gets through, so a far bullet goes through what a near one does. The world format is unchanged (+74h a number as before). A simulation change (`simulation_changes.tsv` `next` row). The damage calculator (`scripts/damage-calc/engine.js`, the site's copy) and the balance audit follow it.
- **Checked:** `check_pierce_distance_026g.py` (Unicorn; `tools/check pierce-distance`): update_bullet_position from its entry to its `ret 8` in a level's bounds (check_bullet_bounds_026g's world) with a made-up weapon and round, five weapon/round floors (0.6, 0.35, 0.8, 0.6 x 1.5, 0.5 x 1.2), speeds within, past and before the falloff, piercing from the muzzle and below the falloff: damage bit for bit the original's; piercing falls in the original as the formula above, and is unchanged in the build. **Not run:** a game.

### 3.95 The engine's log without the lines that tell nothing (written 2026-11-21, README patch 174, the next release's revision) — PROVEN in the code (every caller below read); not run in a game

The owner, 2026-11-21, after a local test whose console scrolled with repeats: "what about console having million garbage lines?", "and logs I think too?". The console draws the game's log file (section 3.85), so one change is both.

- **The writer** (PROVEN). Every engine line goes through `logging::log_message` (0x111ED0, cdecl varargs; section 3.81 has its helper): the site's ESP+1Ch the channel, +20h the level, +24h the format, +28h its first argument. Each caller first asks `has_passed_filters(channel, level)` (0x111860) while [0x1F1D60C] is set, builds the line's boost function on its own stack and frees it after the call, so a return at once from log_message's start leaves the caller as a written line does. Every caller below calls 0x111ED0 (read at each).
- **The engine's own filter** (PROVEN, not used): `has_passed_filters` passes when the channel's verbosity (the deepest node of the filter tree for `<channel>:`) is at least the level; verbosities 1 silent, 2 error, 3 warning, 4 info, 5 debug, 6 trace (0x111910, names 0xA7A924). `logging_initialize` pushes ("", info) or `-log_verbosity=`'s (0xE2FBE) and runs user.cfg's lines (0xE30C5); the console command `logging_rule <channel> <verbosity>` (kind 2, vtable 0x9E8F98, registered at 0xFDDC0, execute 0xFDE20) pushes one and is saved to user.cfg. A whole channel at a level: the lines below share theirs (game, render, render_pc_dx11, network_core, resources) with lines that matter, so the patch picks lines, not channels.
- **The lines** (the format's VA, its caller; `fields_026g.tsv`, `vostok::logging::image`): "Unknown Client status received. type = %d" 0x9FFBD0 (lobby_menu::on_client_status_received's default 0x21D87B, every 98 and 9B, lobby.md); "  %dx%d" 0xA25794 (0x3BA6CD, each display mode of each monitor); "atmosphere recalculated ( ... )" 0x9F4998 (0x1A43D3); "QOS_CONTROLLER ENABLED" 0xA2AAC0 (0x3F1E2E); "Console command [%s] not found for options_item [%d]" 0xA06370 (options_item_base::options_item_base, at 0x260F67; the dead stock options, patch 58's option above); "%s, new id = %u" 0x9EE3E4 (an error: check_loaded_baked_texture's good load, at 0x131E53, patch 70's cache hit); "cook of %s failed" 0x9E7FA4 (query_result_for_cook::finish_query_impl, at 0xF0DBD), its argument the query's log_string "'%s' [quid %d][class %d]" (0xF0620, 0x9E7F44): quiet only for `'' [quid N][class 107]`, the camouflage baker's nameless type query (the bake's table above: "cook of '' [quid n][class 107] failed").
- **The patch** (the Rust patch `quiet_log`, `rust/patches/src/quiet_log.rs`; `vostok/game_log.rs` reads the line): a lohook `logging.message` at 0x111ED0 (span 9: `push ebp` / `mov ebp,esp` / `sub esp,250h`), on any thread. A format the patch quiets exits to `quiet`, the function's `ret` (0x111F73) with the stack as at the site; anything else goes on into the replayed bytes.
- **Left as they were** (a fault fixed elsewhere, or a line that tells something): "old items dictionary format" and "Wrong map config" (content: `client-dictionary-1.json`), "unknown command [..]" at the start (content: `startup-config-1.json`; a command typed in the console still says it), "PlayBtn disabled reason is" (the lobby server sends no 0x9F in a match, social.md §4), "lag during polling" (the network thread polled 100 ms or more late, 0x110C62) and "eating time" (a frame over 2 s): a hitch's trace, rare in a normal match.
- **Scaleform's missing glyph** (2026-11-29, PROVEN in the code). scaleform_log_output (0x1C450, cdecl (unsigned char kind, const char *text): its own __FUNCSIG__ 0x9DBF98) is the log callback initialize_system stores at 0x1F1DA0C (0x2AE59C); the GFx log (0x2AE640) vsnprintfs the message into 1000h on its stack and calls it with 2 (message id & F0000h = 20000h, an error), 3 (30000h, a warning) or 1 (dropped). For 2 and 3 it copies the text into a buffer_string of 800h and writes it through log_message with channel "scaleform", format "%s" (0x9DBF90, shared with some forty other callers) and file ".\engine_scaleform_initialize.cpp" (0x9DBF60, only its two calls 0x1C56D, 0x1C65C): log_message's first argument (+28h) is that buffer's text. A text field's layout (0x61B800..) logs "Missing \"%s\" glyph '%c' (0x%x) in \"%s\".\nFont has %u glyphs, ranges %s.\nSearch log: \n%s" (0x8C65C8, at 0x61B99D) after a search for another font of the name, guarded by its document's +107h bit 10h (tested 0x61B832, set 0x61B9AA), which a new layout does not keep: a player's name over his head (player_icons.swf's PlayerNameRenderer, Open Sans of 449 glyphs before `flash/player_icons/glyphs.tsv`) moves and scales every frame and so logged the five lines every frame. The patch (`vostok/game_log.rs` `Line::MissingGlyph`, `quiet_log.rs`) writes a missing glyph's first line (font, letter, field) the first time and quiets it while its CRC-32 is among the last 256 written (a `Lock`: any thread logs). Built; **not run** in a game; the frame time the stock loop cost (the search, the ranges' text, the vsnprintf and the log's file and console line, each frame) not measured.
- **Checked:** read only; no Unicorn check. **Not run** in a game.

### 3.96 Every wall costs a bullet something (written 2026-11-21, README patch 175, the next release's revision) — PROVEN in the code, the site run through try_pierce with Unicorn in both exes; not run in a game

The owner, 2026-11-21, after patch 173 (section 3.94) kept a bullet's piercing at every range: strong rounds went through walls for nothing, and every wall should cost "a bit" more. Of the rules weighed (0.69's k = 1 - A/P among them) the softer one: k = 1 - (A/P)^2.

- **The rule** (PROVEN). try_pierce (0x32D960) takes A = the material's armor ([bullet+4Ch]+4Ch, 0x32D980) and P = the bullet's +74h (0x32D970), and k = 1 - (1 - t)^2, t = clamp((P - A) / A, 0, 1), 1 when A = 0 (0x32D99E..0x32D9CB); k is stored at [esp+78h] (0x32D9CF) and k <= 0 stops the bullet (0x32DA79, check_collision then tries try_reflect); else damage and P x k (0x32DA9C, 0x32DAA1) and the speed x k. So k = 1 from P = 2A on: live brick 0.20 and concrete 0.23 cost nothing to a round of P 0.46 or more.
- **The registers at 0x32D99E** (PROVEN): xmm0 = 1.0 ([0xA70884], read only), xmm1 = P, xmm2 = A, xmm3 = 0, AH = the flags of `ucomiss A, 0` (lahf, 0x32D988); `test ah,44h` / `jnp` takes A = 0 (ZF without PF). After the store xmm1 and xmm2 are not read before they are written (0x32DA8A, 0x32DAA6) or a call; xmm3 must stay 0 (0x32DA79 on the static-geometry path); try_pierce's one caller (check_collision 0x32D881) reads AL only.
- **The patch** (`PIERCE_WALLS`, in place, 49 bytes at 0x32D99E): `test ah,44h` / `jnp 0x32D9CF` (A = 0: the store with xmm0 = 1.0, so k = 1, also for P = 0, which would be 0/0) / `divss xmm2,xmm1` / `mulss xmm2,xmm2` / `subss xmm0,xmm2` and four 8-byte nops, the store at 0x32D9CF kept. P <= A gives k <= 0 (P = 0 gives -inf): stopped as before. The only branches into the range were its own (the whole `.text` read); no base relocation under it.
- **What changes:** every wall of armour above 0 takes a part of a bullet's damage, piercing and speed at any piercing: brick at P 0.3 / 0.46 / 0.84 keeps 56 / 81 / 94 % (before 75 / 100 / 100 %), concrete 41 / 75 / 93 % (before 52 / 100 / 100 %). Which walls a bullet gets through is unchanged (P > A), and a body (k = Dmin / D, 0x32DA5F) is untouched. The world format is unchanged. A simulation change (`simulation_changes.tsv` `next` row). The damage calculator (`scripts/damage-calc/engine.js`, the site's copy) and the weapon card's Pierces percent (`content_edit.py` `pierce_kept`, `pierce_line.md`) follow it.
- **Checked:** `check_pierce_walls_026g.py` (Unicorn; `tools/check pierce-walls`): try_pierce from its entry against static geometry, nine walls (A 0 to 20) by fourteen piercings (0 to 2): the original's k and the build's as the formulas in single precision, damage and piercing x k, the same bullets stopped. **Not run:** a game.

### 3.97 A capture run: the camera at a script's poses, each pose's picture, then the end (written 2026-11-21, README patch 176, the next release's revision; the rules: `capture.md`) — PROVEN in the code (apply_camera read; the camera's place and matrices resource-porter's camera hook's); RUN in a game (Fire Station from `-match_replay=` of `srp-map-sur`'s replay, headless)

- **The camera.** base_game_scene::apply_camera (0x23DDD0, `ret 4`, the scene its stack argument)
  has one caller, camera_director::apply (call at 0x2434F6), and copies the director in EDX: its
  +4h (16 floats, the camera's transform) to the scene's +0Ch (`rep movsd` at 0x23DDE8) and its
  +44h (the projection) to +4Ch (0x23DDF7), then hands both to the render (0x219D0, 0x21B50). Its
  first eight bytes (`sub esp,40h / push ebx / mov ebx,[esp+48h]`) are branch-free, nothing aims
  inside them: the lohook `camera.apply` (EDX `survarium::camera_director`, fields `view` and
  `projection`) writes both before the copy. The name and offsets are v0.10b's PDB's and source's,
  which resource-porter's camera hook (`tools/render-compare/camera_hook.c`, the same RVA 0x22DDD0
  and bytes) relied on for every earlier capture; re-kit rows added.
- **The run.** `game_world.after_move` (order 4) reads `SKHID_CAPTURE` at the first world tick
  (unset: the state `Off`, nothing more, ever) and the script once (a bad line: exit 2), and steps
  the run by the clock: waiting (pose 1's camera), settling (each pose's time), asked. The picture
  is taken at `render.flash_ui` (order 2; patch 152's handler order 1) with patch 152's back buffer
  read and PNG writer, then the run moves on; after the last, the game's thread calls ExitProcess
  at its next tick. The state is a `Lock` (the game's and the drawing threads both step it).
- **No replay crash at the start.** `vostok::packet_recovery::Connection` took any network client
  as a live one; in a replay it is a `replay_network_client` (0x5AB18 bytes), and its options
  holder's read (+1F1C48h) was past it at every frame (patches 97 and 125): a crash at a replay's
  start when the heap held anything there. A client of the replay's vtable now has no connection
  (`vostok::world::playback_of`, the one test of the class), and `NetworkClient::local_profile` and
  `Lobby::place_name`, which read the same holder, take the options through the client's own
  virtual (`engine_match_options`, vtable +34h, both kinds of client).

### 3.98 The ported Londons' deferred composition is 0.44a5's (written 2026-11-22, README patch 178, the next release's revision) — PROVEN in the code of both exes; not run in a game

The grass of both ported Londons was darker than their donors'. 0.44a5 and 0.32a4 light foliage
through in the deferred composition pass, which 0.26g's programs do not.

- **The term.** It is in the composition pass, not a foliage material. 0.44a5's
  stage_composition registers four constant hosts that 0.26g's (ctor 0x1A7280) does not:
  sun_dir_vs_normal_factor, translucency_power, direct_translucency_color and
  rain_shadow_diffuse_multiplier (0x48DF10: +54h, +58h, +5Ch, +78h). Its execute (0x48F2E0) sets
  them from the render environment: the colour times direct_translucency_intensity, w 1
  (0x48F883..0x48F8CB). Its programs' translucency branch (`t_parameters.z > 0.001`) is
  `min(pow(sat(N . normalize(lerp(L, N, sat(factor)))), power), 1)` x colour x light x shadow.
  0.26g's is max(N . L, 0) x light x shadow plus a view term. Every 0.26g program hard-codes the
  rain-sheltered diffuse factor 0.85 (`mad r0.x, r0.w, r0.x, l(0.85)`). 0.44a5's programs read
  rain_shadow_diffuse_multiplier instead, whose default is 0.85 (the loader's defaults 0x65EE60,
  +30Ch at 0x65F163). 0.32a4's 64 composition programs are 0.44a5's, code and resources byte for
  byte; the key masks of the three builds read the same five macros.
- **The programs.** Pack `composition-v044a` holds 0.44a5's 64 programs as the family
  `composition_v044a.ps` at 0.26g's keys (`scripts/london-composition/make_pack.py`; the donor's
  keys, so moved, are exactly players' 64), with that family's mask in `shaders/masks`. 0.44a5 binds
  the sun's shadow as `t_sun_shadow` from `$user$sun_shadow` (0x490788). 0.26g has only
  `$user$sun_shadow_and_scattering`, whose .x is the same shadow.
- **The twins.** The eight composition effects, effect_composition<a,b,c>::compile at
  0x1A9330..0x1AA590, are one code at the same offsets but for their configuration bytes. At each
  one's epilogue after `pop edi` (+298h, `composition_<abc>.compiled`) the first end goes back to
  the technique's start (+0Eh, which sets ESI 0 and its configuration). The twin compiled there is
  technique 1. Its begin_pass (+72h, `composition_<abc>.begin_pass`) names `composition_v044a` as
  the PS. Its t_sun_shadow_and_scattering block (+191h, `composition_<abc>.sun_shadow`) binds the
  same target as `t_sun_shadow` and skips the game's (exit `bound`, +1ACh). This is patch 130's
  machinery: a round per compiler, both compile passes, every map.
- **The map.** `project.insert` (order 3) takes a project whose root has `srp_composition_v044a`
  (edit list `composition-v044a-1.json`: the 20 London projects, each with its donor
  environment's first key frame) as the map, its scene and its four values. `project.removed` and
  `project.destroy` end it.
- **The draw.** stage_composition::execute picks one of its eight effects (0x1A85B0) and writes
  its technique 0 (0x1A85B4). On a frame drawing the map's scene (renderer context +416Ch), the
  site `composition.technique` writes 1 and exits to apply_pass (0x1A85BE). After the first
  set_ps_constant (`composition.constants`, 0x1A85D6, EDI the backend), the four are set into the
  hosts `composition.constructed` registered (0x1A77B7).
- **The lobby and the post-process effects.** The lobby's scene is not the map's, so it keeps
  0.26g's programs, during a match too: the lobby's projects stay loaded. The four values are
  the map's, held while it is loaded, not blended per key frame (the owner, 2026-11-21: the
  simpler route). In the donors nothing else sets them: London's only environment is the map's
  own, and 0.26g's post-process effects (players' data) have no such keys. So an effect that
  changes the lighting (a flash, a death screen) blends the rest of the environment as before and
  leaves the translucency as the map has it. In 0.44a5 such an effect, having no value for these
  four, would leave them as the map's environment set them too (each key frame's setting is a
  present flag and a value, 0x65FF52 and the rest; the presenter's blend of them was not read).
- **Not done.** Not run in a game: no headless load of a ported London with the patch yet. Not
  checked with Unicorn.

### 3.99 A streamed texture whose size has no free slot gets one (written 2026-11-22, README patch 182, revision 69; the slot made 2026-11-29, the next release's revision) — PROVEN in the code; RUN in a game (the live replay, below)

The owner, 2026-11-22: some textures stay blurred ("мыльные") and never sharpen, on any map, now
and then; London (v0.32) day_8 at -4.96 14.06 -19.69: the overhead concrete's underside a flat grey.

- **The pools are a fixed table.** resource_pools (0x11B090, logged by 0x11A5C0's ".\resource_pools.cpp"
  lines) makes one texture_pool for each key {width, height, array 1, format, mips, usage 0} of a
  table in its code (0x11B3D0 per row, each size halved down to 4): BC1 (46h) and BC3 (4Ch), square,
  2:1, 1:2, 4:1 and 1:4; at quality offset 0, 60 slots of 2048x2048 BC1, 30 of BC3, 120 of
  1024x1024, 128 of 512x512, 512 of each smaller. The "streamable texture pool size" line is their
  sum (0x3D33E0): the slot counts do not follow the video memory; the quality offset (+88190h,
  0 on 1 GB and more) only halves every size.
- **A request needs a free slot of exactly its size.** The async worker (update_wanted_mips
  0x1C2120) makes a potential_request (64h bytes: resident and wanted mips and sizes) for every
  streamable texture each batch, the wanted mips the most any instance's screen size asks
  (0x1C8640; the window's height counts: 2560x1440 asks more than 1920x1080), sorted by
  calc_priority (0x1C8A10). process_streaming (0x154020) gives each request whose mips change the
  first slot of its key that is neither occupied (+18h) nor reserved (+19h) and reserves it
  (0x1543C0, r_lazy_streaming off: its byte 0x1F1D990 has no writer but the console); the load
  then takes that reserved slot (0x3D3220) and frees the old one (0x3D3550). With no such slot
  (0x15433E) the request is cancelled (potential_request::cancel_request 0x1C89C0: wanted =
  resident), after a look for another request leaving that size which, with lazy streaming off,
  changes nothing. There is no step down to a size that has room: a texture loaded at its small
  mips that wants 2048x2048 while 60 others hold those slots keeps its small mips until one of
  them leaves, however near the camera it is. A load can make a slot (0x3D3010, when a creation
  finds none), but no request reaches one: the big sizes never grow past the table.
- **What fills them.** Every texture drawn near enough asks its full size: the map's (ported maps
  bring many 1024 and 2048 textures: London v0.32's pack 124 of 1024x1024 BC1, 30 of 2048x2048),
  the first-person weapon, and each player's baked camouflage, 2048x2048 for every part (the
  owner's `streamed_textures` holds 327 BC1 and 77 BC3 of 2048x2048: about six BC1 2048 slots a
  dressed player).
- **Ruled out.** A failed load does not hold the streaming: on_texture_loaded (0x154C30) queues a
  ready entry with no data, and process_ready_streaming_textures (0x154A00) drops the request
  either way (0.10b's on_texture_loaded did not). The ported textures have whole mip chains (all
  1933 of london-v032-1 and london-v042-1 checked). The "out of pool" lines are textures of a key
  the table lacks (8:1, B8G8R8A8, one mip), made whole at their load.
- **Who holds the slots** (2026-11-29; the owner, of live revision 75: "sometimes on certain
  maps textures don't load completely, often happens on cologne", "and only some textures"). Some
  sizes have few slots: the 2:1 rows are 20, 30, 10, 64, 128 of BC1 from 2048x1024 down (512x256
  BC1: 10), 20, 40, 32, 64, 128 of BC3; the 1:2 rows 5, 10, 16, 32, 64. A live Cologne match
  (4424, Team Deathmatch, 16 players, replayed headless at 2560x1440 with the owner's settings,
  revision 75's exe and `SKHID_TEXTURE_STREAMING_LOG=on`) fills two: 512x256 BC1 with the scene's
  own players' hands, helmets, torsos and boots (10 of 10, none baked, none foreign), and 2048x2048
  BC3 with Cologne's own textures (30 of 30: 26 occupied, 4 reserved). Following the replay's
  camera for 7 minutes, 23 textures (`scavengers_02_boot`, `renesanse_tank_hand`,
  `edge_assault_05_helmet`, ... each with its `_fmap`, `_smap`) wanted 512x256 and kept 256x128,
  with no size between to step down to; at eight fixed places, `level/level_08/2_floor_wall_nmap`
  wanted 2048x2048 and stepped down to 1024x1024. Which and how many depends on the players'
  kits and where the camera goes: "sometimes", "some textures". Those runs had patch 70's bake
  folder full (0 baked occupants in every line). With it empty, as after a release that changes
  what a bake reads, the camouflage the game bakes holds big slots at full size outside the
  streaming: at the end of the same 7 minutes on main (#2829, #2830 in), 2048x2048 BC1 77 slots
  (39 baked, 38 the scene's), 1024x1024 BC1 120 (43 baked), 2048x2048 BC3 30 (10 baked), and 214
  textures were kept below the size they wanted, Cologne's own among them
  (`level/level_08/1_floor_wall` wanting 2048x2048 from 64x64, `ship_pleasure01` 1024x1024).
- **The patch** (`texture_pool`, Rust, the lohook `streaming.no_slot` at 0x15433E;
  `vostok::texture_pool`). At a request with no free slot of its size it makes one, as a load
  does: add_texture (engine_026g.tsv `engine_texture_pool_add`: EAX the pool's key, pool+4Ch;
  then the pool, occupied 0, a texture made; `ret 0Ch`) pushes a free slot with its texture, the
  patch reserves it as the game reserves one (+19h), and the request goes on at the size it
  wants (exit `next`, 0x1543C4); the load takes that reserved slot (0x3D3220). add_texture has
  no soft failure: a CreateTexture2D that fails asserts (0x3D30D8) and then AddRefs the texture
  it did not get (0x3D30F2), and its push past the slots' room (a buffer_vector of 1024 inside
  the pool, +64h/+68h/+6Ch; the pool is 7070h bytes, 0x3D3362) asserts (0x3D35C2). So a slot is
  made only when all of these hold: the engine made its table at full size (the quality offset,
  resource_manager+88190h, is 0: the video memory held the table and its 60 MB of
  non-streamable textures, allocate_texture_pool 0x11A5C0); the pool's room has a slot; the
  slots made so far and this one stay within 256 MiB of video memory for the game's life
  (`GROWN_BUDGET`; each slot its blocks of every mip, BC1 8 bytes a 4x4 block, BC3 16; they stay
  in their pools for any texture of their size, as the table's do, and are never let go); and
  the render device makes a texture of add_texture's desc (0x3D3029..0x3D307D) right then, let
  go at once, so that add_texture's own, just after on the same thread, takes that memory.
  Otherwise it takes, largest first, the first smaller size above what the texture has whose
  pool has a free slot (the slot reserved, the request's mips and size made that size), and the
  next batch asks the full size again. A request with no such size, or for fewer mips, goes on
  as stock.
- **`SKHID_TEXTURE_STREAMING_LOG=on`** (read once): each such request in `srp_patches.log`, once a
  texture while what it wants and gets stays the same: `texture_pool: <path> wants WxH/mips
  (format) from WxH/mips: its pool N slots, N reserved, occupied by N of the scene's, N baked and
  N other textures it does not stream; grows it (N MB grown)` (or `takes WxH/mips`, `stays`).
- **Measured** (the same match and settings). Bake folder full, revision 75's exe against the
  first version of the fix: following the camera 7 minutes, 23 textures kept below the size they
  wanted against none (9 slots made, under 1 MB); at the eight places, 1 (the floor's normal
  map) against none (11 slots, 6 MB). Bake folder emptied before each run, main against the fix
  (both with #2829 and #2830), 7 minutes: 214 textures kept below their size against none (129
  slots made, 204 MB of video memory); with a 32 MiB budget, 192 (21 slots). The address space
  below 4 GiB (`/proc/<pid>/maps`, Wine and DXVK, 30 s in and at the end): main 1317 -> 1293 MiB
  free, the fix 1326 -> 1269 MiB, the largest free block 853 MiB in all four; two runs of the
  same exe differ by tens of MiB. Several matches in one game: not run (the replay rig plays one
  match a game); the slots made stay within the budget across them. The pictures at the eight
  places (`private/renders/cologne-textures`, bake folder full) show no difference the eye finds.
- Textures only: nothing a match computes changes.

### 3.100 The g-buffer's parallax constants are 0.44a5's (written 2026-11-22, README patch 183, the next release's revision) — PROVEN in the code of 0.26g, 0.44a5 and 0.32a4

London kept-switch-set packs crash at load when a kept material selects a donor g-buffer program the
porter could not ship. Of 0.44a5's g-buffer programs players lack, 118 read `parallax_uv_scale_factors`
and/or `parallax_uv_scrolling_factors`, which no 0.26g program reads and 0.26g never sets: for London,
the shading-quality-3 programs of `flora_2/saksaul_tile_blend_vc` and `flora_2/l9_anom_tile_top_vc`
(GLOBAL_SHADING_QUALITY 3 is every r_shading_quality but 0: renderer-026g.md).

- **What 0.44a5 does** (PROVEN; re-kit `v044a5` 0x4C1F20). Its g-buffer material compile
  (effect_gstage_default_materials::compile, the one reference of `gbuffer_pass` and of `t_height_map`)
  has a parallax block (configuration [esp+3Ah] bit 80h, 0x4C4371): constant_parallax_scale, the
  t_height_map texture (0x4C440F), then `parallax_uv_scrolling_factors` = (parallax_u_scrolling_speed,
  parallax_v_scrolling_speed), 0 for each missing (0x4C4414..0x4C44D9), and `parallax_uv_scale_factors`
  = (parallax_u_scale, parallax_v_scale), 1.0 for each missing (0x4C44DE..0x4C45A3), each value a float
  or an integer made a float, by set_constant<float2> (0x4BEC60). 0.32a4's compile has the same block
  with the same defaults (0x80BB87..0x80BD16).
- **What 0.26g has** (PROVEN). effect_gstage_default_materials::compile (0x1DDD50) is the only reference
  of `gbuffer_pass` (0x1DE6DE) and `t_height_map` (0x1DFFA2): no sibling compile sets parallax. Its
  parallax block (configuration [esp+1Ah] bit 40h, from use_parallax at 0x1DDEA9..0x1DDF01, tested at
  0x1DFF18) sets constant_parallax_scale when the material has it (0x1DFF23..0x1DFF6A) and t_height_map
  (0x1DFFA7), and nothing else; the gbuffer_emissive_pass technique begins after it (0x1E0C68), as in
  0.44a5 (0x4C5450). No string of 0.26g names the two constants or the four fields.
- **The patch** (Rust `parallax_uv`, one lohook of `sites_026g.tsv`; `vostok::effect_compile::GstageParallax`):
  `gstage.parallax` 0x1DFF85 (`D9 44 24 3C 8B 54 24 2C`, fld dword [esp+3Ch] / mov edx,[esp+2Ch], replayed;
  no address under them, no branch into them, reached only inside the parallax block after
  texture_bump's lookup): the material (EBX, the compile's config tree) read once into its two pairs,
  sent by the game's set_constant<float2> (0x1D9740, a new engine_026g.tsv row; ECX the value, the
  compiler [EBP+8], the name; `ret 8`). It binds only while building (+61F4Ch 0) and only a name not
  bound yet, as for patch 169's constant_tile_uv; the compile runs twice (caching, building) with the
  same inputs. As in 0.44a5, every material with parallax gets them, the defaults when it lacks a field.
- **What changes:** the g-buffer pass of a parallax material binds two more constants. The pass's
  end (0x3DA450, building only) applies its bindings to the bound programs (0x3D7F40, which skips a
  name a program lacks) and empties the vector; no program players have reads either name (the
  porter's family reads of the live db), so their draws are as before. The vector holds 32 bindings
  a pass (0x280 bytes of 14h, 0x3D95AB..0x3D95C2; push_back 0x3C1110 asserts past it): the pass's
  setters name 34 constants with every feature on, 9 always, so a parallax material now has two
  fewer to spare.
- **Not done: constant_parallax_scale's default.** 0.44a5 sets it to 1.0 when the material lacks it
  (0x4C43BA); 0.26g sets it only when present (0x1DFF2A). Setting the default would change players'
  parallax materials without the field; both London materials have it (1). Rendering only: nothing a match computes or a world holds changes (no `simulation_changes.tsv`
  row, no world format change).
- **The content** (resource-porter): a ported material keeps the four fields
  (`ports/near-build/client-fields-026g.tsv`), and the London manifests' `shader_keys.filled` tells the
  program supplier that patch 183 fills both constants (8 bytes each) for `gbuffer_pass.ps`, so the
  donor's parallax programs ship.

### 3.101 The use prompt after a use (written 2026-11-22, README patch 195, the next release's revision) — PROVEN in the code; the stuck bar seen live, its trigger not

A player (arto4221, Blackout, match 0x3e5cc7f9, 2026-11-22) was killed while taking an artefact from
a container and played on after his respawn with the use's "Прогрес:" bar under the crosshair, almost
empty. The same widget serves every use in every mode (an artefact container, an ammo stash, a
battery's take and put), so the cause is not Blackout's; Blackout only keeps that widget on screen.

- **The widget** is the hud's `contextInfo`, set by `root.set_context(text, value, time)` (a value
  of 0 shows the text alone, any other the text over a bar at that value; `HUD.refresh_context`).
  Nothing hides it: the game only sets it again.
- **Who sets it** (PROVEN): `player::st_draw` (0x246F50), each frame, for the drawn player of the
  local place. While the player's use user holds an object (`usable_object_user_data` at player
  +130h, its object +4: player +134h), it calls `set_using_progress_message` (0x23A430) with the use's
  progress (+24h: player +154h), which calls `root.set_context("st_using_progress_message",
  progress x 100, 500)` unless the progress is 0. Otherwise it calls `set_using_info_message`
  (0x23A560) with the text key `use_info` gives for what is in reach (a container's
  `st_use_artefact_container` 0xA16BCC, or 0x9DB708 "" for nothing usable, a locked or empty
  container, or a dead player, whose use scan finds nothing). That one calls `root.set_context(text,
  0, 1000)` **only when the key differs from the one it gave last** (ui +334h, 0x23A570..0x23A584);
  the progress neither reads nor writes that key.
- **The simulation ends a use** (PROVEN): `use_execute` returning false (the use key released, the
  object no longer the one in view) makes the player's tick call the object's `use_finalize`
  (vtable +40h, 0x2F85B0: object 0, progress 0, unlinked; 0x2D86D4), and the client's death calls it
  too (`player::on_player_death` 0x1F28F6..0x1F290C). In the live match the world shows it: Арто's
  use record (start 826.85 s, progress 0.553 at 829.9 s) is gone at 834.9 s. Nothing of the use is
  left: no lock on the container, no use key held (the death clears the input, +330h).
- **So the bar stays** whenever the use ends while the prompt's key is the one it gave before the
  use: the key does not change, nothing calls `set_context`, and the last progress stays drawn
  until another key comes. The key before the use is usually the take prompt, which a death (a dead
  player's "") replaces; it is "" when no frame drew the take prompt before the use began (the use
  started in the tick the container became usable, or the frame's view and the tick's differ at the
  reach's edge), and then a death, or a finished use with nothing usable left in view, leaves the bar.
  Which of these Арто met the worlds (every 5 s) cannot show.
- **The fix** (patch 195, `use_prompt.rs`, `vostok/use_prompt.rs`): a lohook at
  `set_using_progress_message`'s start (`use_prompt.progress`, 0x23A430) writes 0 to the ui's key
  (+334h), as `initialize_match` leaves it (0x234ACC). Every frame a use shows its progress, the key
  is forgotten, so the first prompt after the use is given again whatever its text, and it replaces
  the bar. Only the hud: nothing a match computes or a world holds changes.
- **Checked:** `check_use_prompt_026g.py` (Unicorn, `tools/check use-prompt`): the two functions run
  as st_draw calls them in both exes; the original keeps the bar after a use that ends with the
  prompt's key unchanged, the build gives the prompt again; the other sequences as the original.

### 3.105 A key per item type uses it (written 2026-11-15, README patch 149, the next release's revision; the rules: `item-hotkeys.md`) — PROVEN in the code, the binder's functions and the input builder run with Unicorn in both exes; not run in a game

The owner, 2026-11-15: keys for a specific artefact type or medkit; then traps, grenades (a key per grenade type) and oxygen tanks. Fourteen actions, unbound, one Controls row each; a key is the quick-use key of the first quick slot holding its item. Then (the same day) Next artifact and Next medkit: the first item of the group a press would use now.

- **The action table** (PROVEN; "Why no new action" in 3.54). 60 rows of 14h bytes at 0xA74AF0 `{name, id, kinds, toggle, default key's name}`, the key names' table (88h-byte rows) right after it at 0xA74FA0. Its address is read by four functions of the binder only (every immediate in 0xA74AF0..0xA74FA4 of the image: the other 0xA74FA0 references, 0x201D4D, 0x207910, 0x207BF0, 0x207C30, are the key names'): the construction (0x207540: `mov eax,table` 0x20755B, `cmp eax,0xA74FA0` 0x20756C: each row's address into the binding of its id), set_default_controls (0x2078A0: `[ebx+table+10h]`, `[ebx+table]`, `cmp ebx,4B0h`), id_to_action_name (0x2079D0: `[eax+table+4]`, `cmp eax,4B0h`, `[eax*4+table]`), action_name_to_ptr (0x207AD0: `[esi+table]`, `cmp esi,4B0h`, `lea [eax*4+table]`). The rows' names are read from the table only. Everything else reads a row through its binding's description pointer (+4 id, +8 kinds, +0Ch toggle). `actions` (`item_hotkeys_026g.asm`, block item_hotkeys.data) is the 60 rows (the rows other patches change are changed here, their writes into the game's rows gone: artefact's default key kH, patch 78's, the game's row having none; 19h hide_interface kF9, 1Ah screenshot kF11, 1Bh screenshot_no_ui kF12, patch 152's; 37h ptt_nearby kind 8, patch 66's) and the fourteen; `ITEM_HOTKEYS_TABLE_REFS`, `_END`, `_COUNTS` repoint the four (76 rows: the two group keys after the fourteen, 58h and 59h) (the addresses' base relocations stay: still the image's).
- **The key binder** (PROVEN). A heap object the game's init allocates (0x1EA265 `mov eax,364h` / `call 0xE4F90`, stored at game+5344h 0x1EA288): 48h bindings of 0Ch bytes `{description, key, second key}` indexed by the action id, then the game at +360h. Its readers, from the 16 loads of game+5344h in the image and the bind commands' +64h: get_binded_action (0x207D50, loop `cmp edx,48h` 0x207D87; 49h for none), bind_key (0x207DC0: the key set at `[binder+id*0Ch+4+which*4]`, then a loop of 0Ch passes of 6 bindings, 0x207E8E, clearing that key from every other binding whose kinds meet its own; the first bind calls the key-name translation 0x207910, which reads the game at +360h, 0x207937), the bind command's save (0x207450, `cmp edx,360h` 0x207524), unbind_key (0x207FF0: one binding by its row's id; a name of no row clears binding 49h's key, 0x20801D: past the game's 364h bytes, a heap write of the stock game), the construction (memset 360h 0x207544, the game into +360h 0x20754D), set_default_controls (through bind_key). The options (0x201150's conflicts, 0x201CF0's keys, 0x2013A0), the hud (0x1FF042: binding 35h, use; 0x239DB3: 39h + n, the quick slots' labels), the chat (0x208887), the input handlers (0x23FE2B, 0x23FF72, 0x241040, 0x2494F2), the game world (0x25CD54) and the lobby (0x26CCC2) index one binding by an id or call get_binded_action; the game's destructor frees it without a size (0x1E9FCA, 0x21E8B0). Nothing else holds it. `ITEM_HOTKEYS_BINDER` makes it 60h bindings (a multiple of 6 for bind_key's passes, under 80h for get_binded_action's signed byte): the allocation 484h, the memset and save 480h, the game at +480h, the count 60h, the passes 10h. The array grows in place and the game pointer moves after it (of the owner's two ways, 2026-11-15, the easier: the binder's own allocation made bigger, not an array in the arena, which would leave the binder's +0 and every reader's index to repoint: one object, the same pointer everywhere). 48h stays the options' "no key being set" (game_options +3Ch, 0x20134F, 0x2015E3) and 49h the binder's "none" (its callers compare it: 0x23FE39, 0x23FF84, 0x24104D, patch 62's lobby): no row has them, so their bindings have no description and get_binded_action never answers them. Ours are 4Ah..59h; 5Ah..5Fh are room.
- **Where a new id goes** (PROVEN). The game world's on_keyboard_action (0x25CD00) asks kind 1 and switches on 11h..19h only (0x25CE10; others 0x25CF0D, the key not taken); the input handler's (0x23FE00) asks its kinds (+360h) and pushes the action and its state (down 0, up 1, hold 2) into its event ring (+98h, push_back 0x242580) and process_dependent_actions (0x240170: the rules at 0xA746E4 name none of ours); the ring is read by action_present (0x242460) alone (find 0x242640's one caller), and action_present's 35 callers are process_first_person_mode's (0x241250), with fixed ids. Rows of kinds 5 (the quick-use keys') reach both; the lobby (2) and the chat (8) never get them.
- **The quick-use bit** (PROVEN). process_first_person_mode sets bit 14+n for quick_use_n+1 (39h..3Eh, 0x242034..0x2420C7) when action_present answers, whatever the state; process_quick_slots (0x2D8D80) gives a changed bit's quick slot (quick_slot_to_inventory_slot 0x2FE7F0: the pockets 0Dh..12h, then the gear 3, 0, 1, 2, 4..6, each counted with its item's kind +24Ch set and vtable +58h 0; then every artefact container, an empty one too; 17h past them) to inventory::action (0x2FCAA0) with 1 or 0. The hud shows the same slots of the network client's local player (update_local_player_state 0x23B740). The kind +24Ch is the item constructor's second argument (0x2FFBCD): 1 for a grenade set, a booby trap, an artefact, a medkit and an oxygen tank. G's bit (800000h) goes the same way to the first pocket with a grenade set (0x2FE8B0, 0x2D8E18), under the same gate (`[[player+128h]+0Eh]`) as a pocket's quick bit: a grenade's quick bit is G for that grenade.
- **The patch** (`rust/patches/src/item_hotkeys.rs`, `item_hotkeys.toml`): at `input_builder.end` (0x2421B0, the epilogue and the early exit), order 0 of the chain (patch 78's chord order 1, `artefact_carry.toml`), for each of the fourteen that action_present answers (`InputHandler::action_present`), the first of the six quick slots holding its item (`Inventory::quick_item`: quick_slot_to_inventory_slot's answer parsed against the 23 slots and the containers' allocation, the item's dictionary id, +25Ch's +0, and its class: an oxygen pack is oxygen_tank's vtable 0xA1C874, fields `oxygen_tank_vtable`) gets its quick-use bit (`ActionMask::quick_use`). The inventory is the handler's game world's network client's local player's (`InputHandler::local_inventory`), the hud's. The items: Onyx 76, Spring 74, Lifebone 54, bandages 66, Medikit 67, Military 390, Black Market 1196, Science 391, Antitoxin 82, painkiller 65, RGD-5 5, RDG-M 219, the trap 68, any oxygen pack. The group keys: Next artifact (58h) the first quick slot whose item is an artefact container's in state 3 with no cooldown (+280h, +28Ch: artefact_base::action's test, 0x313300) and among the 4 of its kind that count for its holder (patch 109's `uncounted`: a copy past them never fires), Next medkit (59h) the first holding bandages or one of the four medkits (66, 67, 390, 1196, 391) whose vtable is medkit's with +2B0h (active, the use delay included) clear and, a stack, a count (+260h) left: medkit::action's test (0x33D700: pressed, `cmp byte [esi+2B0h],0`, the entry's stack +22Ah, `word [esi+260h]`). The Controls rows are patch 62's `controls` (16 more, 3Ah rows).
- **What changes:** only the bits a key makes (14..19). No new bit, nothing a match computes: no row in `simulation_changes.tsv`; others and replays play the relayed bits.
- **Checked:** `check_item_hotkeys_026g.py` (Unicorn): the table, the allocation (484h, the original 364h), the construction (the game at +480h, nothing past it), id_to_action_name and action_name_to_ptr of every row, bind / get_binded_action (kinds 1 and 4, not 2 or 8), the save, bind_key's pass reaching 57h, unbind, an unknown unbind inside the binder, the options' row and accept; process_first_person_mode whole on four kits and three of ready and busy items (the group keys): each key's mask for down, held, up and held from before is the original's for the slot's quick key (nothing where no slot holds it), two keys, and with H the chord tick by tick; `check_hide_ui_026g.py` (61 rows); `selftest_026g.py`'s test_item_hotkeys (every site's bytes); the crate's tests and Clippy. **Not run:** a game (that the hud's local player is the input's player after a kit change, LIKELY: the hud shows its slots; the labels' width in the Controls list).

## 4. Mode 3 batteries: not needed in 0.26g

- 0.26g splits the rule: `match_time_vi_spawn_rule` (vtable 0xA06C04) wraps `match_time_vi_spawn_rule_core` (vtable 0xA15CAC). The battery tick is no longer a vtable slot: the core's ctor 0x3147A0 stores a delegate `{this, 0x3148A0}` at +0x1C4 / +0x1C8 (0x3147F1). [V]
- **Tick 0x3148A0** (0.21d `match_time_vi_spawn_rule::tick` 0x1FC388; thiscall, 3 args, `ret 0Ch`): the same LCG (`imul 8088405h; inc`, 0x314929), the same re-roll test `(variation − start + t) mod spawn_time == 0`, the same `t ≥ next` placement. Fields: items +0x110 / +0x114, spawners +0x120 (position at +0x18), LCG +0x140, start +0x168, **next time +0x16C**, A +0x170, spawn time +0x174, variation +0x178, started +0x17C (the tick itself now starts the rule once core+0x18FE4 == 3). A battery that is still inserted (+0x2C8) is removed (vtbl+0xA0) before it is inserted again (vtbl+0x9C). [V]
- **The 0.21d bug is fixed:** `serialize` 0x3149B0 writes, and `deserialize` 0x314B90 reads, +0x168, **+0x16C**, +0x174, +0x178 and +0x17C (0x314B22 / 0x314C82). A rollback restores the next-battery time, so the re-simulation places the battery again. [V] Batteries placed beyond the restored A are still not taken back by deserialize (it loops over the first A only, 0x314BE8–0x314C43), but the re-simulation up to the present re-places them (remove + insert) within the same `move()` [I]. No patch is drafted; a live mode 3 match should confirm.

## 5. Manually identified 0.26g functions (not all in the automatic map)

0x124D0 single-instance check · 0x27A300 `network_client::on_match_packet_received` · 0x27AA20 `network_client::on_match_ready` · 0x27CBF0 `network_client::try_send_all` · 0x27B830 / 0x27B880 / 0x27B570 / 0x27B770 / 0x27B7F0 / 0x27BFF0 / 0x27C5F0 / 0x27C690 = handlers of 0xE3 / E4 / E5 / E6 / E7 / E8 / E9 / EA · 0x27A1B0 `match_client::connect` · 0x279A60 / 0x279B10 sending / received message info · 0x278D00 `udp_match_packet` ctor · 0x37A0E0 `network::match_client::new_packet` · 0x324BE0 `game_state_history_item::serialize` · 0x324D80 `game_state_history_item::deserialize` · 0x325150 `game_state_history_item::hash` · 0x325A60 `game_world_core::on_hash_mismatch` · 0x3285D0 `game_world_core::dump_game_state` · 0x2D04F0 `game_world_core::serialize` · 0x2D09C0 `game_world_core::new_game_state_history_item` · 0x2D0B30 `event_horizon_history_item` · 0x2D1070 `is_there_event_horizon_item` · 0x2D2E40 `game_world_core::move` · 0x7AB30 `mutable_buffer::resize` · 0x7AC10 `buffer_writer::w(src, n)` · 0x424CA0 `_alloca_probe_16` · 0x1C210 CRC-32 table init · 0x3147A0 / 0x3148A0 / 0x3149B0 / 0x314B90 `match_time_vi_spawn_rule_core` ctor / tick / serialize / deserialize.

## 6. A patch revision in the sign-in (added 2026-10-12) — PROVEN bytes, run with a client

A server cannot tell one patched exe from another: nothing a client sends depends on a patch. What a client says of its build is the 12-byte version field of the first login message and nothing else (login_chat.md §4.1 and §7.8; no message has a hash of the exe).

- **PROVEN, the field** (`sign_in_on_connected`, 0x380847..0x38088C): eight zero bytes on the stack (`pxor` / `movq [esp+20h]`), `"0.26"` at +0, `"g0"` at +4, the string's own zero at +6 (`mov cl,[9DAE9Eh]` 0x380862, `mov [esp+26h],cl` 0x38086C) and a zero again at +6 (`mov [esp+26h],al` 0x38087B, `eax` being 0); then the eight bytes and four more zero bytes (`mov [edi+8],eax`) go into the message. Bytes 7..11 of the field are always 0.
- **PROVEN, the server:** `parse_sign_in` takes the field up to its first zero, so what stands after it is not read by any server built from this repository so far.
- **The patch** (`REVISION_SITE`, full builds only; `--cert-only` keeps the code): the six bytes at 0x380862, `8A 0D 9E AE 9D 00` (`mov cl,[9DAE9Eh]`), become `C6 44 24 27 NN 90` (`mov byte [esp+27h],NN` / `nop`): byte 7 of the field is the revision NN. Byte 6 still gets its zero at 0x38087B (0x38086C then writes the `'0'` left in `cl` there first, which is overwritten). The base relocation at 0x380864 (HIGHLOW; the three of this code are at 0x380849, 0x380850, 0x380864) is made a no-op as the hooks' are. The string, the title and replays are untouched. NN is `REVISION` of `patch_026g.py`. It is raised in the change that makes a full build something else for the game: **1** is the patch set of this change (the VRAM check of §3.7 and this byte beside what the download of 2026-10-12 has). 0 is every exe without this patch: the download of 2026-10-12 and anything built before.
- **Revision 2:** adds the optional embedded login server in §3.8. Full builds now advertise 2, whether or not an address is supplied at patch time; cert-only remains 0. The revision-1 build hashes and live test below describe the earlier published download.
- **Revision 3:** adds the battery rule patch of §3.9, the first of these patches that changes what a match computes: a game of revision 3 and an older one stay in step until a team's last battery goes in, and part there (match.md §26). Revisions 0, 1 and 2 play together as before.
- **Revision 4:** adds the two start-up sites of §3.10 (a Documents folder the game may not write to). Nothing a match computes changes: revisions 3 and 4 play together.
- **Revision 6:** adds the three fixes of §3.13 to revision 5; it plays with 5.
- **Revision 5:** adds the late join of §3.11 and the game that goes on without the focus of §3.12, in the default build. The first revision that plays with none before it: the server has a queue for the games from 5 on and one for the others (`matchmaking.md` §9). `REVISION` of `patch_026g.py` is 5; a build without the late join (`--no-late-join`, `--cave=hash-mismatch`) says `REVISION_WITHOUT_LATE_JOIN`, 4. The exe built by hand before the release said `0x80`, which is over 5 and so in the same queue.
- **Checked** (`selftest_026g.py` check 11): the field is worked out from the instructions that fill it (the bytes of the string are read from the image): `0.26g0` and six zero bytes in the original and in cert-only; `0.26g0`, a zero, the revision in byte 7 and four zero bytes in the full builds, the EULA flag following as before. Of the three relocations only the one at 0x380864 is disabled; no branch of the function lands inside the instruction.
- **Why nothing else changes** (read in the exe, 2026-10-12): the replaced instruction only loaded `cl`, which `mov ecx,[ebp+0Ch]` (0x380870) overwrites before any other use; neither it nor its replacement touches a flag. The eight stack bytes are read once, by the `movq` at 0x38087F, and nothing of the function reads them after that (to its `ret` at 0x380930 it builds the send callback above them and sends). The message's length does not change. The four references to the version string are this code, the title, the `%s (%d)` text and the replay check (login_chat.md §7.8); the patch touches none of the string's bytes. Nothing of it is in the world a match computes, so a patched and an unpatched client play one match as two unpatched ones do.
- **Builds:** section sha256 `3c7d7bf0195db000f0c6dc81e57fa15a50decec4fa0c0ea5494f361f91049c9d`, hash-mismatch `9f7f8b65203df7abf9720a174ad6782db42a5e42517430ec700a0c97f4707e91`; 48 bytes in 15 ranges and 1207 in 58 differ from the original. The section build differs from the exe of the first download of 2026-10-12 (`166d25bc…1ddf`) in the VRAM byte (file 0xF5811), these six bytes (file 0x36FC62), one relocation entry (file 0xB86623, `38` → `08`) and the PE checksum, and in nothing else (compared byte by byte).
- **The server** (2026-10-12): `parse_sign_in` reads byte 7 of a whole 12-byte field whose text ends before it (`patch_revision`; 0 otherwise), and the login server writes it in the sign-in's log line: `Client version: 0.26g0, patch revision 1 (…)`. Nothing else is done with it yet (the owner: "only log at first"). Tests: `a_patched_0_26g_client_says_its_patch_revision`, `a_client_that_says_a_patch_revision_signs_in_as_any_other`.
- **Run with a client** (2026-10-12, a local server and one game with the section build): the sign-in was logged as `Client version: 0.26g0, patch revision 1`, a client that sends the stock field (the test bot) as `patch revision 0`; the game went through the lobby and a match. The players' download of 026g.skhid.link has this exe since 2026-10-12 18:43 UTC (`Survarium-0.26g-srp-files.zip`, sha256 `16eb1f23c99d5d73c5228c168021c58adff5e0ebf3d543984f916b416cef9528`); the first download's exe says nothing, so 0.
- **What it gives:** the version text stays `0.26g0`, so a server that knows nothing of the byte takes the new exe as it takes the old, and a server that reads it sees 0 from the earlier unversioned exes.
- **What a server can do with it beyond the log:** show it on the admin page; refuse a sign-in under a set minimum with the answer 0x22, for which the client shows its own `st_login_menu_status_invalid_version`, "You're using an outdated version of the game." (PROVEN: 0x22 → 0x21ACE5 → `set_status(9)` 0x21AD8D → the text key 0xA0005C at 0x21F0F3; the server has sent 0x22 to two sign-ins of another build, 0.26e0, in the kept logs); or, in a match of both kinds whose worlds part, take the newer one's world.
- **The check** (2026-10-13 at Play; since 2026-10-15 at the sign-in; `lobby-server/src/v026g/patch_check.rs`, `login-server/src/v026g.rs` `RevisionGate`; `SRP_MIN_PATCH_REVISION`, unset or 0 for none, and a value that is not a number stops srp at start): the session keeps the revision of its sign-in. A game under `SRP_MIN_PATCH_REVISION` is answered 0x22 at its sign-in, the game's own "You're using an outdated version of the game." on its login screen, before the password, so it gets no session; and a lobby sign-in (`2E`) with a session it had before a restart of srp is refused like an ended session (`FD`), the session ended. Its game counts that a failed try and goes to its login screen after the fifth (about half a minute, only while its window is active: transport.md §6.1), where its sign-in is refused. It so never gets the lobby's sign-in, whose price list (0x8A) names every item sold: a game whose resources.db lacks an item crashes on it (lobby.md §2.6). Before 2026-10-15 the check let the game into the lobby and refused only its Play (`84 <op> 00 <text>`, `SRP_OUTDATED_TEXT`), or with `warn` told it in the general chat how to update (`SRP_UPDATE_HINT`); all three are gone, as the lobby itself is not safe for a game that lacks the server's content. A revision over the minimum is let in (the `0x80` of a late-join exe built by hand); a test bot is never checked. On the players' server on 2026-10-13, 12:30 to 16:43 UTC, 30 accounts signed in: 19 with revision 0, 1 with 1, 3 with 2, 2 with 3, 5 with 4. Not yet seen in a real game: the 0x22 answer to a patched game.
- **What it is not:** proof. The byte is what the exe says of itself; a changed exe can say anything.
- **Not taken:** changing the string itself (`0.26g1`): one byte, no code, but the title and the replay check change with it, and every server not yet updated refuses the new exe. A hash of the exe sent by the client: new code in the exe for no more than the byte gives.

## Open questions

1. Did 0.26g's original server still supply 0xE8 itself (lockstep with a server-mode core), as 0.21d's did? The client code says so (frozen world, no upload), but the new 0xE5 / 0xE6 sequence bytes and the 0xDB timing exchange are not understood yet.
2. Compression of 0xE8 / 0xE4: which codec sits at `[nc+0x4C]` (vtbl+4 = decompress)? srp can avoid it for 0xE8 with flag byte 0; check whether 0xE4 (static info) has the same flag.
3. C→S 0xDC / 0xDD / 0xDE and S→C 0xEB–0xF5 are not mapped (input, input relay, discard, …). 0xDF carries the item time as one byte (time / 50): how should srp key its CRC table by it?
4. Answered (transport.md §4, §3.2 here): 0xE0 is reliable and plain; 0xF6 is unique (not ordered), variable length, and **needs at least one payload byte**.
5. Live checks, as for 0.21d: identical initial uploads from two clients; a 30–69 packet burst of 0xE0 arriving complete (statically safe, §3.2); 0xF6 `00` reaching the hook in state 2; the client starting at all with an 8th section (§3.3; fall back to `--cave=hash-mismatch` if not).
6. Mode 3 in 0.26g: confirm live that batteries stay without a patch.
7. Function map: game-code coverage is only about 30 %. More could come from matching the recompiled structure with constants and struct offsets masked, or from 0.26g's own `__FUNCSIG__` / log strings (244 FUNCSIG strings name 0.26g functions directly, including ones 0.21d lacks).

## 0. Code-signing certificate check: required for every 0.26g client (found 2026-10-12, PROVEN live)

A stock 0.26g client stops at start with "Resources archive is corrupted.
Please reinstall the application and try again" (string 0x9DEF00, pushed at
0x432E1 in `vostok::vfs::archive_mounter::mount_archive_to_parent`).
- The mounter reads the resources.db file table plus a 0x100-byte signature
  (size from the function 0x12A00) and calls the verifier installed at start
  (boost::function at 0x21E5158 = 0x13310, `vostok::crypt::verify_sign`).
- 0x13310 takes the exe's own Authenticode store (`GetModuleFileNameW`,
  `CryptQueryObject`), finds the certificate with subject "survarium.com"
  (`CertFindCertificateInStore`, CERT_FIND_SUBJECT_STR), then calls 0x12A10.
- 0x12A10 builds the certificate's chain for **now** (`CertGetCertificateChain`,
  usage OID 1.3.6.1.5.5.7.3.3 code signing) and fails on
  CERT_TRUST_IS_NOT_TIME_VALID (returns 0xA), revoked (0xB) or a base-policy
  error (3). The certificate (C=UA, O=Vostok Games. Survarium Inc.,
  CN=survarium.com, issuer Certum Code Signing CA) was valid 2014-06-06 to
  **2015-06-06**, so the chain check always fails today.
- Patch: 0x12A10 `83 EC 2C` -> `31 C0 C3` (`xor eax,eax; ret`; cdecl, no
  relocations in those bytes). The file table signature was still verified
  with the certificate's key afterwards, until revision 12 (§0.1). Live:
  the patched client gets past the check and opens its window.
- Ruled out: a damaged unpack (resources.db CRC 0x4A01F332 equals the 7z
  record) and a half-applied update (the leftover
  `temp/patch_temp/resources.db.patch` names target size 6,285,533,906 =
  our resources.db).
- 0.21d has `verify_sign` too, but its clients start; not checked why.

### 0.1 What is signed, and why it is no longer checked (patch revision 12, 2026-10-15/16)

- **The bytes** [V, PROVEN with the retail archive]: the file table, the
  node buffer after the 24-byte header, `[24, 24 + u32 at 20)`; RSA PKCS#1
  v1.5 over its SHA-1, 2048 bits; the 256 signature bytes right after the
  table, least significant byte first (CryptoAPI's order), then zeros to the
  first file. Retail: table `[24, 10 344 304)`, signature `[10 344 304,
  10 344 560)`, first file at 10 344 588. The files' bytes are not signed.
- **The key**: verify_sign 0x13310 takes the survarium.com certificate from
  the exe's own Authenticode signature and calls verify_sign_impl 0x12CB0
  at 0x135D3 (eax = the certificate's context; the table, its size, the
  signature, its size). Of the context it reads the encoding type (+0) and
  CERT_INFO.SubjectPublicKeyInfo (+0Ch, +38h) alone, for
  CryptImportPublicKeyInfo, then SHA-1 and CryptVerifySignature; 0 is good,
  8 a bad signature ("Resources archive is corrupted"). [V]
- **The result** [V]: verify_sign keeps 0x12CB0's eax (`mov ebx,eax`
  0x135DC, `mov eax,ebx` 0x13601) and returns it; the mounter's
  `test eax,eax` / `jz` at 0x432DD mounts on 0 and pushes "Resources archive
  is corrupted" (0x432E1) on anything else. So 0 is success at this call.
- **The first revision 12** (README patch 24 as first written, never released): the call at
  0x135D3 went to 413 bytes at `.srp`+C00h, which called 0x12CB0 once with a
  context made on the stack whose key was Skhid's. Only a Skhid-signed table
  started the game.
- **Revision 12** (README patch 24; numbered 14 while it was written, owner
  2026-10-16: it is revision 12): the call at 0x135D3, `E8 D8 F6 FF FF`,
  is `31 C0 90 90 90` (`xor eax,eax` and three nops), the same skip as
  resource-porter's `tools/patch-026-map-resources.py`; the `add esp,10h`
  after it still takes the four arguments off, and the caller still frees
  the certificate. No signature is checked. Why (the owner, 2026-10-15): a
  check in the player's own exe is patched out by anyone who wants to, so it
  protected nothing, and the updater already checks every byte it writes by
  sha256. The 413 bytes at `.srp`+C00h are int3 padding again; the
  shell_32.dll check stays at +E00h. Not run in a game.

### 0.2 resources.db's patches: more archives over it (patch revision 12, README patch 27, 2026-10-16)

- **The design** (the owner, 2026-10-16): `resources.db` stays the retail
  file; content comes as `resources.db.patch_<n>`, each a small archive of
  the same format, mounted after it at the same virtual path, `resources`,
  in the order of n. A patch is numbered by the patch revision that brought
  it (owner, 2026-10-16), so numbers are missing where a revision had no
  content: n runs from 1 to 255 (the revision is a byte) and a missing one
  is skipped. A later archive's file replaces an earlier one's
  and its new files are added; nothing is taken away. (This replaces #92's
  `resources_skhid.db`, one archive the updater would have rebuilt.)
- **Why a later mount wins** [from the VFS labels of #95, not re-read
  here]: `hash_multiset::insert` 0x45900 puts a node in front of the nodes
  of the same path whose mount id is lower (predicate 0x453D0, unsigned
  `mount_id_of_node(node) < new id`), `find_no_lock` 0x452E0 returns the
  first; mount ids only grow (`archive_mounter` 0x42D30, `lock xadd
  [1F1D33Ch]` at 0x42E44); the file system's tasks run in the order they
  were added (`add_fs_task` 0xF8480). A folder over a folder merges, a file
  over a file replaces it.
- **The handles** [V]: `windows_hdd_file_system` (vtable 0x9DE6D4: the
  destructor 0x3FFC0, `open` 0x40000, `close` 0x40510) keeps one handle at
  [fs+4] (-1 for none). `open` first asks whether the path ends in `.db`
  (0x40590 with ".db" 0x9DE5A0, at 0x4008C): if so and [fs+4] holds a
  handle, that handle is the result, whatever the path; else `CreateFileA`
  (0x400C8), and a handle of a path ending in `.db` is put at [fs+4]
  (0x40160..0x40174). `close` does not close [fs+4] (`cmp [ecx+4],eax`,
  0x40514); the destructor does. So resources.db stays open, and a second
  archive whose name ended in `.db` would be read through resources.db's
  handle: a patch's name must not end in `.db`. A patch's file is opened
  and closed by each read. The archive mount holds no handle of its own:
  in the engine's source (`resources_device_manager_thread.cpp`,
  `device_manager::process_query`) each query opens the file, reads and
  closes it, and the mount (`vfs_mount_archive.cpp`) opens the file table
  only while it mounts; the 0x40000 cache is the one handle kept that was
  found in the exe. The 0.26g device manager (process_query 0x10B890, bound
  at 0x10B75C) was not followed to its open and close instruction by
  instruction. A patch is small and read once per file, so the cost is an
  open per file read of a patch.
- **The start-up mount** [V]: the start-up (0x14E8A) makes a
  `mount_by_config_helper` (0xE7D20) for "resources" with the callback
  `on_mounted_resources` 0x147E0 bound to engine_world+2D4h, where the
  mount is kept (m_resources_mount, the first argument), and +2C0h, the
  shaders' masks (m_shader_mask_config) (0x14E1F..0x14E50; `mov dword [esp+1Ch],147E0h` at 0x14E34 is the
  function's only reference in the file). `query_db` 0xE7D90 formats
  `"../../%s.db"` (`push 9E705Ch` at 0xE7DAD; 0x18190 formats with `/` made
  the string's separator, `\`) into a native path string on its stack
  (begin, end of the text, end of the buffer, 260 characters, the
  separator at +110h), and calls `query_mount_archive` 0xE7EF0 at 0xE7E3E,
  its only caller: esi the allocator, then cdecl the virtual path string
  ("resources"), the path string twice (the file table and the archive are
  the same file), the descriptor (`m_mount_id.c_str()`) and the callback
  (the helper's first member). It allocates a task (0x3E0 bytes) that
  copies all of it (0x105510; the helper is freed right after the call,
  0xE7E43..0xE7E6A) and adds it (0xF8480). The engine's source
  (`core/sources/resources_query_mount.cpp`) is the same: one
  `query_mount_archive(virtual_path, path, path, m_mount_id.c_str(),
  m_callback, m_allocator, NULL)`. The descriptor is copied into the mount
  root (`fixed_string<32>`, `vfs_mount_archive.cpp`) and only filters
  unmounts by descriptor: every patch gets "resources" too.
- **The callback** [V]: `on_mounted_resources(where it is kept, the next
  step, &mount)`, cdecl. A null mount calls the fatal error 0x113580
  (printf-like, never returns: 0x1134E0 and int3 after it) with "Cannot
  mount resources. Please reinstall the application and try again."
  (0x9DB7A0). Otherwise it takes a reference (`lock xadd [mount+1Ch],1`),
  stores the mount where it is kept, lets the one there go (0xDFE30 at
  zero) and starts the next step (0x176D0, 0xE5B60: the shaders' masks).
  `link_mount_ptr`, the engine's way to hold several mounts as one, is not
  in this build.
- **The patch** (`mount_patches_026g.asm`, 759 bytes at `.srp`+400h since patch 49, 707 before, after
  the upload code and the longest default server's stub and name, which end
  at +21Dh, and before the pickup code at +800h):
  - 0xE7E3E `E8 AD 00 00 00` (`call 0E7EF0h`) becomes `E8 45 D6 33 0A`,
    `call 0A425488h`, mount_all. It looks for
    `..\..\resources.db.patch_<n>` for every n from 1 to 255 (the same
    0x18190 with `"../../%s.db.patch_%u"` and the descriptor; `CreateFileA`
    with no access and OPEN_EXISTING, then `CloseHandle`, the imports at
    0x870048 and 0x870040) and writes down, in order, the n of each one
    that is there. A failed `CreateFileA` asks `GetLastError` (0x87005C):
    2 (file not found) and 3 (path not found) are a missing n, skipped
    unless the exe requires it (patch 49, section 3.46: then the same fatal
    as an unreadable file, with that error); any
    other error (a folder by that name and access denied give 5, a sharing
    violation 32) is the fatal "Cannot open resources.db.patch_<n> (error
    <e>). Please run the Skhid launcher again." before anything is queued.
    It writes the count of callbacks to come (1 + patches) to its state
    before it queues anything, then calls 0xE7EF0 with the game's five
    arguments, then once for each patch written down with its own path
    string in place of the two paths. All registers are kept (pushad /
    popad); nothing it needs survives a call in a register.
  - 0x147E0 `55 8B EC 83 E4 F8` (`push ebp` / `mov ebp,esp` / `and esp,-8`)
    becomes `E9 1B 0C 41 0A 90` (`jmp 0A425400h` / nop), on_mounted. When no
    start-up mount is pending it runs the six bytes and jumps to 0x147E6:
    the game's own. A null mount for the k-th callback: k = 0 the game's own
    (its fatal), else the fatal "Cannot mount resources.db.patch_<n>.
    Please run the Skhid launcher again." with the n of the k-th patch
    written down. Otherwise it takes a reference (`lock inc [mount+1Ch]`),
    keeps the mount at the next of the state's 256 slots and counts the
    callback down (`lock dec`); all but the last return (the caller takes
    the arguments and lets its own reference go). The last calls the six
    bytes and 0x147E6 as a function, with the address of slot 0
    (resources.db's mount) in place of its third argument: the game's code
    takes engine_world's reference, stores the mount at engine_world+2D4h,
    lets the one there go (none at start) and starts the next step; back
    in the patch, slot 0's reference is let go as the game lets a mount go
    (`lock xadd [mount+1Ch],-1`, 0xDFE30 at zero, which never happens:
    engine_world holds it).
  - The state: 0x800 of `.srpd` (0xA428800 with the late-join code as
    built; the late join's own state is its first 60 bytes), 0x507 bytes:
    the count of callbacks to come, the count held, 256 mounts and the 255
    bytes of the patches' numbers. The .bin ends with the
    address it was assembled for, and `patch_026g.py` refuses a .bin made
    for another one. Neither site holds an address (no base relocation
    under them) and nothing aims inside them but their first byte (a
    `call 3DB6F0h` at 0x3C6F0A has the bytes of 0x147E1, no relocation).
- **The references, and the quit** [V]: a mount's count is at +1Ch; one
  nobody holds is unmounted (0xDFE30, `intrusive_fs_task_unmount_base::
  destroy` in the 0.10b names: it queues an unmount task, `add_fs_task`'s
  list and event). The file system holds a mount while its callback runs
  and lets it go after. In the retail game resources.db ends held once, by
  engine_world+2D4h. With the patch: resources.db once (engine_world's;
  the state's reference is let go after the game takes its own), each
  patch once (the state's), with any number of patches. (The first writing
  kept the state's reference of resources.db as well: two.) Nothing lets
  them go at quit, and the retail game never lets resources.db go either:
  `engine_world`'s destructor (vtable 0x9DB60C slot 0, 0x13C10 → 0x13C20 →
  0x15C80, the engine being the static object 0xA7B6B8) lets
  engine_world+2C0h go (the shaders' masks, 0xE0210 at zero), logs any
  leaked resource of class 0xC (0x102E30, a log line, no assert), stops its
  threads and ends in `0x1135E0("", 0)` → 0x1134E0 → 0x1148D0:
  `TerminateProcess(GetCurrentProcess(), 0)`. No code of the exe lets
  engine_world+2D4h..2DCh go: their only writes are the constructor's
  zeros (0x138DC..0x138E8) and the callbacks', +2D4h is read nowhere, and
  none of 0xDFE30's nine callers (0x14822, 0x148EB, 0x1493B: the three
  callbacks' release of the one there before; 0xDFF09, 0xE7F7D, 0xF8178,
  0xF832C, 0x10549C, 0x1058CC) reaches them. (The 0.10b source's
  `engine_world::finalize_resources` sets the three to NULL; 0.26g has no
  such code.) So the patches stay mounted until the process ends, as
  resources.db does, and no unmount runs at quit with or without them.
- **The order of the callbacks**: FIFO, so the k-th callback is the k-th
  mount's, and the order is what the patch relies on: the fatal names the
  k-th patch, and slot 0, which the last callback hands to the game and
  whose reference it lets go, is resources.db only if resources.db's
  callback came first. If the order differed, engine_world would hold a
  patch and the state resources.db (each mount would still be held once,
  nothing unmounted), and a fatal could name the wrong patch. The evidence
  [the review of #105, not re-read here]: the file system's tasks are put
  in order on one list (`intrusive_list::push_back` in `add_fs_task`
  0xF8480), run one after another on the one resources thread, each mount
  synchronous (`query_mount_and_wait`), and the finished tasks' callbacks
  are dispatched in order on the main thread.
- **Checked**: `selftest_026g.py` check 27, and
  `check_mount_patches_026g.py` (Unicorn 2.1.4, the image as is and
  rebased by 1 MiB with its relocations): the two hooks, the code and the
  game's own on_mounted_resources from 0x147E6 to its next step (0x14827)
  run on made-up folders and callbacks (each mount held by its caller while
  the callback runs): the mounts queued, the reference counts at the end
  (resources.db 1, each patch 1, nothing unmounted), a folder, access
  denied and a sharing violation stopping before any mount, path not found
  skipped, the first, a middle and the last patch failing to mount; the
  formatting, the file checks, the mount, the fatal, the unmount and the
  next step being stubs. **In a game**: the first writing (the build
  numbered 14, sha256 `770f7c04…5b09`) mounted patches 14, 15 and 16 made
  by our writer in Wine on 2026-10-16, and they worked; its quit was not
  watched, and the build with this section's changes has not been run.
  Not known from the code alone: whether every small archive mounts as the
  retail one does (the mounter reads the 256 signature bytes after the
  file table, section 0.1).

### 0.3 `.srpx`, the arena of the later patches (generic tooling, 2026-10-22; linked from source since 2026-10-23) — PROVEN bytes: the self-test's arena and link checks pass, check_research_026g.py's and check_artefacts_026g.py's output is main's, check_engine_026g.py passes; not run in a game

The exe's section table has room for twelve entries: it begins at file 0x210
and the headers end at 0x400, where the first section's bytes begin, so
0x400 - 0x210 = 0x1F0 = 12 x 40 bytes. The game's seven sections and ours,
`.srp`, `.srpd`, `.srpc` and `.srpw`, take eleven. The twelfth and last is
`.srpx`, which Research (patch 53, #297) made first: code, initialized data
and writable (0xE0000060), on the page after `.srpw`'s three pages
(`ARENA_VA` = 0xA42D000). It is the arena every later patch's code, data
and state goes in, so no patch needs a PE section of its own again (the
table is full).

**Each patch is plain C or NASM; the tooling links it.** A patch that wants
room declares its blocks in `patch_026g.py`'s `ARENA`: an
`ArenaBlock(name, kind, align, sources)` each (`kind` "code", "data" or
"state"; `align` a power of two from 16, 0x1000 for a page of its own;
`sources` its `.c` and `.asm` files). `link_026g.py` builds the arena from
them at every build (the self-test's, the release's, every check script's):

1. each source once to a relocatable ELF32 object: `nasm -f elf32` for
   `.asm`, `gcc -m32 -c` with Research's flags (`-Os -ffreestanding
   -fno-pic -fno-builtin -fno-stack-protector -msse2 -mfpmath=sse
   -mincoming-stack-boundary=2 -fno-asynchronous-unwind-tables ...
   -Werror`, Nix hardening off) for `.c`;
2. a linker script made from `ARENA`: one output section per block, in
   `ARENA`'s order, each at the next multiple of its alignment, holding of
   each of its sources (in the order given) for a code block their `.text`
   then their `.rodata`, for a data block their `.data`, for a state block
   their `.bss` (zeros in the file, as every state was);
3. GNU ld links all the objects together at `ARENA_VA`; each block's VA and
   size are what the link gives it, and the file holds the whole arena (a
   code block's gap to the next block int3, the rest zeros). Nothing is
   reserved and no VA is written down: the exe is made whole for every
   release and never rebased, and nothing outside it holds an arena
   address.

A patch reaches another's code by name: ordinary ELF symbols (the engine
library's `engine_...`, 0.5; a C function the NASM part calls, `extern
rn_register`). The game's functions and data stay absolute addresses in the
sources. A hook site in the game takes its target from the link by symbol:
`RESEARCH_HOOKS` and `ARTEFACTS_HOOKS` are (site, original bytes, symbol,
opcode), and `arena_target` gives the symbol's VA (a global of a code block;
else the build stops). `INSTALLED_VTABLES` names the block whose code holds
each vtable, and `audit_vtables` reads every `*_vtable` symbol of the link,
locals too (0.4).

**Refused, loudly** (the build stops and says why): a missing tool (CC, LD,
NASM or NASM_DIR name others than `cc`, `ld` and `nasm`); NASM other than
2.16; a section with bytes no block of the source takes (a C file's `.data`
in a code block only); a relocation other than R_386_32 and R_386_PC32 (GOT,
PLT, 16- or 8-bit addresses: the code is not position-independent and the
exe is never rebased); a symbol no source defines or one defined twice (ld);
a block with nothing in it; an arena past `ARENA_LIMIT` (0x300000, a
deliberate cap against a runaway state array; our own number, raised on
purpose: 0x100000 until patch 121, 0x180000 until patch 161, which left it
at 96.5 %. `.srpx` is the image's last section, so nothing in the file's
layout bounds it; a larger arena costs its own bytes of the address space at
the image's end, which the engine's arenas and the video driver would
otherwise find free).

**NASM 2.16, not 3.** NASM 3.01 (nixpkgs' now) assembles `jmp near label`
to a label as a two-byte short jump (`EB`): the five-byte entry tables of
`research_026g.asm` and `artefacts_026g.asm` shrink and every entry after
the first moves. `link_026g.py` refuses any NASM but 2.16;
`nix develop ./srp-026g` has NASM 2.16.03 (built from its release tarball,
`flake.nix`), Python 3, the shell's gcc 15.2.0 and GNU ld 2.46. That gcc 15.2.0 also rebuilds main's last prebuilt Research
`.bin` byte for byte (its `.json` named gcc 15.3.0, which gives the same
bytes). `release/build-zip` runs `make_client_026g.py` and `patch_026g.py`
in that shell (`client_patches_python`, release/lib.sh), and
`release/test.sh` runs the same invocation for real with nothing but nix on
PATH.

**Nothing generated is checked in.** No prebuilt arena code, and no file a
tool makes from the tables: `arena()`, which `build()` and every check
script call, first writes the generated sources (`generate_sources`: the
engine library's `engine_026g.*` and `raw_026g.rs`, the hooks'
`hook_entries_026g.asm` and `hooks_026g.rs`, `languages_026g.rs`; ignored by
git), then links. `python link_026g.py` prints each block's VA and size and
the arena's SHA-256, `--symbols` every global's VA (two trees' outputs
diffed show what moved), `--sizes` the bytes per block and patch. A release
records the arena's SHA-256 (the `.srpx` of the exe it ships) beside the
exe's, and stops when it is not the arena its self-test linked.

```
section table (0x210..0x400): 12 slots
  .text .rdata .data STLPORT_ .tls .rsrc .reloc   (the game's 7)
  .srp .srpd .srpc .srpw                           (ours, 8..11)
  .srpx                                            (the arena, 12)

.srpx (VA 0xA42D000), its first blocks (`link_026g.py` prints every block):
  research.code    code  0x1000  research_026g.asm + research_arena   -> 0xa42d000, 0x3874
  research.state   state 0x1000  research_arena STATE                 -> 0xa431000, 0x44
  artefacts.code   code  0x1000  artefacts_026g.asm                   -> 0xa432000, 0x440
  engine.code      code  0x1000  engine_026g.asm (0.5)                -> 0xa433000, 0x5dd
  match_keys.code  code  0x1000  match_keys_026g.asm (patch 58)       -> 0xa434000, 0x168
  match_keys.state state 0x1000  its option's variable, kit_keys      -> 0xa435000, 0x50
  (a new block: wherever its row goes; the link places it and every block after it)
```

**What changed with the link (2026-10-23).** Before it each block's bytes
were built for a VA written down by hand (`ARENA_PINNED`; NASM with
`-DCAVE`, Research's C linked by its own script at a fixed address with its
`.bin` and `.json` checked in, the engine library's entries at
`ENGINE_PINNED` VAs that Research's `.bin` called directly), so two PRs adding
a block collided and the second had to move and rebuild by hand. Now:
`ARENA_PINNED`, `check_arena`, `arena_layout`, `ARENA_SYMBOLS`,
`research_026g.py` and the checked-in `research_026g.section.bin` / `.json`,
`artefacts_026g.section.bin` and `engine_026g.section.bin` are gone;
Research's state is `rn_state` (its `.bss`) instead of `-DRN_STATE_VA`;
the asm entries are global symbols (the tables stay, so Research's and the
artefacts' bytes and their checks' output are unchanged); the reserved
`anomalies.code` page is dropped, so the library moved from 0xA433000 to
0xA432000. Research's C differs in one place: gcc unrolls a three-step copy
into the state that it looped over a constant address before (`rn_hud`);
check_research_026g.py prints exactly what it printed on main.

**Adding a block (a PR).** One `ARENA` row and its source file(s):

1. write the code as plain NASM (`bits 32`, `section .text`, `global` the
   labels a hook or another patch uses, `extern` what it uses of others,
   `%include "engine_026g.inc"` for the library) or C (`#include
   "engine_026g.h"`; state as ordinary zeroed globals);
2. add `ArenaBlock("<patch>.code", "code", <align>, ("<file>.asm",))` (and a
   `"<patch>.state"` block naming the same sources if it keeps state);
3. hook the game with rows of (site, original bytes, symbol, opcode), made in
   `build()` with `arena_target` as Research's and the artefacts' are; declare
   each in `INSTALLS` (and any vtable or callback in `INSTALLED_VTABLES` /
   `CALLBACKS`, 0.4), or `build()` refuses it.

Two PRs adding blocks do not collide: nothing records an address.

**The dynamic anomalies (#225), taken out again (2026-10-23).** #225's
block `anomalies.code` (`dynamic_anomalies_026g.asm`, 0x337 bytes, after
`engine.code`) was the first block added this way. The owner took patch 42
out of revision 31: its row, its two hooks and
INSTALLS rows and check 42 are gone, and `link_026g.py --write` moved
`match_keys.code` and `match_keys.state` down one page (0xA434000 and
0xA435000 before); no other block moved. The code stays on the branch
`feat/dynamic-anomalies`.

**The older fixed sections, later.** `.srp` (the upload code and the small
caves at fixed offsets: `SPOT_OFFSET`, `KIT_CHANGE_OFFSET`, ...), `.srpd`
(their state, at fixed offsets of one page), `.srpc` and `.srpw` (each
`.bin` assembled with `-DCAVE`/`-DSTATE`/`-DPREVIEW`/... naming other
patches' VAs) are out of this change. Moving one onto the link: its `.asm`
made relocatable (no `org`, `-D` addresses of other patches replaced by
`extern` symbols, its state a `.bss` in a state block), one `ARENA` row, its
hooks as symbol rows, its `*_bin()` / `*_OFFSET` / `*_VA` constants and the
self-test's "is current" and `-DCAVE` checks replaced by the link's symbols,
and its check script reading VAs from `arena()`. The late join's C
(`late_join_026g.py`, its checked-in `.bin`) would become sources of a block
the same way Research's did. Each move changes the exe's layout (the
sections shrink or go), so one patch at a time, each with its own Unicorn
check run before and after.

### 0.4 Call shapes: every installed function has a model (generic tooling, 2026-10-22) — PROVEN bytes, the self-test's shape checks pass

A function the game calls through a pointer our code hands it (a vtable slot,
a delegate, a callback) must pop off the stack exactly what the game's own
function in its place pops (its `ret imm16`), or the game's caller is left
with the stack off by the difference. Research's rule slot 16
(`rn_deserialize`) popped 4 bytes where the game's rules end `ret 8`, from a
wrong hand-written note, and the game died at the first sync (#297; fixed
there, and check 53 compared Research's own vtables with tdm's). This makes
that comparison the rule for every patch.

Every function a patch installs declares, in `patch_026g.py`, the game's own
function it stands in for (its **model**) or an explicit ABI:

- `INSTALLS` names each site where the game calls or enters our code, by the
  shape the site had in the original: **SLOT** (a pointer the game calls
  through: the model is the function the original's pointer named), **ENTRY**
  (a function's first bytes jump to ours, or its body is ours in place: the
  model is that function), **CALLEE** (`[push ...] call F` calls ours: the
  model is F), **INLINE** (a call of ours where the site was other
  instructions), **ABI** (pops what the declaration says, with the reason),
  **JUMP** (a jump into ours from the middle of the game's code).
- `CALLBACKS` names the functions our code hands the game at run time (no
  write of `build()` shows them), with the instruction that hands each over
  and its model.
- `INSTALLED_VTABLES` names each vtable our code builds and installs (a
  rule's, a cook's): the `.section.json` symbol of its locator, the model
  vtable (the game's own in the same role) and how many slots are ours.
  Today: Research's rule (tdm_rule_core, 0xA15DA4, 9 of 20 slots ours), its
  cook (tdm_rule_cook, 0x9FD8AC, 2 of 11) and its rule's link resolver (the
  game's own function only).

Each slot of ours and each callback also names a case of its patch's Unicorn
check that reaches it **through the game's own caller** (the last field of
`INSTALLED_VTABLES`' rows and `CALLBACKS`'): the `ret` comparison cannot see
the order of the arguments, and Research's slot 7 took `(type, time, data)`
where the game's dispatcher 0x2D1EA0 passes `(type, data, time)` (#297's
review, §3.50). The self-test fails a slot of ours or a callback without such
a case, or with a case its script does not have; a negative test shows both.
Research's cases: slot 7 through the dispatcher 0x2D1EA0 (with the first
build's order put back by a shim, the case fails), 8 and 9 through the
world's entered/left loops (0x2D2010, 0x2D2130), 11 and 12 through the
world's set-core and blackboard loops (0x2D3B40, 0x2D5906), 15 and 16 through
game_world_core's serialize and deserialize loops (0x2D2661, 0x2D2B42), 17
through the hud's loop (0x2D36D0), 18 through the completed loop (0x2D2730),
the cook's 9 and 10 through translate's calls (0x2F42B8..0x2F42CF), the tick
through the tick list's runner 0x2D1D20; the late join's query callback
through the game's boost invoker 0x202300, weapon_camo's bake through
0x127700.

The checks:

1. `build()` fails on any call (E8), jump (E9) or other 4 bytes naming our
   code (a pointer, a `push imm32`, a `mov imm32`), at any offset of any write
   into the game's sections (`installs_of`), that `INSTALLS` does not declare,
   or whose kind does not fit the site (`audit_installs`); and on any
   `*_vtable` symbol of the arena's link (`arena_symbols`, locals too) that
   `INSTALLED_VTABLES` does not declare (`audit_vtables`). A new installed
   function or vtable cannot ship undeclared.
2. The self-test (`test_call_shapes`) reads what each of ours pops from the
   built bytes, every `ret` reachable from its entry with its branches
   followed (a body the compiler split, a tail jump into the game:
   `function_pops`; an instruction cap reached is a failure, not a pass), and
   the model's the same way from the original exe; where
   `tools/re-kit/v026g/abi.tsv` has the model's row its `ret_cleanup` must say
   the same. It fails on a mismatch for:
   - every SLOT (model: the function the original's pointer named);
   - every ENTRY (model: the function at the site; a body in place too);
   - every CALLEE (model: the replaced call's target, less the bytes of the
     pushes replaced with it: `kit_view` 4 - 4 = 0, `detach_first` 8 - 8 = 0);
   - every ABI (its declared pops);
   - every CALLBACK;
   - every slot of ours of every INSTALLED_VTABLES vtable (check 53's
     comparison, generalised).
   Today that is 13 ENTRY (three of them the artefacts', patch 54), 18 CALLEE, 1 ABI and 1 SLOT site, 2 callbacks and
   Research's 11 own vtable slots. Over the variants it builds it also flags
   an `INSTALLS` row that none installs (a stale row).
   `test_call_shapes_negative` builds a made-up rule vtable whose slot 16
   pops 4 where tdm_rule_core's pops 8 and checks it is rejected (and the same
   slot at 8 passes), and refuses an undeclared vtable, an undeclared install
   and a `push imm32` of our code's address inside a write.

On main the installed pointers are the replay camera's "is this place mine"
slot (model `is_this_place_mine`, `ret 4`), the callbacks `query_completed`
(model `on_match_ready`, `ret 4`) and `bake_done` (model `on_bake_finished`,
`ret 0`), and Research's three vtables above (its rule slot 16 now `ret 8`).

**Not covered.** INLINE sites (a call of ours over instructions that were not
a call) and JUMP sites (a jump into ours from the middle of the game's code)
are declared but not `ret`-checked: their stack balance at the return point
stays covered by each patch's own Unicorn check and by the relocation and
no-branch-into-a-hook checks. Nor are the in-place rewrites of the game's code
(STAGE_FOCUS, the scoreboard's loop), which install nothing. Not yet either:
that every slot of ours is reached through the game's own call site with its
arguments in their order (the Research follow-up).

### 0.5 The engine-function library: calling the game's functions (generic tooling, 2026-10-23; by symbol since the arena's link, 0.3) — PROVEN bytes and thunks: check_engine_026g.py passes on every function and rejects the wrong rows; Research's checks pass on the migrated code; not run in a game

The game's compiler (LTO) moved arguments of many functions into arbitrary
registers (the config's child 0xF6B10: EAX, EDI; its has 0xF6C00: EAX, ESI;
the pool lookup 0x2E58B0: EAX, ECX), mixed registers and stack
(increase_health 0x32A420: ESI and two slots; the field writers 0x1F3DE0,
0x2F5DA0, 0x1F48A0: EAX and five slots), and made either side clean up
(0x1F3DE0 pops 20, the decal decoder 0x263D00 nothing). Each patch wrote its
own inline-asm stub per call, and Research crashed twice from exactly that
(a wrong argument count, a wrong order). The library makes each such
function an ordinary cdecl one; a patch calls that and never sees the ABI.

**Where the ABI comes from.** `tools/re-kit/v026g/abi_inputs.tsv` (each
argument's register or stack slot) and `abi.tsv` (the cleanup, the result),
every row of the VA together. `engine_026g.tsv` (in `client-patches/`)
lists the library's functions, one row each, in any order (each is a global
symbol the link resolves for every caller): the C name, the VA, where each C
parameter goes with a word of the re-kit's role there (`EAX:table
EDI:key`), the C prototype. (Until the arena was linked, 0.3, each function
was a `jmp near` entry at a VA pinned in `ENGINE_PINNED`, rows out of that
order refused, because Research's prebuilt `.bin` called the entries by
address. With calls by symbol a row's place moves nothing that is not
linked again, so the entries, the pin and the order check are gone.) `engine_026g.py` refuses a row
whose locations are not exactly the re-kit's for the VA, a parameter whose
word is not in a role of its location (and no two parameters may have words
that fit each other's locations, so a swap is always refused), stack slots
with a gap, a cleanup that is no number or not one value of at most the
slots' bytes, or a C return type that does not fit the rows' result (EAX; AL,
widened; EDX:EAX for 64 bits; XMM0, moved to ST0 for a float). An XMM or
x87 argument, varargs (log_message 0x111ED0, buffer_string::appendf
0xE45B0) and tail jumps stay hand-written.

**Virtual functions** (2026-10-29, patch 81's swap). A call through an
object's vtable whose class varies (the game effect emitter's emit,
`mov eax,[ecx] / call [eax+20h]`: nine emitter classes) has no VA. Its row
says `call` virtual and `va` `<class>+<slot>`
(`survarium::pure_game_effect_emitter+0x20`); its implementations are the
re-kit's `vtables.tsv` rows (vtable, slot, va, class, base, basis: the
function a class's vtable holds at a slot, and the class whose virtual it
is) of that slot with that class or base. Each implementation's re-kit rows
are checked against the row as a direct call's are, and must be the same
for all and thiscall (`this` ECX, the stack slots popped: an implementation
popping otherwise is refused). The thunk is a thunk's (cdecl in, the
callee-saved kept) with `mov eax,[ecx] / call [eax+slot]` in place of the
`call <VA>`. check_engine_026g.py: every vtables.tsv row is the exe's (the
vtable holds that function at that slot), each implementation's `ret`s pop
the cleanup, the thunk reaches a made-up vtable's slot with `this` in ECX
and each argument where the rows put it, and with an object of each listed
vtable, the exe's own, reaches that vtable's function. Rejected: the emit
row at slot +1Ch (destroy's, one stack argument), a class without
vtables.tsv rows, one emit popping 8 in abi.tsv, a vtables.tsv row naming
the sound emitter's emit in the hud emitter's slot. Not caught: a class of
the family that vtables.tsv does not list (no RTTI in the exe; the nine
were found by their shared slots and their cooks).

**What it generates.** `engine_026g.asm`, the arena's block `engine.code`: a
thunk per function, each the global symbol of its C name:

```
engine_x:   push ebp / ebx / esi / edi      ; cdecl's callee-saved: kept
            push dword [esp+..]             ; the stack slots, highest first
            mov  <reg>, [esp+..]            ; the register arguments
            call <the real VA>
            add  esp, <slots - cleanup>     ; what the real one leaves
            [movzx eax,al | fld the XMM0 float]
            pop  edi / esi / ebx / ebp
            ret                             ; cdecl: the caller pops its own
```

`engine_026g.h` declares each function in C (gcc emits `call rel32` with a
relocation the link fills); `engine_026g.inc` gives NASM an `extern` for
each. The comments name the real function and its shape.

**Why one block, not a copy in each patch.** The thunks are code shared by
every patch, so they are one arena block, `engine.code` (0xA432000 as the
link places it today), built once and checked once: the self-test runs the
ABI check on exactly the bytes every patch calls (the block as linked), and
a C patch only includes the header, an asm patch only `%include`s the
externs. A copy in each patch's own block would need the same thunks
checked per patch.

**The check** (`check_engine_026g.py`; the self-test's `test_engine`, which
fails without Unicorn): the original exe's sections and the library's bytes
in Unicorn. Per function:
- the exe's `ret`s (selftest's `function_pops`, the call-shape check's
  reader, 0.4) pop what abi.tsv says;
- the thunk, called as C calls it with a distinct marker per argument,
  reaches the real VA once, with each marker in the register or slot the rows
  give it and its return address in the library; there the return is played
  with the exe's own cleanup, EBX ESI EDI EBP clobbered and result markers in
  EAX, EDX and XMM0; back at the caller esp is the call's + 4, the four
  registers are the caller's and the result is where C takes it;
- the functions that run on made-up data run for real: the config's child
  and has on a mode config, the three field writers on a writer (the value's
  bytes appended), the statistics' listener (its invoker gets the functor,
  place, event and amount), the pool lookup on two pools, the allocation's
  name. A row with two arguments swapped makes a thunk the entry check agrees
  with but the real function does not.
Negative cases, each of which must be rejected: spec rows with two
parameters in each other's places (the config child's table and key,
malloc's allocator and size, the rule base's rule and type, the message's
second and third parameters, Invoke's name and result, free's allocator and
memory, profile assign's destination and source: the generator refuses
each), a cleanup "0x10"; libraries made from wrong re-kit rows
(0xF6B10's table and key registers exchanged, the spec following them: the
real lookup finds nothing; w<unsigned char> popping 16: the exe pops 20;
value_exists' key in EDI: the real one reads ESI); and the built library
checked against rows with malloc's allocator and size exchanged. The
self-test also runs the same check on the library linked at
another VA (the arena with two blocks swapped, 0.3).

What is caught and what is not. Caught by the self-test: a spec parameter in
another's place (the generator), a wrong cleanup in
abi.tsv (the exe's `ret`s), a thunk that does not follow its rows (the entry
check), and a wrong re-kit location for the functions run for real (the
config's child and has, the three writers, the statistics' listener, the
pool lookup, the allocation's name). Not caught by it: a re-kit row whose
location is itself wrong, role and all, for any other function: the thunk
and the check both follow the row. For Research's other functions (malloc,
the rule base's constructor, show_parametrized_message, Invoke,
register_cook) check_research_026g.py runs the real ones or reads their
arguments where the game does; for the asm patches' functions, their own
Unicorn checks, once they call the library.

**The first users.** The library has 33 functions: the 11 Research calls
and the 22 the artefacts, weapon camouflage, weapon decals and upgrade
preview patches call directly (weapon_table calls none: its one game
transfer is the tail jump to set_target 0x2845C0, XMM arguments). Research's
C calls the library for all 11 (its inline-asm stubs and thiscall casts are
gone); its built code changed, its behaviour did not: check_research_026g.py
passes every case as before (the hooks, the cook and rule through the game's
own register_cook, constructor, config look-ups and field writers, the
slots driven through the game's own callers, the invoke and the messages
with their arguments where the game reads them). The rows this needed were
appended: show_parametrized_message 0x2375C0's three message parameters,
malloc_impl 0xE4F90's result, and the pool lookup 0x2E58B0, the artefact
effect 0x313350, the allocation's name 0x420789 and query_resources 0xE5B60
in full. The asm patches still call by hand; moving them is a follow-up
(README, the library's section).

### Medical consumable activity (patch 77)

`consumable_activity` is a Rust presentation hook before the native quick-slot
update (0x23B7A0). `vostok::QuickSlotActivity` reads the live local player's
mapped item. Only the medkit primary vtable permits reading medical state.
Inactive/dead, waiting for the native use delay, and active are distinct states;
waiting and active each carry their remaining milliseconds and skill-modified
duration. Waiting uses modifier 33 with weight 1, active uses modifier 34 with
the medicine's skill weight, matching native set_active.
No inventory, simulation timer, or snapshot is modified.

The HUD receives `set_quick_slot_activity(slot, phase, remaining, duration)`.
QuickSlots owns the combination of that snapshot with the native slot descriptor:
an exhausted stack retains its icon during its remaining delay/effect, and is
removed when the native effect ends. Waiting maps to the existing gray icon and
filled cooldown sector. Active displays only ceiling seconds in the native
countdown field; no custom outlined ring is added. Artefacts retain their
native countdown/cooldown behavior. No wall-clock timer runs in ActionScript.

Phase 3 (patch 84, `drug-interrupt.md`): a drug ended with time left
(set_active(0) leaves +2ACh/+2A8h; a spent one has both 0) that the hook saw
in use at its previous update. The hook keeps per quick slot only the last
seen state (idle, the drug in use by its address, or stopped with the local
player's simulation time +324h when first seen so) and sends 3 for 1000 ms of
that clock, then 0; never for a drug not seen in use (a previous life's, a
late join's), and in use again after a rollback that took the hit back.
QuickSlots keeps the exhausted stack for it and the renderer tints the slot's
own icon red (ColorTransform 1, 0.3, 0.3) where phase 1 dims it.

Phase 4 (patch 180, Oxygen Rush; the owner, 2026-11-23: "the number countdown
should become blue", "similar blue to spring activation", "since both are for
speed"): the slot's item is an oxygen tank (OXYGEN_TANK_VTABLE) of a living
holder whose boost word (+294h) is on at the holder's stamina clock
(`technical::oxygen_rush_on`, the end `oxygen_rush_tick` clears). The movie keeps
the native slot as the game fills it (its `timer`, the tank's air seconds, from
the item's vtable +48h at update_quick_slot 0x23A265) and draws only that
countdown in `Colors.SPEED_BOOST`, 0x9CD8EE, over its own black shadow and in a
glow of `Colors.HUD_BLUE` (0x079DD5, the hud's text style "blue"; GlowFilter alpha
0.6, blur 6, strength 1.5). 0x9CD8EE is that blue mixed 60 % with white: the
saturation (0.35) and value (0.92) of the hud's own green (`Colors.GREEN`, its style
"current"). Until 2026-11-26 it was the Spring artefact's activation glow, 0x0066FF
(`fx/artifacts/human_spring`'s light, 0, 0.40, 1); the owner: "this blue is a bit
too on the nose", a flat fill not in the hud's style. Phase 0 gives the countdown
its own colour and filters back. Nothing new is saved.

### Lobby weight explanation

`weight_ui_026g.c`/`.asm` live in the linked `weight_ui.code` and
`weight_ui.state` arena blocks. The jump at 0x22110F saves the machine state,
reads the current lobby's player stamina config, replays `mov eax,[esi+108h]`,
then continues at 0x221115. The call at 0x2222EB replaces only the lobby weight
GFx invocation: the original movie arguments supply current and modified maximum
weight; `engine_apply_modifier` (0x2D5AE0) on `profile + F4h + kit * 704h`
supplies modifiers 26, 31 and 32, matching the stamina calculation. The profile
equipment helper at 0x2F7660 cannot accept these indices: its unchecked item
switch crashes with equipped gear, now covered by the native regression check.
The callback gains movement/spending fractions and sprint state
(0 permitted by weight, 1 blocked by weight, 2 blocked by Heavyweight).
It also gives the kit's own movement-speed modifier (the raw float of index
4: the skills) and whether Bear Arms (modifier 62, additive) is on, for the
speed shown beside the weight (`data.md`, "The kit's movement speed").
And the carry limit's parts: the menu's base limit (+3118h), the kit's floats
of modifiers 5 (skills) and 26 (Packrat) (`data.md`, "The carry limit by
source"): ten arguments in all.
It retains the original two arguments if the config is unavailable or invalid.
Before the weight, in every case, it calls `root.set_kit_modifiers` with the
selected kit's 68 floats by index (the skills' sums), for a weapon card's stats
in a match while Alt is held (`alt-weapon-stats.md`).
The shim preserves registers, flags and floating-point state and returns with
the original `ret 16` convention. `check_weight_ui_026g.py` executes both hooks,
the original callback and kit evaluator; `data.md` records the formula evidence.
No gameplay calculation or release revision changes.

### Knowledge database link

The lobby's Knowledge database button keeps its confirmation dialog and native
`go_to_knowledge_base` callback (0x28CAB0), but opens
`https://026g.skhid.link/wiki`. `KNOWLEDGE_BASE` replaces the fixed URL prefix at
0xA0A7A8 and NOPs the two `strcat_s` calls at 0x28CBA3/0x28CBB7 that appended
the old support site's language and path. Their argument pushes and cdecl stack
cleanup remain paired. ShellExecuteA, `AL=1`, and `ret 4` stay unchanged. The wiki
uses browser language selection and its own language switch. No new code arena
is needed for these constant-data/in-place removals. `check_knowledge_base_026g.py`
executes the original and patched callback in every game language, capturing
the browser call and checking its URL, arguments, preserved ESI and stack.

### Weapon detail cards

`weapon-details-ui-1.json` copies each weapon's existing configuration values
into non-comparable UI properties 138–159; it changes no simulation parameters.
`WeaponDetails.as` reads those values for inventory and shop cards. The compact
card replaces the ambiguous distance row with the full-damage distance and the
minimum-damage distance/fraction, and adds base reload time. Holding Shift adds
draw/holster time, zoom, stamina damage, hip spread where specified, recoil,
spread/recovery and sway. Wear rates and reliability are deliberately excluded.
Weapon-local modifiers are included; profile gear and skills are excluded, but
while Alt is held (`alt-weapon-stats.md`: the harness checks it, with an aim-time
roll on a 0.2 s weapon, `0.2 -> 0.196s`).

Recoil and spread are not labelled degrees: the native recoil loader at
0x331840 divides horizontal config values by 21.48 and vertical values by
63.735. The dispersion loader at 0x330EE0 copies growth and recovery rates
directly, as the breath loader at 0x2DEBC0 does for amplitudes and period.
The UI reports each weapon's own base recoil/spread/sway values, named in each
language's own recoil, spread and sway words (the stock dictionary's: Russian
отдача, разброс, раскачивание). Vertical (initial upward) recoil
shows `[min_top, max_top]`; horizontal (initial sideways) recoil shows
`[min_right - max_left, max_right - min_left]`, matching the engine's independent
right-minus-left draws. Variability is the standard deviation: upward range
width divided by `sqrt(12)`, sideways `sqrt((right_width² + left_width²) / 12)`.
These describe the initial shot impulse before accumulation and recovery.
Signed sideways ranges stay neutral; lower variability compares as better.
Upward ranges compare as better only when both endpoints are no higher and at
least one is lower, using displayed precision; crossing ranges stay neutral.
The values are relative configuration units, not degrees.
An early AK-74M = 100% benchmark was removed because it looked like a
weapon parameter and obscured the actual values.
Missing detail metadata retains the original distance row. Native card layout
owns resizing, and lobby positioning is refreshed when Shift changes its height.

Focused check: `scripts/weight-ui/check_ui.sh <lobby.swf> <output-dir>
scripts/weapon-details/WeaponDetailsHarness.as DETAILS` exercises native card
expansion/collapse, comparison colors, translated heights, base values and old
content fallback. In every language, compact and expanded, and beside the widest
values of the live weapons (MSBS: -0.58…0.58, 1.98…2.2), every label is one line
ending left of its value and every heading one line, with 5% of the width to
spare (Ruffle lays out the embedded Calibri close to, not exactly as, Scaleform);
each miss is printed as a `DETAILS OVERFLOW` line. A label that would not fit
wraps before its value rather than under it (`LabelDiffIndicator`), the row
taking the lines. The existing weight harness also checks the shop constructor.

Weapon detail rows use the complete `weapon_compare_mc_8` symbol through
`ItemDetailsView` (a round's card too, `AmmoDetails`), including its `HintDiffIndicator`, embedded-font fields,
transforms and original row spacing from `ItemCompare`.
An initial dynamic `TextField` copied from the empty description rendered with
tiny black fallback text in Scaleform despite looking legible in Ruffle.
An intermediate fix still overrode the original gray/bold labels, gold numbers
and column geometry. `LabelDiffIndicator.setDetailText` now follows the original
formatter and only substitutes the read-only value string and hides bars (these
base fields have no comparison ranges). Native unit spacing is retained; long
notes wrap at the original columns. The harness compares font, size, boldness,
alignment, color, global text scale, columns and row spacing against the card's
original rows, as well as checking value and frame bounds in every language (the texts are
`st_srp_weapon_*` and `st_srp_unit_*` dictionary keys, localization/README.md).

Headings and the Shift hint are separate caption entries,
rendered with native embedded-font fields by `WeaponDetailCaption`; headings
have brighter, larger text on a near-black divider band, while the Shift hint is muted gray.
Only numeric entries use the stat-row formatter. Comparison cards reserve the
larger of each pair's wrapped label heights. Missing `from_the_hip_multiplier`
now displays 1x (including Kiparis), matching the loader's 0x330FE3 branch to the
1.0 constant at 0xA70884, rather than omitting the row and shifting every later
stat. The harness verifies matching row positions and caption contrast as well.
Compared weapon cards also reserve the larger natural header height, including
wrapped optics descriptions, so their original and added stats align. Returning
to a single card restores its natural header. The redundant "Weapon modifiers
only" note is omitted. Early comparison resize events wait for the three bonus
list containers as well as their data providers before laying out the card.

Each stat has a stable property id and an explicit comparison direction. Higher
damage/range and recovery rate are better; lower times, recoil, spread and sway
amplitudes are better. Zoom and sway period are neutral traits. Draw/holster,
damage-floor distance/amount and horizontal/vertical sway have separate rows so
one value cannot inherit another value's color. The native row formatter supplies
red/green; equal displayed values retain the original neutral color (comparison
scores use display precision, avoiding float-noise differences).
Holding Ctrl suppresses comparison colors and difference bars in both original
and added card rows, independently of Shift's expanded view. Releasing Ctrl
restores comparisons without changing values. The harness covers both key orders
and restores both original and added colors.

Audit of all 83 weapon configurations: none of these displayed parameters is
constant across every weapon. The minimum damage fraction is the closest: 60%
for 82 weapons, 80% for Winchester 1894. No varying stat was removed as a constant.

`WeaponDetails.read` applies only `item.modifiers` (already containing defaults),
never the profile, gloves or other equipped items. Property 24 scales both
falloff distances by `max(0, 1 + sum)`; property 114 scales weapon reload time by
`max(0, 1 - sum)`. The opposite reload sign is explicit in weapon modification
2040..2044 and defect 3040: the UI calls a reload improvement positive while its
config change to `parameters/reload_time` is negative. The native type-2 operator
at 0x358010 sums percentages, clamps `1 + sum` at zero, then multiplies the base.
Values are copied before modification and comparisons use the resulting values.

Recoil modifications 2080..2084 and defect 3060 once targeted
`max_first_shoot_*` / `*_queue_shoot_*` fields, absent from current weapons'
recoil blocks (`find_modifier_target` 0x2F1430 returns null for missing paths;
the cook skips them at 0x2F1ABF). The content edit (`weapon-rolls.md`) retargets
them to the six keys recoil loads at 0x331840 (`min/max_top_recoil` and the
left/right ranges, type 2), and the card's kick rows show the change. A base-dispersion
upgrade (property 2: 2020..2024, -2..-10 %, type 2 on `dispersion/base_dispersion`) works in
stock: the weapon's constructor loads `dispersion` from the cooked config into weapon +3D8h
(0x330EE0 at 0x2DF1E7, the root the recoil loader reads), and get_static_dispersion 0x331220
puts it in every bullet's spread, fully aimed too (get_dispersed_bullet_direction 0x2E1D50:
static + dynamic x k), and in pellet spread (0x2E2120). It does not change a shot's bloom
(one_shoot_dispersion_amount), the stance's part, growth or recovery. The scope's
separate view FOV does not change the explicitly labelled base aim-zoom parameter.

### Artefact score (patch 80)

`artefact_score` (Rust, `vostok::ArtefactPickup`) is a lohook at 0x31C810 in
`artefact_container_core::use_execute`, after the collection time and before
`transfer_artefact` (`lea eax,[ebx+108h]`, 6 bytes; EBX the user, EDI the
container). It reads the user's artefact slots as `inventory::take_artefact`
0x2FC850 is about to search them ([inventory+168h] the first slot, byte
[+16Ch] how many; an empty slot holds 0): an empty one, Free; none, Full (the
game then replaces the first slot's artefact, 0x2FC897, as before). Free
counts event 16 for the user's place [player+114h] and kit [player+115h] in
the statistics of [[container+54h]+18FA8h] (+8 the shared ones, a place's
record 1F8h, events[28][3] u16): the cell + 1 with no bound, then
`notify_listener` 0x2F5D40 (place, 16, 1) when the listener (+31A0h) is set,
exactly as `on_artefact_taken` 0x2F55F0 counts event 5 after the transfer.
No statistics handler (0 before start_match and after finish_match), or a
place or kit that is no record's: nothing, as the game counts nothing then.
0.26g counts event 16 nowhere else (its finish_match 0x2F4CF0 counts 11, 12
and 27; no `inc` of a +60h..+64h cell in .text), so srp reuses it.

Simulation: the count is in the world's statistics, so every client of a match
must run it (a release's revision; the session refuses older replays). No
state is kept between hooks: a rollback re-runs the same pickup on the same
slots. `check_artefact_score_026g.py` runs the installed hook to the push after
the site on made-up objects (Free, Full, no slots, no listener, no handler,
places and kits out of range, the wrap), the game's own event 5 count on the
same statistics (the same indexing), and take_artefact's own search to its
two branches on the same layouts.

### Battery progress (patch 92)

`battery_progress` (Rust, `vostok::statistics`) holds on a battery, for each
carrier, 2 points (40 hundredths of event 6, weighed 5) for each 10 m the
battery comes nearer the carrier's team's container than it has been in its
life, and pays them when the battery is put into that team's container
(`battery_credit.md`). The game's own measure (`victory_item_event_manager`
0x334810: the projection on the line between the containers,
`nearest_positions`, credited to `carried_distances` at events only) resets a
team's nearest whenever the other team touches the battery, which two enemies
passing it would farm, and the delivery shares depend on that reset; so the
patch keeps its own. The game's 100h-byte record has no byte free that every
game keeps, so each battery's life (a byte per team: 0 untouched in the life,
else the steps + 1; the steps held per cell, place x 3 + kit, as the game's
`carried_distances`) is the patch's own state, the ten of one manager's
records (keyed by the address of its first), and it travels in the world
after each record.

- `battery.carrier_tick` 0x2DAAD3 (`base_player::tick` after the held object's
  tick, `mov ecx,[esp+10h] / push edi`, 5 bytes): EBX the player. Its held
  item [+128h] must be one of the rule's items ([manager+0A38h]+110h..+114h,
  index i, record +20h + i x 100h); its team is the options' ([manager+0A3Ch]
  + 45FCh x place + 45ECh), its place and kit [+114h]/[+115h]. Both teams'
  bands (the 3D distance from the transform's position [+40Ch+30h] to
  [manager+0A20h] and [+0A2Ch], over 10 m, at most 254) become the nearer of
  the kept and the current; the steps the carrier's own team's band came
  nearer are held for its cell. No count, no listener: nothing shows. The
  first carry of a life sets both bands and holds nothing.
- `battery.delivered` 0x334CEA (on_event's put-in after the shares and the
  record's reset, `mov [ebx+0F8h],eax`, 6 bytes; EBX the record, ESI the
  manager, EAX the putter's team, its [esp+8] from 0x334CC5): every held cell
  of a place of that team is counted its steps x 40 of event 6 (the place's
  record at the shared statistics, the manager - 2760h) and told to the
  listener as patch 80 counts; the other team's are dropped; the life begins
  again. `battery.match_start` 0x334999 (start_match once the containers'
  positions are kept, `mov eax,[esi+0A38h]`, 6 bytes; ESI the manager): every
  life begins again.
- `battery.save` 0x334F66 (serialize after a record's first_finder, 10 bytes;
  ESI the record, EDI the writer) writes the life with w<u8> 0x1F3DE0: the
  two progress bytes, a count, then each held cell's (cell, steps) in rising
  cell order; `battery.load` 0x3350D0 (deserialize after first_finder, 6
  bytes; ESI the record, EDX the reader, EBP the manager) reads it within the
  reader's size, a new life without it or for a life no game writes. The
  server's decoder (`VictoryItemStatus::progress`, `::held`) reads them.

Simulation: the payment and the lives are in the world's statistics, so every
client of a match must run it. `check_battery_progress_026g.py` runs the five
hooks in the patched exe on made-up objects (a relay paid at its own team's
delivery, steps dropped at the other team's), and the game's own serialize and
deserialize of two records with the hooks inside.

### Per-weapon counts (patch 165)

`weapon_stats` (Rust, `vostok::weapon_stats`; the table's type and wire form are
`srp_validate::world::PlaceWeapons`, `crates/srp-validate/src/world/weapons.rs`) counts per place
and weapon what the statistics count per place and kit, and four things they do not; the research
and every site's proof are in `kill_weapon.md` (sections 2 to 4). Its state is one table of the
shared statistics counted (keyed by their address): 20 places of at most 16 entries, in rising dict
id, "no weapon known" (dict id 0) first; a weapon past a place's fifteenth is counted as that.

- `weapon_stats.killed` 0x26DA00 (the handler's on_player_killed, vtable 0xA0755C slot +0, 9 bytes;
  ECX the handler, the site's ESP its 17 arguments): a death for the victim's place and the item in
  its hands, always, as event 2 (0x2F4F4E, 0x2F4FA4); a kill for the killer's place and the damage
  source's dict id (+10h) when the killer is a place, not the victim, of the other team, as event 0
  (0x2F5028..0x2F5084), a headshot with it (+38h, event 15), the distance between the two positions
  the call carries (+18h, +28h; none for the zeros of a killer with no player), and what the killing
  bullet (+44h) keeps: through cover when its `m_change_trajectory_count` (+84h) is over its
  `m_ricochet_count` (+88h), by a ricochet when that is not 0 (patch 67's reading; not for the
  stock, +3Ch).
- `weapon_stats.hit` 0x2DA10C (generate_hit_event before the handler's on_player_damaged, 6
  bytes; ESI the victim, EDI the attacker's player or 0, EBP the bullet or 0, EBX the victim's
  place): for an attacker that is a place of another team than the victim's, the pain (the frame's
  +30h, what the damage record adds) for the bullet's weapon (`[[bullet+0Ch]+25Ch]`, none without a
  bullet), and a hit when the statistics count one (the flag +38h, no stock hit +34h: 0x2F5493).
- `weapon_stats.fired` 0x2D7843 (on_fire before on_player_weapon_firing, 9 bytes; ESI the player
  + 110h): the bullets (the site's ESP+14h, a word as the statistics add it) for the item in the
  shooter's hands.
- `battery.carrier_tick` 0x2DAAD3 (base_player::tick, the site of patches 92, 109 and 111; order
  5): a live player's (+33Ch) tick, 50 ms, for the item in its hands.
- The item in a player's hands: its held object (+128h) when one of its inventory's 23 slots holds
  it (a slot holds the object + 10h), by that item's dictionary entry (+25Ch, its +0 the dict id).
  The held object is only compared: a battery, which no slot has, is no weapon known.
- `weapon_stats.made` 0x2F4BC1 and `weapon_stats.reset` 0x2F4C31 (the shared statistics'
  constructor and their reset between matches, `mov [edi+31C0h],ebx` in both, 6 bytes; EDI the
  statistics): the table begins, empty, where the records are zero.
- `weapon_stats.save` 0x2F5BD0 (serialize's epilogue, 5 bytes; ESI the statistics, EDI the writer)
  appends the block with `buffer_writer::w` (0x7AC10, `engine_append_packet_bytes`) while the
  statistics are counted; `weapon_stats.load` 0x2F5C83 (deserialize with its tail read, 7 bytes; EDI
  the reader, whose bytes are the statistics section alone, 0x2D2AEE) takes what follows the tail:
  a block that reads is the table; none, or one that does not read, leaves the statistics uncounted
  and the game writing none until their next reset.

The block (after the 11-byte tail; `snapshot_rules.md` 3.5): `u8 version 1`, `u16` the bytes after
it, then for each of the 20 places `u8 n` and n entries of 30 bytes. 23 bytes with no entry, 9623
at the most (20 places of 16 weapons), some 2.5 KB with five weapons a place: a world of 11 to 14
KB of its 0xF000 (61440) byte buffer becomes 14 to 17 KB, and the largest world seen (0x818A, the
10v10 of section 3.66) 43 KB with every table full.

Simulation: nothing a match plays out changes (no `simulation_changes.tsv` row); the world's
bytes and hash do, so every game of a match must run it. `check_weapon_stats_026g.py` runs the
game's own on_fire and generate_hit_event whole, generate_killed_event's handler call from its own
frame, base_player::tick's site, the statistics' constructor, reset, serialize and deserialize in
both exes (every register and byte of the game's the original's; the table after the tail; each
place's weapons adding up to its record; a rollback, a second game and a world without the table).
**Not run:** a game.

### Free for all (patch 142)

`free_for_all` (Rust, `vostok::respawn`, `vostok::ui`) lets a player have a team of his own (srp's
free-for-all, mode 8: 4 + his place; `ffa.md`). PROVEN in the exe (ffa.md, "Why two sides are the
limit"): the respawn tick 0x316820 batches due players into two stack vectors by team,
select_respawn_points 0x3171D0 indexes the point groups (team 0, 1, 2) by that team, and a
resupply zone serves its own team or team 2 only. The rest of the team code compares teams for
equality.

- **The mode number 8** (PROVEN, 2026-11-11: every read of `mode.mode` in the exe). The config key
  "mode" (0x9FF2FC) has 15 references; two read the number (the same key twice, `mode.mode`):
  game_world_ui::initialize_match 0x234D1C..0x234D31 (into the hud's +20h, and to the movie as
  `root.set_game_type`, 0x234D6B) and the quests' 0x2A3620..0x2A362F (a local, [esp+18h]). The
  others read `mode.match_making_params.map_name` (0x218F0B, 0x27B054, 0x2C67A6),
  `mode.ui.loading_screen_id` (0x22048E), `mode.name` (0x2C9C87), `mode.rules` (0x2CC34D),
  `mode.parameters.*` (0x2F24D5, 0x2F3D28, 0x314821, 0x31602A, 0x316765, 0x317E1B), and a
  collision geometry's own "mode" (0x2F8D04). Every use of the number is a compare for equality:
  the hud's +20h at 0x234D73 (2, 3, 4, else on to 0x234E71), 0x2385D8 (2, 3), 0x238CC9 (3),
  0x23B339 (the welcome: 2, 3, 4; 5 in patch 53's stub), 0x23B3DE (4); the quests' local at
  0x2A36B5, 0x2A3AD9 and 0x2A3BED (2, 3; the jump table at 0x2A36AA there is indexed by the
  quest's type, not the mode). No jump table, array index or bound takes it: 8 goes every "else"
  way, as Research's 5 does. The results screen's `game_mode` (0x29B7BE) is the server's byte,
  given to the lobby movie as it is.
- `respawn.due_team` 0x3168CE (`lea edx,[eax+eax*2] / mov eax,[ebp-10h]`, 6 bytes; EAX the
  team): a team of 2 or more becomes 0 for the vector index. No match mixes teams 0/1 with
  others, so the first vector then holds only free-for-all players.
- `respawn.select` 0x3171DC (`mov edi,[ecx+eax*4+194h]`, 7 bytes, after the frame and pushes; ECX
  the rule, EBP the frame: +8 team, +0Ch due, +10h living, +18h time, +1Ch chosen): when the first
  due player's team is 2 or more, every due player in order gets a point of the team-2 group
  (+190h, count +19Ch, 38h each; the first 128, every Free for All map's whole group: the survarium crate's map test holds them to it; the rule's own arrays have no bound, the cook allocates 1A8h + 38h a point, 0x2C6910):
  - a point's rank is the squared distance from its position (+8h) to the nearest living player
    (his simulated transform's translation, player +43Ch: what 0x2F4800 measures from, through
    the collision object's getter 0x1F17C0) and to the nearest point given before at this tick;
  - a point passes when it is not given yet, no given point is inside its enemy radius (+34h),
    and 0x2F4800 is true for his own team and the living players;
  - every passing point enters the choice in map order, without distance weighting. The index
    is `mix(time + place * 0x9E3779B9) mod count`, wrapping u32 throughout: xor-shift 16,
    multiply 0x7FEB352D, xor-shift 15, multiply 0x846CA68B, xor-shift 16. This avoids the
    former three-farthest edge bias and tick-modulo cycles at regular respawn intervals;
  - with no passing point, use the same mix among the five best-ranked points
    (or all points on a smaller map; equal ranks by point index).
  Points are pushed with 0x3174C0; exit `done` 0x317354, the function's epilogue (ret 18h). The
  points' ally/enemy zone checkers (+28h/+2Ch) are not consulted. Every game computes the same:
  the inputs are the world's (positions, the rule's points, the tick's time, places), the code is
  the arena's (one build for every game of a match); selection mixing uses wrapping u32,
  and distance arithmetic is single precision
  subss, mulss, addss, minss and ucomiss only (the crate is built for pentium4: no x87
  arithmetic, no fused multiply-add; read in the linked code), each rounded as IEEE 754 says
  under the thread's MXCSR, the one the game's own clear test runs with at the same place.
- **Never the last two** (the owner, 2026-11-15; ffa.md "Never the last two"): the selection
  leaves out of the pool, and out of the fallback's five, the two points the player last spawned
  at, unless no other point is left (a map of two points or fewer). The history is each place's
  last two indices of the team-2 group, the patch's free-for-all state, and the world's:
  - nothing the game keeps names the point (PROVEN, 2026-11-15): spawn_player 0x316DA0 sets the
    place's respawn time (+138h + 4 x place) to -1, calls the player's vtable +1Ch
    (base_player 0x2DAC00: alive flags, times +324h/+328h/+344h/+358h, set_transform 0x2DAB70 to
    the point's position and rotation, the input reset at +32Ch/+330h, the body parts, stamina)
    and, with a protection, sets the damage model's +32Ch to time + the point's +20h ms (the same
    500 ms on every team-2 point) and +330h to 0; then vtable +20h(1). The respawn rule's own
    serialized state (0x316F10: base 0x316C90's mask and times, the seed +1A0h, two checker bytes
    a point) has no player in it either. A position the player walks away from and a protection
    end shared by every point do not identify it;
  - so the patch carries it: `respawn.save` 0x316FB8 (player_respawn_rule_core::serialize's end,
    `pop edi .. pop ecx`, 5 bytes, then `ret 4`; EBX the writer) writes srp-validate's
    `SpawnHistory`, 40 bytes (for each of the 20 places its latest point and the one before, 0FFh
    none), with the game's w<u8> 0x1F3DE0, in a free-for-all only (the options' tag 3);
    `respawn.load` 0x317038 (its deserialize's end, `pop edi .. pop ebx / ret 8`, 7 bytes; ESI
    the reader) reads them back. So the 40 bytes sit in the rules section between the respawn
    rule's points and the kd stats (snapshot_rules.md §2.3), where the server and patch 87 read
    them (srp-validate `ModeRule::FreeForAll`);
  - `respawn.entered` 0x316BC0 (the rule's on_player_entered_match entry, `movzx eax,byte
    [esp+4]`, 5 bytes; vtable 0xA16084 +20h, called at a tick's entry by game_world_core
    0x2D2021): the place's history empties, so a new player (or one back) starts with none.
- **No resupply hooks.** The maps a free-for-all is played on have no ammo crates (content edit
  `no-ammo-crates-1`, the owner, 2026-11-12/13: "there should just be no ammo crates"), so
  resupply_zone_core's can_use and use_hint (0x2F8080, 0x2F80C0) are the original's: the patch's
  former two sites there (0x2F8086, 0x2F80C6) are gone.
- **The kill target.** `static_info.options_read` and `replay.options_read` (after patches 65,
  86, 83 and 88 in the chains): srp's block after the options ("SRPX", then `{tag, len, bytes}`)
  holds tag 3, two bytes, `kills_to_win` (u16, never 0) in a free-for-all only. With it the
  patch's state is a free-for-all's (the target, the options' places), else another match's.
- **The hud state** (PROVEN): the hud (game_world_ui) holds at +24h..+2D8h the state the rules fill
  each frame (game_world::tick 0x1F7F7A..0x1F7F90: its first byte the place of the network client's
  player (+4: the local player, in a replay the one the camera is on, as is_player_current 0x242A40
  reads it, `REPLAY_REATTACH_THUNK`), 0FFh none; then game_world_core::fill_match_hud_state 0x2D36B0
  calls each rule's slot +44h), which update_ui hashes (0x23B2D2) to see a change. The kd rule
  (0x323980) fills +98h + 8 x place (kills u16, deaths u16, in the match u8) for its
  record count (20 with the growing-roster patch); the time rule (0x267B10) +4 (whole seconds left in process, 0 once over) and +138h (1
  while it waits or counts down). The state is never cleared after the hud's constructor (0x233680),
  so only the match's places are read.
- `player_icons.update_start` 0x23AA10 (after patches 65 and 83): the hud movie is told
  `root.set_ffa_progress(own, top, target)` (three GFx uints, Invoke 0x511600) when the movie or
  the numbers are not the last told, and again while the movie does not take it: own the viewed
  place's kills (0 without one), top the most of the match's places. `hud.initialize_match`
  0x234880 (after patch 113) forgets what was told: the next frame, after initialize_match set
  the hud's game type, tells it again.
- **The messages.** `game_world_ui.welcome` 0x23B36A (after patch 88; EDI the hud): mode 8 has no
  welcome text (0x23B339's compares, patch 53's stub), so the hook shows the dictionary's
  `st_start_match_welcome_message_8` (translate_text 0x1FF0F0), its `%1$s` the target, by the
  movie's `root.set_parameterized_message(text, 21h, 14h, 6000)`, as the game's
  show_parametrized_message 0x2375C0 invokes it for a key. The end is seen in the hud state at
  `player_icons.update_start`: in play (not the pregame, positive time remaining), then a place at the
  target or the exact deadline: `st_finish_match_mode_08_winner_message` to the viewed place with the
  most kills, at least one (srp's `ffa_top_kills`), `..._loser_message` to another, once; a game
  that never saw the match in play is told nothing. The displayed seconds are whole
  (0x267B5F), so they are not used for completion: the HUD reads the core's time and
  owned time rule's state/start/duration (type 2, +148h/+12Ch/+138h), with the wrapping
  subtraction of rule_completed 0x318360. Its roster count is read live through the
  match wrapper's options (+124h), the exact object late-join installation updates.
  This does not assume it aliases the client's options ([nc+1F1C48h]+0Ch).
- **The terminal KD standing (2026-11-12).** `kd_stats.event` hooks on_event's entry
  0x3237E0 (ECX the rule, ESP+4 event, +8 payload, +0Ch completed world time). For
  FFA death events (1), the safe Rust hook reads its record count (+1B0h; the
  growing-roster constructor fixes it at 20), inline KD
  records (+110h, stride 8), and owning core (+1B4h). Once the target is present,
  or the time rule is outside play, it returns through the original ret 0Ch at
  0x323861. Otherwise the full original handler counts the victim's death and an
  enemy killer's kill. The winning event finishes in full; later events change no
  KD counters. Those native serialized records are the only completion state, so
  deserialize 0x323910 restores both a pre-win world and a terminal world correctly.
  Other modes and other event kinds run the original handler.
- **The world check** (patch 87, `world_check::Match::of`): the game names its match's mode by its
  rule objects; a match with one respawn rule and no rule of a mode is a free-for-all's
  (srp-validate's `mode::FREE_FOR_ALL`: no rule between the respawn points and the kd stats).

Simulation: respawns are the world's, so every client of a match must run it (the
side is the profile's team, from the match options every game of the match has); the
hud's numbers and messages are the interface's. `check_free_for_all_026g.py` runs the hooks in
the patched exe: the tick's batching span, the whole select_respawn_points with the game's own
clear test, sqrt and push_back on made-up players and points (hand-made cases and 300 seeded
random matches against the check's own model of the rule), the zone functions' bytes the
original's, the options' two reads, update_player_icons' start with made-up hud states,
initialize_match's start and update_ui's welcome for every mode, the original beside. Not run
in a game.

### A bullet stops a drug (patch 84)

`drug_interrupt` (Rust, `vostok::drug`) is a lohook at 0x2D9CB1 in
`base_player::hit_impl` (0x2D9B90): `mov edi,esi / cmp dword [edi+40h],0` (6
bytes, replayed; the je at 0x2D9CB7 takes their flags), right after
`damage_model::hit_body_part` (0x2E5080) returned 1. It returns 1 when the
hit's damage, (1 - invulnerability) x hit+34h through the part's protectors
and armour (`body_part_parameters::hit_by_type` 0x329FF0), is above 0.0;
hit_impl leaves at once otherwise (no slow, no listeners, no death). EBX the
victim, ESI the `hit_info` (built by `hit_info::hit_info` 0x32B9F0: +1Ch the
hit type, +3Ch the time, +20h the damage source, +40h the weapon, +44h the
attacker's place). A dead, dying or fully invulnerable victim never gets
there (0x2D9BA3, 0x2D9BB0, 0x2D9BCB).

The hit type is `hit_type_enum`, the index of its name in 0x9257E0
(`survarium::hit_type` 0x304370, 0.21d 0x1E8DA3: ranged, blunt, slash,
explosive, toxic, radiation, fire, shock). A bullet's is its ammo data's +4Ch
(`ammo_data::load` 0x332440: `damage_type`, 0 when absent; try_pierce passes
`[[bullet+40h]+4Ch]` to `base_player::hit` 0x2D9A60): every 0.26g round has
none, so ranged; a weapon's melee data (weapon+53Ch) says blunt. The suicide
key's brain hit is ranged too (0x2D8C44). A bullet never hits its
`m_ignorable_object` (+50h, a player; 0x32D9DD).

For a ranged hit, each of the victim's 23 slots ([player+10Ch]+10Ch) holding
a drug (vtable 0xA1C79C, the game's medkit class, whatever folder its options
file is in) in use (+2B0h, set
from the press through the use time and the active time) whose
data/influences count (+288h) is not 0, the antitoxin apart (of its records,
+280h, those with an amount above 0 name `infection` alone: left in use, the
owner, 2026-11-20), gets `medkit::set_active(0, drug,
[hit+3Ch])` (0x33D390: AL, then medkit and time on the stack, `ret 8`; the
library's `engine_medkit_set_active`). That is the game's own end of a drug
(medkit::tick 0x33D7C1 for a dead holder, 0x33DA3C when the activity is
spent): it clears +2B0h; unlinks the drug_activity node +2B4h from the kit's
modifiers only when +2ACh is 0 and +2A8h is below the duration (the active
time began, 0x33D52B..0x33D583); tells the holder's listeners (0x2E5950)
and the match statistics handler ([world+18FA8h] vtable+20h, as at the press); zeroes the healed-so-far floats
(+284h); unlinks the tick node +268h from the world's list 6 (0x2D2DB0), so
no tick heals again; and unlinks its damage protectors (+294h, count +298h).
+2A8h and +2ACh stay as they were; nothing reads them while +2B0h is 0
(action 0x33D700 sets them again; patch 77 reads the flag first). The unit
was taken at the press (0x33D765). The painkiller (no influences, only a
ranged pain protection) is left running, and so is the antitoxin.

Simulation: hit_impl runs in every game for every hit, and the drug's state
is the game's own (serialized: `m_active`, `m_activity_time_ms`, `m_delay_ms`,
`m_applied_influence`), so a rollback, a late joiner and a replay agree; the
patch keeps no state. With 256 bullets or more, bullet_manager::tick
(0x321D10) runs bullets as tasks on several threads (0x3226F0), hits and all:
the stops take a `vostok::Lock`, since every drug shares the world's list 6,
and each reads +2B0h again under it (a second set_active(0) would unlink the
nodes again: the kit's drug_activity list emptied, list 6 with byte 0FFh).
`check_drug_interrupt_026g.py` runs the installed hook to the je on made-up
objects (set_active stubbed: each healing drug in use stopped in slot order,
in its use time and its active time; not a drug out of use, the painkiller,
another item, any other or unnamed hit type, no inventory; the replay's EDI
and ZF, every other register, the stack and the objects unchanged), and the
game's own set_active(0) in the original exe in the use time, the active time
and between them; and two bullet tasks on one holder, the second stopped by
the first between its look and the lock (patched exe, the game's set_active):
set_active once, both lists as the first stop left them.

The hit player's quick slot of the stopped drug shows red for a second of game
time (display only): patch 77's `consumable_activity` tells a stopped drug
from a spent one by the timers set_active(0) leaves, and sends phase 3
(section "Medical consumable activity (patch 77)").

### Names on the Tab map (patch 82)

`map_names` (Rust, `vostok::GameWorldKeys`) is a lohook at 0x25CD1C in
`game_world::on_keyboard_action` (0x25CD00), right after it took the input
world's keyboard (its vtable+24h, 0x79E40: `[input_world+24h]`, the platform
keyboard `create_devices` 0x3B82F0 made) and before it asks it for Tab
(`mov edx,[eax] / mov ecx,eax / mov eax,[edx]`, 6 bytes, then `push 0Fh`;
EAX the keyboard, EDI the game world's input handler, the hud at +4, as
`lea esi,[edi+4]` at 0x25CD30 gives show_player_list). The game world's
handler is given every key before the player's (priority 7 to 10, section
3.53), a held key every tick (the keyboard's process 0x3B9AF0, kind 3), so
each change of an Alt key comes with a key of its own, and while Tab is held
the hook runs every tick. It reads the keys' state only when the keyboard's
vtable is the platform keyboard's (0xA25478; its ctor 0x3B8BDC writes it):
`[keyboard + 4 + 4 x DIK]`, bit 80h, as `is_key_down` 0x3B8D00 reads it; left
Alt 38h (the game's names key, `render_name` 0x1F2DCD) or right Alt B8h
(`alt_is_held` 0x241200 asks both). The hud movie
(`[[[handler+4]+8]+108h]+4`) is told `root.show_map_names(bool)` when the
state or the movie changes, again at the next key while the Invoke answers 0.

The names: `update_minimap_players` (0x239420) gives each icon `player_id` =
the place of its loop (0..13h, 0x2395AC), and `initialize_match` (0x234880)
gives the Tab list's rows `id` = the same place (0x234FE4) and `name` (the
profile's name, `[%s] %s` with its clan tag, 0x235090). The movie keeps the
rows' names by place (`HUD.list_set_players` -> `Minimap.setPlayerNames`, the
Tab map's alone) and an icon shows its place's while the names are shown,
none for the local player (`is_local_player`). The Tab map is the Tab list's
(`SrvPlayerList.minimap`), which Blackout's forced Tab shows too since
2026-11-09 (`blackout.md`), so the names show there as in any match.

Checked: `check_map_names_026g.py` (Unicorn) runs on_keyboard_action from its
start to past show_player_list (0x25CD39) in both builds on a made-up input
world (the game's own getter) and keyboard (the platform vtable, the game's
own is_key_down asked for Tab): the registers, stack, frame and Tab byte the
original's; the Invokes at the first key and each change (left, right, both,
state bits other than 80h), a refusing movie told again until it takes it,
another movie told at once, none without a movie or with another keyboard's
vtable. `tools/actionscript/tests/TabMapNamesHarness.as` (Ruffle) the movie's
part. Not run: a game.

### Tab list cursor and friend requests (patch 86)

Written 2026-10-30; the rules are in `tab-cursor-friends.md`. PROVEN in the code, and both sites run
with Unicorn from the game's code (`check_tab_cursor_026g.py`). Not run in a game.

- **The keys.** `game_world::on_keyboard_action` (0x25CD00, the game world's input handler in ECX,
  priority 7, before the player's handler at 10) gets every key. It asks the keyboard for Tab at
  every key and gives the answer to `show_player_list` (0x2384C0, hud +0BAh). While Tab is down it
  then returns AL 0 at 0x25CF0D, so the player's handler still gets every key: Ctrl (crouch, hold,
  DIK 1Dh/9Dh) crouches with Tab held. The patch's lohook (`tab_cursor.key`) is on the first nine
  bytes, with no branch: `push ebp`, `mov ebp,esp`, `and esp,-8`, `sub esp,0Ch`. The arguments
  are at the site's ESP+8 (the key) and +0Ch (its kind). Its exit `taken` is the function's own
  `ret 0Ch` (0x25CF15), with AL set to 1. The list after a key is the key's own up or down for
  Tab, and hud +0BAh for any other key: on_keyboard_action asks at every key, so +0BAh is the key
  before this one.
- **The cursor.** `game_world_ui::show_cursor` (0x23A930: EDI the hud, a byte on the stack,
  `ret 4`) writes hud +2DCh. The game world's `on_mouse_move` (0x25D0E0, `setnz al` of handler
  +2E0h = hud +2DCh) then takes every move, so the player's look gets none. `set_pointer`
  (0x25D160, gw +4D8h) moves the hud movies' pointer. `on_mouse_key_action` (0x25CF60) gives the
  buttons to the hud's movies (0x2AF610, a GFx mouse event: 151h is button 0, 152h is 1, the
  right) and takes them. The kits show and hide the same cursor (`show_profiles_selector`
  0x2383B0, hud +2DFh), so the patch does not hide it while the kits are shown.
- **The movie's calls.** `game_world_ui::scaleform_callback` (0x233D30: ECX the hud, then the
  movie, the method's name, the GFx arguments and their count; `ret 10h`) compares the name
  against the hud's callbacks. The lohook (`hud.callback`) is on its first six bytes: `push ebx`,
  `push esi`, `mov esi,[esp+10h]`. Its exit `done` is the `ret 10h` at 0x233D73, which leaves ESP
  as it was at the entry.
- **The friend request.** The lobby's `add_friend_name` (0x28C150) gets the network client's
  messaging client (vtable 0x9FFB14 +44h, 0x21BD80: network client +1E58A4h, which is the lobby
  client +1E0h, then +1E56C4h). It checks the lobby connection (`[lobby client +1E55C8h]`, its
  connection's state at +0B01F4h is 0 or 4), then calls
  `messaging_client::send_important_message` (0x26AFB0). That function takes the messaging client,
  the target and the type byte on the stack, takes the text in EDX, and pops 0Ch. The patch does
  the same. The game's network client is reached from the hud: +18h the world, then +9Ch the game,
  then +53ACh the network client.
- **The places.** The match's options are `[network client +1F1C48h]+0Ch` (0x219990). The places
  start there, 45FCh bytes each: initialize_match 0x234EEF. A place's name is at +8 (64 bytes)
  and its clan at +48h. The count is at +577B5h. A row's `id` is its place, and a row's name is
  `[clan] name`. The friend list is the messaging client's vector at +0Ch (its begin) and +10h
  (its end), 5Ch bytes per friend with the name at +8. A3 07's reader (0x26C540) fills it, and
  0x26C4FF reads it.

### World check (patch 87)

Written 2026-10-31; the rules are in `world_frame_check.md`. PROVEN in the code, and both sites run
with Unicorn from the game's code (`check_world_check_026g.py`). Not run in a game.

- **The loads.** `process_dynamic_match_info` (0x27BFF0: EDI the network client, ESI the packet's
  reader `{begin, cursor, size}`) stores the generation (0x27C040), reads the flag, and loads the
  world with `game_world_core::deserialize` (0x2D0B70; the core `[EDI+1F1C40h]+1F8h`, the reader,
  1, 8; `ret 10h`) at two calls.
- **Unpacked** (the flag not 0): 0x8000 bytes of the stack (0x27C05E; 0xF000 since patch 98, section 3.66), a mutable buffer at EBP-24h
  `{allocator 0, begin, capacity 8000h, size}` (0x27C06D..0x27C084), the codec of `[EDI+4Ch]`
  (vtable +4) into it, `mutable_buffer::resize` (0x7AB30) to its size, the packet's reader read to
  its end (0x27C0B7), the four arguments pushed, a reader at EBP-14h. The lohook
  `world_load.unpacked` is on the nine bytes 0x27C0D0..0x27C0D8 (`mov [ebp-14h],esi`,
  `mov [ebp-10h],esi`, `mov [ebp-0Ch],edx`), before the call at 0x27C0D9; it reads the world from
  the mutable buffer.
- **Raw:** the lohook `world_load.raw` is on the six bytes at 0x27C0FF (`mov ecx,[edi+1F1C40h]`,
  the target of the `je` at 0x27C053), before the pushes and the call at 0x27C111; the world is
  the packet's reader from its cursor to its end.
- **The exit `refused`** is the handler's epilogue 0x27C1E0 (`lea esp,[ebp-30h]` restores the
  stack, the pushed arguments and the 0x8000 bytes with it). It skips the post-load steps
  (0x27C116..0x27C1DF) and, on the unpacked path, the buffer's destructor (0x27C0DE..0x27C0FB),
  which frees nothing with a null allocator. The generation stays stored: the match link is
  closed.
- **The leave:** `close_current_match` 0x27A790 (thiscall, the reason, `ret 4`; engine row
  `engine_close_current_match`) with reason 2, as match.md section 25 has it.

### World round trip: a resync always converges (every patch)

Written 2026-11-02; `check_world_roundtrip_026g.py` (Unicorn). The rule: a game that loads a world
and saves it at once writes the bytes it loaded, whatever it held before. A late join and a
resync load the majority's world (0xE8); a patch that writes a saved byte from this game's own
objects makes this game's next world differ from the others', and the server resyncs it until it
drops it. Rev41 did that: patch 85's record carried 28 bytes of the own kit a pick set aside,
written from each game's objects (`weapon_pickup.md`, the live desyncs of rev41).

- **What runs:** every patch site inside the world's load and save, with the exe's own code, in
  the order the game reaches them, over the bytes it owns in a recorded world.
  `world_load.unpacked` (0x27C0D0) runs over the whole world. In each place's state,
  `pickup.load` (0x2DB4CF) runs at offset 2 and `carry.load` (0x2DBAB5) at the last 32 bytes.
  Then each place's `pickup.save` (0x2DAF70) and `carry.save` (0x2DB47E) run with the game's byte
  writer (0x1F3DE0). Each hook must read as many bytes as it writes, and write the bytes it read.
  A patch log line saying the load is not this game's state (`NOT installed`, `NOT registered`,
  `NOT made`, `does not decode`, `FAILED`) fails the check too, because the game's own fields
  would differ after it.
- **Not run: the native codec** around those hooks (game_world_core::deserialize 0x2D0B70 and
  0x2D2770, serialize 0x2D2570; base_player 0x2DB490 and 0x2DAF60). It needs a live game's
  objects (the animation player, physics, items cooked from their configs), which no made-up
  world gives. Its fields are the game's own, and resyncs converged before the patches. So no
  native field is compared, and none had to be excluded.
- **Three games load each world:** two fresh ones (late joiners that saw nothing, with own
  kits of 30 rounds in each gun, 90 in its stack and condition 1.0, or 7, 13 and 0.5), and one
  that has loaded every earlier world in time order (a resync over its own state). A byte
  written from the game's own objects differs in at least one of them. The games are
  check_weapon_pickup_026g.py's made-up match, with every place's three kit players in the
  core's place table and a cook that makes any recipe.
- **Coverage:** every byte the build changes in a function of the world's codec must be in a
  site the check runs, or in `OWN_CHECKS` with the check that runs its round trip. The codec's
  functions are the re-kit names containing `::serialize` or `::deserialize`, plus the bullet
  loader 0x32BBC0 and the 0xE8 handler. A new patch site there fails the check until it is one or
  the other. The 15 sites in `OWN_CHECKS` fall into two kinds:
  - Bytes in a section that no decoder in this repository locates: carry.ground (objects),
    patch 75's lamp history and the bullet's quiet byte and ordinal (bullets), and patch 92's
    battery lives (statistics; modes 2 and 3 only).
  - No bytes of their own: world_load.raw (the same preparation), the first load's input and kit,
    and shared_statistics' constant count.
- **The worlds:** `worlds_026g/` holds 8 dumps from rev41's match 0x1c0ebd31 (41 KB): joiner
  world 140950 and the majority's 134600 at the same pick, a pickup waiting for its switch
  (714900), two picks of one recipe (713800), a departed donor (634100), an open drop (209650),
  carries (671550) and the initial world. They hold no names, sessions or addresses (checked).
  The whole match, 501 worlds, is in `private/live-worlds-1c0ebd31/` in the owner's checkout.
  Any `SRP_SNAPSHOT_DIR` dumps can be given as arguments.
- **The record is opaque bytes:** its version and size are what the exe's own save writes, so
  a new record version needs no change to the check. The one layout it knows is the corpus's,
  rev41's version 4 (48 bytes), read as version 6 writes it (`from_v4`). Bytes 1..20 are kept,
  since every version since has the same drop, picks and pending pickup there. The 28 bytes of
  the own kit set aside are dropped. Each pick gets the own-gun wear 0.75 (`V4_WEAR`). Rev41's
  record had no wear, and after the swap the world no longer carries the own gun, which is
  hidden in the cooked inventory that the world does not save. 0.75 is a condition no own gun
  of the check's games has (1.0 and 0.5), so a save that took the wear from the game's own gun
  would differ. Any other recorded version stops the check.
- **Results (2026-11-02):**
  - main with #1045 (record version 6, 28 bytes), all 501 worlds: every hook wrote what it
    read, in all three games (140 s).
  - Rev41's build (7b02040cc): 421 of the 501 worlds differ in each game. These are exactly the
    worlds whose record holds a pick, and every differing byte is in record bytes 20..23: the
    first set-aside block's tag, magazine, stack slot and count, written from the game's own kit.
    The fresh games also log 36 departed-donor picks as `NOT installed`, the other rev41 bug
    #1045 fixed.
  - The default worlds take 4 s after the 33 s build.
- `python check_world_roundtrip_026g.py <original survarium.exe> [WORLD or FOLDER ...]
  [--exe BUILT]`: with `--exe`, a built exe (for example, a release's) runs instead of this
  tree's build.

### Dropped-weapon pickup (patch 85)

The spec, the design and its evidence in full: `weapon_pickup.md`. The
addresses it rests on (Unicorn: `check_weapon_pickup_026g.py`):

- **The copy:** at `carry.client_death` (0x1F28E0) one query (0xE5B60) of
  the player cook's inventory request (41h, 0x9FD55C) from a profile copy
  (0x2F73F0, operator= 0x284D10) keeping the weapon slot and the ammunition
  slots; the completion a boost member callback (0x27D280, invoker
  0x202300). Never freed mid-match once registered or in hands (a bullet
  keeps raw pointers to its weapon item and ammo, +0Ch/+40h, 0x32BB27): only
  at its last holder's destruction (`player.destroy` 0x1F2100); re-used for
  its donor's next drop; an untaken one freed after base_player::remove(1)
  (`pickup.remove` 0x2DA790).
- **The record** (48 bytes, version 4) at `pickup.save` (0x2DAF70) and
  `pickup.load` (0x2DB4CF), before the held (0x2DB626) and pending
  (0x2DB796) ids and the inventory (0x2DB7D8): drop, picks, the pending
  pickup, the parked own kit (the server's count of own ammunition).
- **The registry** (core+18B4Ch, an inline buffer_vector of 255 at +18B58h;
  appended by bind_to_game_core 0x2E30F0 and the victory items 0x313F50,
  never erased, never saved or loaded): ids 195..254 reserved, three a
  place (slot 7's pick, slot 10's, the pending gun).
- **The command** at `carry.filter` (0x2D876F): the drop taken, the copy
  registered and made the pending object (+12Ch), m_need_to_select_animations
  (+33Eh) set as set_input does for changed actions (0x2D899D), so this
  tick's tick_animations (0x2D8F42) runs select_animations and
  tick_active_object (0x2D7650); fire (0x20) and reload (0x40) cleared from
  the applied actions (+330h, read by the weapon at 0x2E0E87) until the swap,
  after patch 78's filter.
- **The holster:** `pickup.tick_active` (0x2D7650's entry) puts back another
  pending object and the inventory's selected slot (+170h, inventory::action
  0x2FCB18); `pickup.switch` (0x2D76D0, once the held gun is ready to be
  deactivated) puts the gun in hands away as the native switch does
  (deactivate(1) 0x244860, forget_active_object 0x3919E0) before any slot
  moves, installs the copy (set_item 0x2FC620, remove_item 0x2FC680,
  set_user 0x2445E0, initialize 0x2449E0, activate 0x244610) and exits to
  0x2D7724. Never a forced swap: a gun put away before it is ready keeps
  intervals forget_active_object does not drop, whose sound events
  (0x297C50 -> 0x2981A0) read its cleared user (+8, 0x2E2EE0) at 0x298252.
- **A loaded record:** a held pick it does not name is put away (deactivate,
  forget) before its restore, so the reader (0x2DB662) and remove (0x2DA7FD)
  find no held object; the reader rebuilds the animation player
  (0x395B50) and activates the held object (0x2DB80D). A re-installed copy
  that was in hands here gets no weapon call of ours.
- **The crate:** `pickup.can_use` (0x2F809C), `pickup.use_hint` (0x2F80E4),
  `pickup.resupply` (0x2F81B8), `pickup.client_resupply` (0x2954EF): the
  native resupply (0x2FDC10) and check_resupply (0x2FDF50) see a 188h view
  with the own kit; the borrowed loaded stack refilled by the bags rule.
- **The bullets:** a record names its weapon by the shooter's slot (+254h,
  0x32C0B5) and the ammo's ordinal (0x2E26B0); the loader takes the slot's
  gun (0x32BDA1) and its ammo (0x2E2750). The quiet byte (+80h) is always
  written and read (`bullet.save_quiet` 0x32C148, `bullet.load_quiet`
  0x32BE12; natively only for multi-pellet ammo, so a rifle's record read
  with a shotgun in the slot went out of step), an ordinal past the loading
  gun's ammo is its none (`bullet.load_ordinal` 0x32BDBA).
- **The local client:** the ragdoll's gun at `carry.weapon` (0x2477C8; the
  copy's model box weapon+1810h -> +108h -> +0 -> +62B4h -> +108h, turned by
  Y(pi)); the prompt at `player_icons.update_start` (0x23AA10; the eye
  player+44Ch, a 2.2 m segment into the box padded by 15 cm, patch 78's ray
  0x24/2), `show_artefact_offer` with the name translated (0x1FF0F0) or the
  refusal's key; the command at `input_builder.end` (0x2421B0).

### The weapon kit (patch 68)

The rules and the layout: `weapon-kit.md`. PROVEN in the code, run with Unicorn
(`check_weapon_kit_026g.py`); not run in a game.

- **The cook:** item_config_cook::translate_query (0x2F1750) reads [ebp+40h] (the item's upgrade
  records' buffer_vector, which 0x2F2060 copies from the query at 0x2F1771) at 0x2F1799 and
  0x2F18D0 only, until 0x2F1F1F writes the local anew; its epilogue is `lea esp,[ebp-0A0h]`
  (0x2F2041). The code hook `weapon_kit.query_room` makes the call and takes A0h below the frame;
  the lohook `weapon_kit.query_records` (0x2F1776, `mov ecx,[ebp+38h] / mov eax,[ebp+44h]`, AL
  0x2F2060's answer) fills that room and points [ebp+40h] at it.
- **The upgrades to Flash:** 0x288180, after an object's `param` (SetMember through the
  interface's vtable +14h at 0x2882D8), at 0x2882E3 (`mov ecx,[esp+48h] / mov eax,[ecx]`, before
  the PushBack): ESI the item record, [esp+80h] the record's index, [esp+30h] the GFx object. The
  AS3 object interface's vtable is 0x8FC288 (the AS3 movie root writes it at 0x7AB0CB; AS2's
  0x8CE2A8 at 0x6A3448), slot 5 SetMember 0x7C6A20 (its profiler scope "ObjectInterface::SetMember",
  0x8CF12C); engine row `engine_gfx_set_member`, thiscall, `ret 10h`, AL.
- **The attached marks:** setup_inventory_data (0x288520), after its pair push (0x28B0F0 at
  0x2885C9: edi the pair, esi the vector; an assert when the vector is full) at 0x2885CE
  (`mov al,[ebp-5] / inc al`): EBX the host, [ebp-5] the record index, [ebp-28h] the pairs (50h
  bytes an inventory item), [ebp-14h] the inventory's vector, [ebp-0Ch] its end, [ebp-18h] the
  host's id.
- **The preview:** patch 48's `apply` calls the dword at +23h of upgrade_preview_026g.asm when not
  0 (cdecl: the record, the queue, its count); the build writes the generated entry of the site
  `weapon_kit.preview_apply` there (`weapon_kit_on_preview_apply`, kind `entry`: the stack aligned
  to 16 before Rust, which a hand-made export skipped: #893's review, movaps at [esp+10h] on the
  game's 4-aligned stack; the arena is linked before `.srpw` is made).

### Bullet cutoff after a late join (unreleased)

The physics world's cached AABB includes historical grenade/victory-item
insertions, yet is not saved. Native bullet motion uses it to delete
out-of-bounds bullets, so a fresh world can delete one that an older world
keeps. The linked `bullet_bounds_static` hook keeps transient groups out
of this bounds growth while preserving body insertion and broadphase
updates. The stock divergence and patched convergence run in
`check_bullet_bounds_026g.py`. See [bullet_bounds.md](bullet_bounds.md) for
the latest Victorianbeauty match's evidence and the remaining attribution
limit: the defect is reproduced, but that match's bounds were not captured.

### DXVK at the process's start (patch 83, unreleased)

What it is for and the owner's rules: [dxvk-option.md](dxvk-option.md). Here: where it is in the exe.

- **Every Direct3D DLL is a delayed import.** The exe imports only KERNEL32 and CRYPT32 at load;
  d3d9 (`Direct3DCreate9` 0xAF003C), dxgi (`CreateDXGIFactory` 0xAF0054), d3d11
  (`D3D11CreateDevice` 0xAF0030), d3dx11_43 and D3DCOMPILER_43 are delay-loaded (the helper loads a
  DLL by its plain name at its first call). Microsoft's `d3dx11_43.dll` and `D3DCompiler_43.dll`
  (June 2010 redist) import neither d3d11 nor dxgi.
- **Their first calls.** `Direct3DCreate9` at the VRAM check (0xE9C3F calls
  `get_local_video_memory_size` 0x106300; 0.10b `memory_video_win.cpp`, in
  `memory::platform::allocate_arenas` 0xE9580, from `memory::allocate_region` 0xE11F9), then the
  render device: `device::create` 0x3BB0F0 (`create_d3d` 0x3BA7B0's `CreateDXGIFactory` at
  0x3BA7D3, `D3D11CreateDevice` at 0x3BB289), from `render::world::world` 0x1EF90. The game's
  `on_configs_loaded` 0x1EA210 (user.cfg) comes after the device: it names the render output's
  window title (0x1EA6EC), and in 0.10b the game world is made in `initialize_logic_modules`, after
  `initialize_render`.
- **The site:** `memory.allocate_arenas`, a lohook at 0xE9580 (`mov eax,11A8h`, 5 bytes, before
  the stack probe 0x429F20): no relocation, branch or absolute reference into it.
- **The library rows:** the imports LoadLibraryA 0x870080, GetProcAddress 0x870084, FreeLibrary
  0x870088, GetModuleFileNameA 0x87014C, DeleteFileA 0x87021C and SHGetFolderPathA (delay-loaded)
  0xAEFE7C; and the library's `dynamic` kind (engine_026g.py), a function a GetProcAddress gives,
  for vkCreateInstance, vkDestroyInstance, vkEnumeratePhysicalDevices and
  vkGetPhysicalDeviceProperties (stdcall).
- **Checked:** `check_hud_options_026g.py` (the process's start in every state, the load order,
  no engine allocation; the login screen's turn-off), `check_music_026g.py` (the login screen's
  chain), `../scripts/dxvk-loader/run.sh` (the loader under Wine). **Not run** on Windows or in a
  game.

### 3.71 Voice chat in a match (written 2026-10-25, ported to the named sites 2026-11-06, README patch 66, not released; the rules: `voice-chat.md`) — PROVEN in the code; not run in a game

The owner's ask (2026-10-23, answers 2026-10-25, the mute and the list as 0.69's 2026-11-06). Team
push-to-talk through `skhid_voice.dll` (`../../client-voice`) and srp's voice relay on the match
port + 1. The Rust patch `voice.rs` (`voice.toml`, eleven lohooks; its boundary `vostok/voice.rs`):

- **The variables** (`configs.start`, before user.cfg): the sound tab's stock controls are bound by
  name to `s_chat_volume`, `s_use_microphone`, `s_mic_sens` (0x262DE8..0x262EC9) and nothing
  registers them; `ConsoleFloat` (0..100, the float slider's steps of 1) and `ConsoleBool` do the
  first two (`s_mic_sens` too until 2026-11-16: its slider is hidden since, and it names no
  variable again, as the stock game's `s_ptt_button`), with
  `g_hide_spam` (the gameplay tab's dead option 5, "Disable voice chat") and the `ConsoleString`
  `srp_voice_mutes` (each muted voice id, 8 hex digits and `|`: parsed once a match, a malformed
  record left out and logged).
- **Connect, end** (`match_client.connect` 0x27A1B0 at its start: ECX the client, [esp+4] the
  host, +8 the port, +0Ch the session; a replay's connect is 0x122350): the DLL loaded once
  (`LoadLibraryA`, its exports and version through `voice_abi`), `sv_start(host, port + 1,
  session)`, the options told before it (no mutes, no radio: the DLL keeps the last match's);
  `game_world.finish` (on_finish_match 0x1F96F0, EAX the world) and `game_world.deactivate`
  (on_deactivate 0x1F9520, ECX the world): push-to-talk let go, `sv_stop`, the hud's list emptied.
- **Every frame** (`game_world.after_move`): the options, the muted teammates and how each
  other player is heard on its two channels (voice-chat.md, "Two keys"), a place's whole state in
  one `sv_hear(place, left, right, radio)`, to the DLL on
  a change. Its radio: heard when it is a mate (its team; in a free-for-all anyone), at any
  distance, alive or dead. Its nearby voice, both alive and nearer than
  12 m (`PLAIN_TO_M`): plain, in the world: the engine's own pan of a point sound at the speaker's
  place (`sound_scene::calculate_3d_pan` 0x57D70 through `engine_sound_pan`, with the game world's
  sound scene (+94h: its listener), the sound world's panning table (+0CCh) and a zeroed proxy of
  ours, a point sound; the position is the speaker's offset, feet to feet, added to the listener's
  place as the engine keeps it, `engine_listener_position` 0x57560), times a gain by distance
  (two linear keys, 1 to 1 m and 0 at `PLAIN_TO_M`; until 2026-11-16 `AT_9_M` 0.7 at 9 m and cut
  at 10 m) and `LEVEL` (voice-chat.md, "Plain in the
  world"; `check_voice_pan_026g.py` runs the engine's function as the patch calls it);
  a held push-to-talk let go when its key is up (user32's GetAsyncKeyState, so a release the chat
  box took is seen: MapVirtualKeyA's VK of the scan code, and for the numpad's digits and point the
  VK_NUMPADn/VK_DECIMAL a press sets with NumLock on, as the scan code maps to the navigation
  keys; NumLock and Pause, which map swapped, by VK_NUMLOCK and VK_PAUSE; a mouse button by
  VK_LBUTTON..VK_XBUTTON2, those past it by their release only) or the game lost the keyboard; the
  hud's `root.srp_voice_talking(name, side, ...)` on a change, each speaker's side `"mate"` or
  `"opponent"` (0.69's list: those heard, newest on top, fading 1 s after 0.5 s, an opponent's
  speaker pale red; and the player's own while its microphone is sent).
- **The keys** (`tab_cursor.key`, before patch 86's): the binder's chat keys (kind 8, as
  chat_handler::on_keyboard_action asks at 0x208887, the binder [game+5344h]) `ptt` (47h, P), the
  radio's push-to-talk, and `ptt_nearby` (37h, O: the action table's entry 0xA74E10,
  `serialize_player_state`, a debug action of kinds 5 with no console command, renamed and made
  kind 8 in patch 149's moved action table, its default key kept), the 10 m voice's, down
  and up; the one held first talks, and the 10 m voice's is let go while the player is not alive. **A mouse button** (`game_world.mouse_key`, 0x25CF70: `mov edi,eax / mov eax,[edi] /
  mov edx,[eax]` after on_mouse_key_action's ask of the keyboard, ESI the game world's input
  handler, the keyboard's: its cursor flag +2E0h is the hud's +2DCh; ESP+14h the key, 151h + the
  button, +18h the kind, 0 press, 1 release, 2 held): the same ask of the binder with the button's
  key. The function's first ten bytes are patch 31's jump (WARMUP_KEYS_HOOK), which takes a button
  held from a shown cursor (its held states and release) and comes back at 0x25CF6A otherwise; such
  a release is seen by the poll above. Patch 62's controls have `ptt` in the game group with a key
  that can be set (the game's row: the chat group, type 0, its key button disabled) and a 43rd
  row for `ptt_nearby`; muting is the
  Tab menu's.
- **The Tab list's player menu** (`hud.callback`, after patch 86's): `srp_voice_menu(place)` is
  answered `root.srp_voice_menu(place, offered, muted)` (another player of either team whose voice
  id the relay sent),
  `srp_voice_mute(place, "1"|"0")` `root.srp_voice_mute(place, done)`; the menu shows "Mute voice"
  or "Unmute voice" after the chat's entries.
- **The options' microphone test** (the owner, 2026-11-14; `voice-chat.md`, "Microphone test":
  the DLL records 10 s and plays them back, in a match or not). `options.callback`
  (game_options::scaleform_callback 0x1FF5D0, after patches 79, 83 and 112): the Settings' sound
  tab asks `srp_mic_test`, answered `root.srp_mic_test(text)` (the button's text of the DLL's
  state, the dictionary's `st_srp_mic_test*` with the seconds left); with `<volume>`
  (the "Voice chat" slider's steps as it stands; the sensitivity went with its slider, 2026-11-16)
  it is a press, `sv_test_press`, with `stop` (the
  Settings window closed) `sv_test_stop`; the DLL is loaded here when no match loaded it; at the
  game's own `options_tab_changed` (left to it) `sv_test_stop`. `game.tick` (0x1EC8EC, EBX the game; after the music, the packets and the two
  reports): while the main menu is shown (game_options, game+57F4h: +44h shown, +0Ch its movie's
  holder, a new `fields_026g.tsv` row) the button is told its text when `sv_test_state` is no
  longer what it shows. `options.deactivate` (0x201040, after patch 113's): `sv_test_stop`.
- **The options' Microphone list** (the owner, 2026-11-14; `voice-chat.md`, "Microphone"), no new hook:
  `options.callback`'s `srp_microphone` is answered `root.srp_microphone(label, default, shown, id,
  name, ...)` from `sv_microphones` (ABI 5; at most 16 devices); `srp_microphone(id)` (empty: the
  default) saves `srp_microphone` (a `ConsoleString` registered at `configs.start`, user.cfg written
  at once) and calls `sv_choose_microphone`, which the DLL is also given, with the saved pick, as
  it is loaded; `srp_microphone_use(id)`, a pick, calls it at once without saving (the owner: a pick
  takes effect without Apply), and `srp_microphone_use` with nothing (Cancel, leaving without
  Apply) with the saved pick.
- **Checked**: `selftest_026g.py` check 66, `cargo test` (rust/: the mutes' text, the radio, the test's press and texts). **Not run**: a game.

### Distance detail option

`detail_026g.asm` lives in the linked `detail.code` arena block. Graphics item
19 is an `options_item_int`, type `string_selector` (1), constructed by the
same `0x261100` constructor as texture/geometry quality. Its localized choices
are Normal (0), High (1), and Maximum (2). Flash only places the stock arrow picker;
its value, data provider, setters, Apply/Cancel and preset notifications use
the ordinary Settings path. There is no Flash value conversion or preset
synchronization handler.

The bounded, serialized `r_distance_detail` command owns the state. The whole
integer-option vtable is now stock, including initialize and Apply. At the old
streaming-command registration site (`0x3CE2BE`), the same static-init guard
registers a render_cc_u32 instead: native constructor `0x1DCD0`, range 0..2,
category 2, serializable, render change reason 4 (the replaced command's, and
`r_texture_quality`'s at `0x3CE3F2`). Its header
and previous-value pointer retain the native render-command layout. Native
`render_cc_u32::execute` (`0x3CD300`) records the previous value and validates
input; the command's execute override then writes the replaced command's byte,
options+132h (1 for Normal/High, 0 for Maximum), which the game never reads
(Textures in Maximum, below). Menu Apply, console, and user.cfg thus
all use the same state transition. The original boolean command is replaced,
not retained as a second owner. Unreleased two-choice test profiles need their
old boolean translated to the new integer once; published profiles default
to Normal. The pending menu choice never changes rendering before Apply.
After the native changed-command loop consumes this command, the hook at
`0x3CF3D5` commits its previous value alongside the native options snapshot,
preserving the save-flag comparison. Repeated Apply without an edit therefore
reports no change (the loop's mask stays 1). The native loop and its settled
state are tested.

High extends distance thresholds by 1.5: model selection scales its local
measured distance by 2/3, or projected extent by 1.5. Grass draw selection
uses the same two paths; culling thresholds 40/60 become 60/90 and the
100-metre cutoff becomes 150. Material screen thresholds scale by 2/3.
Shared asset descriptors are never mutated. High has no texture hook. Maximum's
hooks are the table's below.

The native preset selector (`0x2620A0`) and native integer option's Custom
comparison (`0x261310`) each iterate eleven entries. The first ten retain the
engine's live, config-populated table at `0x1F1B188`; the extra entry is option
19, value 2 for Ultra (preset 4), 1 for High (preset 3), 0 for presets 0..2. Custom (5) changes no
individual values. The native Default graphics loop (`0x1FF460`) also appends
option 19, Maximum, after its original ten rows. Hooks at `0x261350` and
`0x2620DA` avoid overwriting the original table-address relocations. The loop
counts and default-loop continuation are the only other preset changes.

The graphics allocation/count grows 19 -> 20 (`0x262753`); both constructor
exits append the option. The label array/counts (`0x2007B6`, `0x200B10`) include
`st_distance_detail_option`. Native integer `fill_data` translates the three
choice keys. The shared localization dictionaries provide title and choices in all ten
languages through the existing catalog entry in the content manifest. Existing option ids stay fixed.

When the command is Maximum (2), the renderer hooks select maximum detail:

| Hook | Native behavior retained or changed |
| --- | --- |
| `0x16EEF7`, static model selector | Missing LOD0 still returns `0xAA`; otherwise use native LOD0 return, bypassing distance/projected-box thresholds. |
| `0x158D26`, material selector | Return shader LOD0. Normal retains native shader LOD and shading-quality behavior. |
| `0x1605E0`, grass culling | Keep initialized LOD0, then execute the native available-LOD clamp. |
| `0x1CC51B`, grass draw selector | Use the draw path's native LOD0 return, retaining model-reference release and missing-LOD0 behavior. |
| `0x1605CA`, grass distance rejection | Maximum bypasses the 100-metre patch-center cutoff after the frustum query. Normal preserves the original comparison and flags. |
| `0x3D9C43`, texture request | Reached only for a texture record that is not streamed (below). Its native request asks for all mips less the resource manager's mip cut (+88194h); Maximum sets the cut to zero. Streamed textures do not pass here. |

Grass has two independent decisions in 0.26g: culling sets patch+4098, but
`grass_patch::render` calls the separate selector at `0x1CC470`, then fetches
its surface through `0x1CBC20`. The former is named `grass_patch_select_model_lod`
in re-kit by observed behavior, not an original symbol. Only patch+4098 was
covered initially; that did not force the mesh actually drawn. The draw selector
uses either distance or projected bounds and releases its by-value model ref.
The new hook follows its existing LOD0 return after the missing-LOD0 check.
A separate 100-metre squared-distance check preceded the old culling hook.
Maximum now keeps those frustum-query candidates too. Frustum and occlusion
culling remain. The gbuffer pass supplies a 1,000,000-metre draw limit. The
sun's shadow pass has rules of its own (next section).

**Sun shadows** (2026-11-22; read in the exe, the hooks' bytes checked in the
built exe; owner: "LODs are not used on maximum settings, but shadows still
change"). `stage_shadow_direct` draws up to four cascades (r_num_shadow_cascades,
opt+C4h, 4; r_shadow_quality 0 drops the last). What it does differently from
the camera:

- Models: no shadow LOD of their own. `prepare_visibile_objects` (0x1750C0)
  calls `scene::select_models` with mask 2 and the camera's view-projection
  (renderer_context+5098h, 0x17512D), so `get_surfaces` (0x16F390) runs
  `select_lod` as the camera does and Maximum's LOD0 reaches the shadows.
  r_shadow_last_lod (0x1F1D9A4, off) would add up to two LODs for mask 2
  (0x16F3C6).
- Models: a per-cascade caster cull. With r_csm_cull_min_screen_factor
  (0xA71A37, on) a surface leaves cascade N when its screen factor (+58h, the
  camera's: max screen share x 100, 0x158D80) is under
  r_shadow_cascade_N_max_screen_factor (opt+68h..74h: 3, 5, 7, 9) times 1,
  0.85, 0.75 or 0.5 by r_shading_quality (opt+E8h 0..3), 0x175218..0x1752BD
  (`find_if` 0x176420, `remove_copy_if` 0x176340; 0.21d's
  `remove_invisible_models_predicate`). A model whose +116h is 0 counts 1000
  (kept). So a 1 m box loses its shadow in cascade 0 beyond about 30 m, a 10 m
  house in cascade 3 beyond about 100 m (r_shading_quality 1), and the shadow
  goes as the camera moves away.
- Grass: `render_grass` (0x175680) gives `grass_world::render` 25 m (0x17571E,
  the float at 0xA2DC24; the gbuffer gives 1,000,000): only patches within
  25 m of the eye cast shadows, a ring that moves with the camera.
- Grass: `grass_patch::render` (0x1CC980) draws the shadow pass (pass 1Ah)
  one LOD coarser than the selector's (0x1CCB4C `cmp esi,1Ah` / `inc eax`); a
  patch at the last LOD then has no surface and casts nothing.
- The cascades themselves: one map per cascade, 512/1024/2048 texels by
  r_shadow_quality and video memory (`sun_shadow_map_size` 0x3CF260, read once
  in the stage's constructor), and `stage_shadow_mask` (0x1A1910) applies them
  from the last to the first with no blend: a step in sharpness at each
  cascade's edge. Not changed (below).

| Hook | Normal | High | Maximum |
| --- | --- | --- | --- |
| `0x175212` `detail_shadow_cull` (the `je` after the cull switch) | native | native | skips the cull, as r_csm_cull_min_screen_factor 0 |
| `0x17528E` `detail_shadow_threshold` | native | threshold x 2/3 (the screen factor is linear in 1/distance: 1.5x the distance) | not reached |
| `0x1CCB4C` `detail_grass_shadow_lod` | LOD + 1 | LOD + 1 (the selector's own 1.5x) | the camera's LOD |
| `0x175724` `detail_grass_shadow_distance` (after the `fld`) | 25 m | 37.5 m | 1,000,000 m (the cascade's frustum) |

Cost (from the code; no frame measured). Each kept caster is one more draw in
its cascade's depth pass, at the LOD the camera draws (LOD0 at Maximum); the
cull in the previous cascade (0xA71A36, on) still drops a caster that lies
wholly in a nearer cascade. The engine counts the culled casters per frame at
[0x226048C]+37F0h: that count is what Maximum adds. Grass is the larger
part: at Maximum each cascade draws every grass patch in its frustum (one
instanced draw per patch, LOD0) where Normal drew those within 25 m one LOD
coarser; at worst about as many grass draws as the camera's, per cascade. A
cap on that distance (say the camera's 100 m) is one constant if a frame
shows it too heavy.

Not changed, and what it would take. A blend across a cascade's edge is in the
shadow mask's pixel shader (`effect_sun_shadows_apply`, `stage_shadow_mask`),
which has no source in the repo and no content path yet. Bigger maps (4096)
are `sun_shadow_map_size`'s answer, read once when the stage is built (a
renderer restart; four depth maps and four cached copies: 2048 is 8 MiB each
at 16 bits, 4096 32 MiB, so 64 -> 256 MiB) and four times the shadow fill;
they sharpen every cascade but keep the steps. The cascade extents
(`calculate_matrices` 0x174240, from the camera's `sun_cascade` +10Ch) were not
read further.

Grass regression coverage now starts before the distance rejection and executes
the complete draw-time selector and surface fetch, including reference counts,
Normal parity, Maximum LOD0, missing LOD0, distance and projected-size descriptors,
and FOVs 50/65/90/100. More distant grass can increase draw cost; these native
checks measure selection behavior, not a live FPS comparison.

Normal replays the displaced instructions. Maximum keeps hardware mip
filtering; it does not turn texture streaming off (next paragraphs). Explicit
LOD requests, skeletal and terrain
rendering are not rewritten. Hospital reproduction inputs and geometry counts
remain in `scripts/distance-detail/reproduction.txt`; those are not FPS costs.

**Textures in Maximum: streaming stays on** (2026-11-12, a correction; found by
reading the exe, not by a run). This note and the README said that Maximum
turns texture streaming off (the command "derives active streaming +132") and
keeps full texture mip chains. In the game it does neither.

- The byte. The replaced `r_use_texture_streaming` owned options+132h
  (`[0x2260498]`+132h; `set_default_values` writes 1 at `0x3CD718`), and
  `detail_execute` still writes it. The image reads it in ten places and
  nowhere else: `renderer::render` before `scene::process_streaming`
  (`0x13D40F`), the scene's streaming-instance functions (`0x155310`,
  `0x1553D0`, `0x155BE0`, `0x155C91`, `0x155D00`), `0x3BD0C0`, and
  `effect_compiler::set_texture` (`0x3D992B`, `0x3D9A39`, `0x3D9B52`). Each is
  `cmp byte [device+1BCh],0` / `je` past the read of +132h, to what the code
  does with streaming on: the byte counts only when device+1BCh is set.
- device+1BCh (`[0x2260478]`, the static device at `0x1E1B7F8`) is the third
  argument of `device::device`, stored at `0x3B9FBB`. No other store to the
  device's byte was found: nothing addresses `0x1E1B9B4`, and the other byte
  stores at +1BCh are on other objects (`res_texture`'s own field at
  `0x3D0987`, `0x3D0A55`, `0x3D0DE1`, `0x3D10BB`; a zero at `0x3CFC96` in
  `res_render_output::resize`; a game rule's at `0x3147E2`). The argument comes
  down from the function at `0x14B80` (after `on_mounted_user_data`, where
  0.21d has `engine_world::initialize`; not matched further): its local set at
  `0x14C79`, passed at `0x15577` through `0x13C40`, `0x18800`, `0x1EF90`,
  `engine::world::world` (`0x117820`) and `0x116590`.
- The local is the answer of `engine_world::command_line_editor` (`0x13DA0`,
  slot +0Ch of the vtable at engine_world+4, `0x9DB680`; the 0.21d PDB's name
  for the same six bytes at `0x12C0B` there): `mov al,[0x225FD56]` / `ret`.
  `0x225FD56` is zero-initialised `.data`, and its address occurs in the file
  only in that function and in one compare (`0x13B95`): nothing writes it and
  nothing takes its address. So it is 0, device+1BCh is 0, and the switch is
  the editor's.
- In the game, then, whatever `r_distance_detail` is: `process_streaming` runs
  every frame, streaming instances are gathered and removed, and `set_texture`
  sets a record's streamed flag (+2Dh) once it is requested with its argument
  `[ebp+14h]` set (`0x3D9B43`..`0x3D9B7D`). Textures stream in Maximum exactly
  as in Normal and High. Changing the value in a running game leaves no
  streaming state behind either: the gather and remove functions never skip.
- What Maximum does to textures: `detail_texture` (`0x3D9C43`) sits in
  `set_texture`'s branch for a record with +24h and +2Dh both 0
  (`0x3D9C14`..`0x3D9C30`), whose request is all mips (-1) with the resource
  manager's mip cut (`[0x226047C]`+88194h, set in
  `renderer_cook::create_resource` at `0x1167E4`); Maximum passes 0 for the
  cut. Which textures are requested that way, and whether one already loaded
  is requested again, was not read.
- Reason 4. `engine::world::end_render_options_changing` (`0x118000`) branches
  on the mask's bits 10h, 20h, 80h, 200h, 800h and 1C00h and on mask != 1; no
  branch on bit 4 was found there. "Texture reload" was this note's word for
  it, not something read in the exe.
- `check_detail_026g.py` does not cover this: it sets options+132h and runs
  `0x3D9C32`..`0x3D9C50`, inside the branch, without the device.

Validation: `check_detail_026g.py` executes native constructor, all five preset
callbacks, Custom matching/mismatch, Default, UInt selection and fill_value,
Cancel, Apply and reinitialize. Initialize and Apply run through the real
options_tab virtual call sites. Only allocation, CRT formatting/parsing and GFx
Movie::Invoke boundaries are mocked. Native renderer selection tests remain.
The Ruffle harness consumes those native callback traces and clicks both arrow
buttons repeatedly, checks Apply enabling/clearing, Cancel restoration,
presets, tab revisits and translations. Run:

```
python check_detail_026g.py original.exe --out /tmp/detail-native
../scripts/distance-detail/check.sh main_menu.swf /tmp/detail-ui /tmp/detail-native/native-check.json
```

The earlier checkbox-backed picker plus Flash conversion failed in the live
game (Ultra kept Normal, arrow direction and Apply state were wrong). Its
synthetic identity-setter test did not model the native callbacks. That adapter
and test have been replaced. Native/UI checks are separate from a played
save/restart and FPS/VRAM comparison; the corrected version still needs that
live validation before release.

The owner confirmed the two-choice native menu and grass correction working
in the local game on 2026-11-12, before adding High. High requires separate
live confirmation; native selection checks are not an FPS comparison.

High validation (2026-11-12): 28 native model/grass cases match the original
selectors with thresholds extended 1.5x; nine grass culling boundary cases
include 150/150.01 metres. Normal parity and Maximum checks still pass
(120 model, 42 material, 96 grass culling, 128 grass draw cases). Eight native
Apply/reopen/save-status cases cover all states and changed/unchanged reload
tracking. The Ruffle harness passes both arrows, presets, Apply, Cancel, tab
revisits and all six translations. Hook/ABI safety and engine-library checks
pass. The local test content was built through build-content (quick build),
and the test executable launched fullscreen at 2560x1440 with frame/GPU/memory
recorders. High has not yet been confirmed played or released; no controlled
FPS comparison is claimed.

Final merge review: labels now use all ten shared localization dictionaries;
`original` remains the generated Russian alias. The native render-options
checkpoint commits the command's previous value, verified through the complete
changed-command loop and a second Apply with no changes. The menu harness reads
its labels from those dictionaries. `tools/check distance-detail` runs the native
checks and then the actual menu against their callback traces.

The broader `hud-options` check has a pre-existing startup-list expectation:
it omits the five voice commands already registered by main's unchanged
`vostok/voice.rs` (`srp_voice_mutes`, `g_hide_spam`, `s_use_microphone`,
`s_mic_sens`, `s_chat_volume`). Its failure is separate from Distance detail;
the latter registers in the renderer's command setup, not configs.start.


### Replay file-open errors (2026-11-12, patch 141; unreleased)

The report `SRP-crash-20261112-144111-401-p3908-t2952-0.zip` names revision 56,
`survarium_skhid.exe` SHA prefix `44f7456fde7c`, and breakpoint `0x40141`.
Its game log explicitly reports `failed opening file:Z:\full\path\to\x.sur`.
The example path was passed literally; replay simulation had not started.

Stock 0.26g SHA-256 remains
`ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`.
`0x1F01B0` is **observed** `survarium::open_file_impl`, from its diagnostic at
`0x9FAE88` and `replay_match_reader.cpp` at `0x9FAEA4`. EAX is the synchronous
device wrapper, ESI the resolved ANSI path; EAX returns the handle, `ret` pops
zero. Its two direct callers are `0x1F05BA` and `0x1F0885`, after path resolution
through `0x1F02C0`. The re-kit records this promotion and its inputs/result.

At `0x1F0245`, EDI points to the local open options. Offset +8 controls assertions:
`0x4179F` forwards it to path normalization, and `0x400D5` tests it before the
Windows file-open assertion. `replay.before_open` sets only that field to zero;
the original separator initialization and call at `0x1F024D` still execute.
`REPLAY_OPEN_RESULT` changes `75 4D` at `0x1F0254` to `EB 4D`, routing both
results around the reader's second assertion. `replay.open_result` at
`0x1F02A3` consumes AL before the epilogue loads the handle. Success replays
`mov eax,[esp+10h]; pop edi`; failure copies at most 259 path bytes, shows
MessageBoxA (existing delay-import slot `0xAEFF30`) and calls ExitProcess(1)
(existing import `0x87020C`). These calls use generated engine bindings.
No global assertion state, file-system code, or replay data format changes.
The earlier candidate hook at `0x1F0256` was rejected because its instruction
contains a base relocation; neither installed hook contains one.

Validation: the focused Unicorn check runs actual native reader/options/open
instructions and generated Rust glue. It covers ordinary success, open failure,
normalization failure, spaces, UNC, CP1251 Cyrillic and 259-byte paths, preserving
stack/SSE and checking the shared file-open function is byte-identical. Windows
calls and normalization services are stubbed. This is not a full-game play test.

### The grass sort's distance (2026-11-14, patch 146; unreleased)

The report `SRP-crash-20261114-171430-468-p12008-t16096-0.zip` names revision 58
(`survarium_skhid.exe` SHA prefix `3b2e5c2ef492`, matches), an access violation reading 0x50 at
`0x162085`, 4.7 s after the countdown, 13 places, map 138. The stack: `0x161EAC`, `0x161372`,
`0x16110C`, `0x16068E` (`grass_world::process_culling` 0x160470, after its call of the sort
`0x1610B0`). Distance detail was Normal (`detail_state` 0 in the dump, a live value), so its two
grass hooks ran the stock comparisons.

`process_culling` pushes the visible patches into `grass_world+154h` (a `buffer_vector`, end at
+158h) and sorts them with STLport's `sort` (0x1610B0): the key `patch+50h` (unsigned), then the
squared distance of `patch+4084h` to the camera, nearer first. The comparator exists out of line,
`0x1603B0` (ECX left, EAX right, EDI the camera; AL), called by the median of three (0x161840) and
by `__linear_insert` (0x161E50) at 0x161E66, its test against the first element; and inlined in the
partition (0x1618D0), the partial sort (0x161CF0, its loop at 0x161D40) and the heap (0x162220, push_heap 0x162410), and the
unguarded walk (0x162060). Every inlined copy, and 0x1603B0's right side, sum `dz2 + dy2 + dx2`;
0x1603B0's left side summed `dz2 + dx2 + dy2`. Float adds do not associate: for two patches one ulp
apart the test said "not below the first" and the walk then found the value below it, moved the
first up, and read the word before the array. In the dump `EBX` = `ECX + 4` = 0x99F66AC0 is the
array's first slot and the words before it are zero: the read of `[0 + 50h]`.

`GRASS_SORT_ORDER` (0x160430) swaps `addss xmm6,xmm2 / addss xmm6,xmm0` to
`addss xmm6,xmm0 / addss xmm6,xmm2`: the left side becomes `dz2 + dy2 + dx2`, the same function of
the patch as every other copy, a strict weak order for finite centers. No relocation is under the
eight bytes; 0x1603B0 has the six callers above and no other (a scan of `.text` for call and jmp).
The re-kit records the four functions and their inputs.

Validation: `check_grass_sort_026g.py` (Unicorn) runs the game's `__linear_insert` with the patched
exe built by `patch_026g.py`, on a pair (x, y, z) / (y, x, z) whose two orders differ, after a null
word: the original faults at 0x162085, the patched exe puts the nearer patch first; a pair in order
stays in both. Not played in a game.

### Original 0.21 ambient and particle intensity (unreleased)

`ambient_021_026g.c` and `.asm` restore original multiplicative ambient-light
semantics for the ported School, Fort, Rudnya, Vostok and Mamayev day, rain
and evening projects. Native
`object_ambient_light::insert` at 0x290930 first linearizes packed ABGR;
the six-byte hook at 0x290A3F runs after this and the intensity clamp, with
EBX holding the object and original ESP+6Ch/+70h/+74h/+78h holding outgoing
RGB/intensity. For an original project and intensity greater than 1, the
hook folds intensity into RGB and sets outgoing intensity to 1, selecting
the native multiplicative pass. It never mutates the authored object.

The guard requires the object's actual scene to be its game's embedded
world, then recognizes `v021d_level_0{1..6}/day_{2,4,8}`,
`v021d_level_0{1..6}/rain_{2,4}` and
`v021d_level_0{1..6}/evening_{2,4}`: 42 exact aliases of eighteen
map/weather profiles (level 4, Chemical Plant, since `chemical-v021.md`). No object names, positions or room measurements are consulted.
The stub preserves flags, general registers and FPU/SSE state, replays
`mov al,[ebx+16Dh]`, and resumes at 0x290A45. The arena linker owns its
placement; existing arena blocks keep their addresses.

The particle-light hook at 0x14F305 skips native `MULSS xmm0,[0xA2D73C]`
(×3) for the same exact project aliases, restoring the unchanged authored
intensity used by original 0xF2CE0. It first compares the particle engine's
render scene (+8) with the active game world's render scene (game+1Ch).
The game is read through the native engine-world global 0x1F1D310, +2D0.
Null owners/scenes, other rendered scenes and other projects execute the
original MULSS. No state is cached. The hook preserves machine state and
resumes at 0x14F312; XMM0 receives the authored float (upper lanes cleared by native MOVSS).

`tools/check ambient-021` checks the three generators, builds one exe and
executes the ambient and particle hooks in Unicorn: original products,
native gain, actual-scene isolation, name boundaries, load/teardown
transitions, registers and caller frame. The rendering
evidence, shader comparison, in-game validation status and remaining
asset-specific exceptions are in
[`three-maps-lighting-scope.md`](three-maps-lighting-scope.md).

### The game shares in the lobby (2026-11-15, patch 150; unreleased)

The owner (2026-11-15): the game shares by BitTorrent on the login screen and in the lobby, never
in a match, as its developers designed it; "Allow torrent" is the game's own setting
`enable_torrent_seeding`, a line of user.cfg as the language is (the launcher's box writes it),
off without the line; one cap for all sharing. The game's half, read in the 0.26g exe (re-kit
rows of 882ac2a93 and this patch's):

- **The setting.** `enable_torrent_seeding` is a cc_bool over the byte 0xA712B6 (registered at
  0x851443), 1 in the original's .data: on until user.cfg says otherwise. Three readers:
  switch_to_lobby (0x1ED206), switch_to_login (0x1ED296) and the command's callback (0x1EE59B: on
  starts, off stops the seeding, for a network client). The game writes every setting into
  user.cfg at its end: the user.cfg of every local-clients prefix that played has
  `change_seeding_upload_rate 256`, `enable_torrent_seeding on`, `lobby_torrent_stats off`.
- **The triggers.** `game::switch_to_login` (0x1ED260) and `switch_to_lobby` (0x1ED1E0) clear
  `torrent_client+1Ch` (in a match) and call `torrent_client::start_seeding` (0x3737F0) while the
  setting is on; `switch_to_game_world` (0x1ED170) sets +1Ch and calls `stop_seeding` (0x373910).
  All of them only for a network client whose vtable +20h says 1: the replay client's (0x9FF344)
  says 0, so a replay never starts or stops it. start_seeding skips while +1Ch is set and posts
  `start_seeding_impl` (0x373C20) to the network thread; stop_seeding posts `stop_seeding_impl`
  (0x374020: the pipe's disconnect).
- **start_seeding_impl** (thiscall, `ret 8`: the debug flag, the upload limit in KiB/s). A pipe in
  state 1 is deleted; with a pipe left (accepting or connected) it returns at once (0x373C76), so
  login then lobby keeps one updater. Else a new `win_utils::pipe` (0x373090), its name
  `L"%s-%s"` of `\\.\pipe\vostok_updater_pipe` and the narrow product name read as wide
  (0x373CB0..0x373CC6, garbled), `pipe::accept` (0x373230: CreateNamedPipeW, one instance,
  overlapped, FILE_FLAG_FIRST_PIPE_INSTANCE; the name read there only), the message handler
  0x373BD0 bound (0x373CE4..0x373D20). Then the service: OpenSCManagerA (0x373D5B), the nine
  arguments, a registry key under the garbled product name that never opens (0x373EE2: a silent
  return), StartServiceW (0x373F4A). The epilogue 0x37400E (`lea esp,[ebp-0CE0h]`, three pops,
  `leave`, `ret 8`) restores what the prologue saved from any point after it.
- **The patch.** `LOBBY_SEEDING_DEFAULT` (patch_026g.py): the byte 0xA712B6 is 0, so a user.cfg
  without the line leaves it off; the game's gates and callback are as they were.
  `MATCH_SEEDING_KEEP` (the owner, 2026-11-18: sharing in matches too): switch_to_game_world's
  `jz 0x1ED1AA` at 0x1ED184 (a replay's way past the +1Ch write and stop_seeding) is a `jmp`, so
  +1Ch stays 0, the pipe stays, and the lobby's start_seeding after the match finds the pipe and
  returns (0x373C76): one updater from the login to the game's end. The Rust patch
  `lobby_seeding`, two lohooks of sites_026g.tsv: `seeding.accept` (0x373CD9,
  `lea eax,[ebp-4B8h]`, 6 bytes): EAX our name, `\\.\pipe\skhid_seed-<process id>` (a static of
  the arena: accept reads it after the hook), and a Skip of the lea. `seeding.updater` (0x373D2D,
  after the handler's binding, `add esp,4 / mov edi,eax`): `<exe folder>\updater_skhid.exe`
  started with `"<path>" seed <pipe>`, from that folder, CREATE_NO_WINDOW, both handles closed, a
  line in srp_patches.log; then the exit to 0x37400E (no service). No relocation is under the
  spans and nothing jumps into them. `change_seeding_upload_rate` (1Eh to the updater) and
  `lobby_torrent_stats` (22h) stay; the options screen's selector stays hidden.
- **The pipe's messages** (the updater's side: `client/updater/README.md`): the game sends 1Eh
  (u64 bytes/s, at the connection and on the command: ignored, one fixed cap rules) and 22h (u8:
  FFh show the stats, 0 hide); its handler (0x373BD0) reads every message as a tick without its
  id: bytes +3 (seeding), +4 (upload B/s), +8 (limit B/s), +0Ch (peers), so the updater sends
  only 18h ticks, `0E 00 18 FF <u32> <u32> <u32>`, and only while the stats are shown.

Validation: `check_lobby_seeding_026g.py` (Unicorn, both exes, kernel32 stubbed through the
import table): the original's start_seeding_impl makes its pipe on the garbled name and reaches
OpenSCManagerA; the built exe makes the pipe on `\\.\pipe\skhid_seed-4321`, binds the handler
and starts `<folder>\updater_skhid.exe seed \\.\pipe\skhid_seed-4321` (no window, the folder as
working folder, both handles closed), no service, `ret 8` with the callee-saved registers kept.
The setting's byte is 1 in the original, 0 in the built exe; switch_to_lobby and switch_to_login
call start_seeding only while it is on, and the callback starts and stops it, in both. `cargo
test` (the pipe's name). Not run in a game.

### Artifact Hunt (patch 171, unreleased)

The rules, the design and its evidence: `artefact_hunt.md` ("The exe", "Wire", "HUD calls"). What the
code is (`rust/patches/src/artefact_hunt.rs`, `artefact_hunt.toml`, `src/vostok/artefact_hunt.rs`):

- **The cook** (`game.query_base_resources` 0x1EC170, a lohook at its start: the game's constructor's
  one call, after Research's registration, which tail-jumps there): a static `survarium::hunt_cook`
  {our copy of the client tdm cook's vtable 0x9FD8AC, class 481, -1, the thread, 8, the game} given to
  `register_cook` 0x102D10, unless `cooks[481]` is another's. Its create (slot 9, the copy's) allocates
  0x140 bytes under tdm_rule's name (0xACCC60), runs `game_match_rule_base` 0x313900 with type 6,
  writes our copy of tdm_rule_core's vtable (0xA15DA4) and tdm's resolver (0xA06D10), reads the mode
  config ("Data") into `Params` (a config it refuses stops the game, the key in the log) and seeds the
  rule with `match_options.seed` (+577B0h of the query's options); slot 10 the size.
- **The rule object** (`survarium::hunt_rule`): +118h the blackboard (tdm's slot 12, 0x267820, kept),
  +120h its tick delegate, +138h the core, +13Ch the game; its state is the patch's, by the object's
  address (one hunt at a time: the cook's last rule). Slots ours: 7 (event 0 the start from the time
  rule's +12Ch, 1 a death with the ground under the victim), 8, 9, 11 (the core; the delegate at the
  end of list 1, as 0x318050), 15 (`Rule::fields` through `w<u8>` / `w<u32>`, each named), 16
  (`Rule::read` from the reader's cursor, which moves past exactly its bytes; a state it cannot read
  stops the game: patch 87 refuses such a world first), 17 (hud +90h, +92h the scores, +4 the clock's
  whole seconds), 18. The tick (a `callback` of the time rule's convention, 0x317F10) steps the rule and,
  in play, sets the blackboard's two flags through `set<bool>` 0x316630 when they differ.
- **The respawn rule**: `respawn.death_delay` 0x316B6B (EAX the delay: `Rule::respawn_at`'s wave less
  the death's time; the native grid after it) and `respawn.tick` 0x316826 (shared with Freeze Tag, its
  handler order 0, ours order 1: `Rule::spawning` holds, -1, the places due in a restart, and gives
  every active place the step's time at the fade's end).
- **The input**: `carry.input` 0x2D86E0 gains the exit `held@0x2D8A0C` (apply_new_input's own `ret 8`,
  reached from its epilogue's `mov esp,ebp / pop ebp` with the entry's stack: proven under Unicorn, the
  two arguments popped); `artefact_carry::on_input` asks `artefact_hunt::input` first with patch 78's
  raw-mask edges of Use (bit 21) and Drop (bit 22): `Held` exits, `Used` (a take or a delivery)
  consumes the press; the view's reach and clear line are the crate's `Params::takes` / `delivers`
  over the eye (player+44Ch) and one level ray (24h / 2) along it.
- **The carrier**: patch 109's `artefact.shared_modifier(s)` handlers call `shared_modifier(s)` (the
  filter `HOOKED_LISTS`: the Springs' lists and 2): the carrier's kit container gets the item's -0.2
  on list 4 and +0.05 on list 2; `hunt.can_sprint` 0x2DBF45 exits to can_sprint's refusal 0x2DC008;
  `minimap.enemy_spotted` (order 2, after patch 135's) shows his dot to the other team (his marker
  over his head is the game's own, an enemy's never shown: the owner, 2026-11-26);
  `player_icons.enemy_ids` tells the icons movie `root.srp_show_carriers(hunting)` at every match
  (the carrier mark the artefact's).
- **The hud** (`player_icons.update_start`, order 5; `hud.initialize_match`; `game_world_ui.welcome`):
  `root.artefact_hunt_update` with the 30 Numbers of "HUD calls" (a new `Movie::invoke_numbers`, GFx
  type 5), the cues' messages through `set_parameterized_message`, the prompt `show_artefact_offer`.
- **The world check**: patch 87 names the rule by its base type 6 (`world_context.rs`) and gives
  `srp_validate::world::Context::artefact_hunt` the rule's own `Params`.
- **The artefact in the world** (`game_world.after_move` order 5, `game_world.deactivate` order 3):
  the item's model (class 15) and three particles (class 61) asked in one query of the patch's own
  (`vostok::resources::query_assets`, a new `QueryTag::Assets`; kept for the process), the scene
  reconciled with the rule each frame through the carry runtime's scene (`add/update/remove_model`,
  and the new `play_particle_system` 0x22660 / `remove_particle_system` 0x229D0 rows of
  `engine_026g.tsv`, the artefacts' clients' calls 0x25F335..0x25F387 and 0x25ECC6).
- **The glow**: drawn by each game for itself in the after-move frame (`item.carrier_particle` on the
  carrier's body, `item.carrier_particle_fp` at his own camera), moved by `update_particle_system`
  0x22B30; never in the simulation (the second test's desync).
- **The announcer**: the seven `mode.sound_notifications` lines as class-258 sound collections
  (`query_collection`), the voice the text's language's folder (else english), played once by the new
  `vostok::sound::play_once` (emit_hud_sound 0x65630 in the game world's scene +94h with the sound
  world's logic user +B0h, the proxy's play in mode 0: 0x23F676..0x23F6F8), the one playing freed first.
- **The icon's mark** (`player_icons.carrier_mark` 0x1F2D8B, 7 bytes, exit `carrier@0x1F2D98`): the
  carrier's record gets EAX = place x 3 and CL = 1 (the `lea` and `setnz` skipped).
- **After the second local test**: a round's Fade and Countdown are the match start's countdown (the
  core's time state 4; `time_rule.camera_state` 0x267AE6 gives the client's camera test 2 then, in
  the shared `vostok::round_countdown` / patch module `round_countdown`, which Freeze Tag's
  rounds use too, with its respawn tick (`round_countdown::respawn_tick`, the rules' shared
  `artefact_hunt_rule::Restart`); a kit picked in it is switched by `RespawnTick::switch_kit` with patch 31's two calls, counted in
  `m_kit_switches` for the server's supplies); `SKHID_HUNT_LOG=on` logs the carrier's decisions.
- **After the first local test** (2026-11-21; `artefact_hunt.md` "The implementation"): the tick takes
  in the world's places whose player has a team the rule does not have him on (slot 8 comes before
  the team: nobody was ever in the match, so no take); one log line a take, delivery, drop and entry;
  the prompt gives the hud its key; a wiped team's end is reason 2 with its own texts.
- **The place of slots 8 and 9** (PROVEN, the exe; live 2026-11-26, match 0x45331d4d): the roster
  loop `game_world_core::process_events` 0x2D2180 keeps its place counter in its second argument's
  stack slot (`mov [esp+1Ch],bl` 0x2D218B) and pushes the whole dword as the place (0x2D2194);
  `on_player_entered_match` / `on_player_left_match` give it on whole to every rule (0x2D201C,
  0x2D213C), so its upper three bytes are the roster records' pointer's. The native rules read the
  byte (tdm 0x3165D3, kd stats 0x323A00); the hunt took the dword whole and refused it, so no leave
  ever reached the rule: a carrier who left kept the artefact out of the world and came back at
  his base with it, and the use key there scored. `slot_place` takes the low byte: a carrier's
  leave drops it where he stood, as a death (`artefact_hunt.md` "His death and leaving").
  `engine_026g.tsv`'s rows keep `place: u32` (the generator has no byte argument); the module reads
  it once, at the slot. Check case 19b drives 0x2D2180 with a carrier's leave.
- Checked: `check_artefact_hunt_026g.py` (55 cases through the game's own callers), the crate's tests,
  `cargo test` / clippy of the patches. Not run in a game.

### 3.102 A damage zone and its players out of step no longer move memory (written 2026-11-22, README patch 192) — PROVEN in the code and under Unicorn; the trigger NOT established; not run in a game

- **The crash** (2026-11-22 14:45:41, revision 71, Artifact Hunt; the owner's dump): the logic thread at the zone tick of step 438000 (`damage_zone_core::tick` 0x319A89 → `collision_sensor::query_overlapping_objects` 0x307962 → `notify_and_erase_left_objects` 0x307D74 → `damage_zone_core::on_objects_left` 0x319802 → `base_player::unsubscribe_from_actions` 0x2DBEBF) called `memmove(it, it + 4, -4)`: the local player (place 1 kit 0) had an empty subscriber vector (+118h+3B0h, room for one) while the zone's inside list (sensor +50h) still held his object. About 39 MB of the "survarium" arena moved down 4 bytes before the fault; the render thread then died on the shifted movie pointers (exe+0x29F119).
- **The two unchecked finds:** `unsubscribe_from_actions` (0x2DBE90) finds its argument (0x3C5510) and erases with no test of the find (0x2DBEAA..0x2DBEC2): a subscriber not there makes the move's count -4. `on_objects_left` (0x319780), after the unsubscribe, finds the object in the inside list (0x308A40, by the object a loose_ptr holder names) and erases with no test either (0x31981D..0x31983A): an object not there pops the list's last entry, another object's.
- **The patch:** `zones.unsubscribe_find` (0x2DBEAA, 5 bytes, exit `missing@0x2DBEC9`, the function's own epilogue) and `zones.left_find` (0x319811, 6 bytes, before the find's arguments, exit `missing@0x319870`, the release of the loop's holder copy): what is not there is not erased, a line goes to srp_patches.log (the player's place, kit, time, zone count and subscribers; the zone's sensor and its inside list's size), and the match plays on (the owner, 2026-11-22: "noone did anything wrong"). Nothing that was there is erased otherwise, so a match that would not have crashed computes the same.
- **What a skip leaves:** in the unsubscribe, the player's list as it was; on_objects_left then counts the player's +2E4h down as the original (a byte: from 0 it wraps to 255; generate_killed_event 0x2DA317, 0x2DA40F reads it as "in a damage zone" for the kill and death events of that life; initialize 0x2DADB5 zeroes it at the next spawn, deserialize 0x2DB76D at a world load) and erases the object from the inside list as the original. In on_objects_left's erase, the inside list as it was (the other object's entry kept).
- **Checked:** `check_zone_guards_026g.py` (`tools/check zone-guards`): the game's own on_objects_entered/on_objects_left/subscribe/unsubscribe on a made-up sensor and players; entered and left as the original; left without a subscription: the original's memmove of -4 (0x2DBEBA), the build's skip, the inside list emptied, the line; left while not in the inside list: the original pops the other player's entry, the build keeps it, the line.
- **Not established:** what put the two out of step at the step after Artifact Hunt's round restart (437950, every place taken out and spawned in one step). The log line is the instrument for it.

### 3.103 The orbit camera stays out of the walls (written 2026-11-09, README patch 132, the next release's revision) — PROVEN in the code (update_camera run from its start with Unicorn in both exes, the game's own orbit code, ray_test a stand-in); the first version played locally, the smooth one not yet

**The fault** (seen by the owner at many spawns of many maps): before the start the camera is inside a wall, or on the far side of a thin one (camera | wall | character). Nothing places the orbit camera with the level in mind:

- **update_camera** (0x1F3480, `ret 4`, the player at ESP+4) reads the camera's input handler (player+F470h) and its mode (+358h). In modes 0 (the first person) and 4 (a spectator) it gives the view's update the eyes' transform (player+44Ch, 0x1F356E/0x1F35A5); in every other mode (3, the warmup, which switch_to_warmup_camera 0x1F8190 alone sets) it copies the player's transform (+40Ch) to its local [ESP+10h] and raises its place by 1.4 m (0xA2DC68) along the transform's up row (+41Ch, 0x1F35DE..0x1F3639): the pivot. Then `call 0x2422B0` (0x1F364B; patch 46's death_view in the build, which goes to it for a live player) and camera_director::apply 0x243440 (0x1F365D), which gives the handler's view (+48h) to the renderer.
- **update_inverted_view** (0x2422B0, `ret 8`: the handler, the transform) copies the transform to +48h in modes 0 and 4 (0x2422D7 -> 0x24243B). Otherwise it turns it by rotY(yaw +34Ch) (0x15AE50) and rotX(pitch +350h) (0xEF370), and puts the eye at pivot + distance (+354h) × (−k + 0.2 × i) of the turned rows (0x242372..0x24240B; 0.2 at 0xA2D768): behind the pivot and a fifth of the distance to the right. It calls nothing that reads the level.
- The orbit's near plane is 0.05 m (update_camera's +8Ch = 0x9CC878, 0x1F3595; the projection 0x242900 reads it).
- The lobby's camera has a collision (lobby_camera::process_collision 0x2844D0): ray_test from the point it looks at toward the eye, group 10h, mask 8 (the static collision that bullets hit, cgroup 8 / cmask 16), the distance cut to the hit's. The match's orbit has none, and patch 31 made it worse: its nearest distance is the lobby's 1.5 m, the stock warmup's 1.0.

**The patch** (the Rust patch `camera_walls`, a lohook, `sites_026g.tsv` `camera.viewed`, first of its handlers): at 0x1F3650 (`mov edx,[ebx+0F478h]`, six bytes, after the view's update, before camera_director::apply; no branch lands inside it, no relocation under it), in the orbit modes only (the mode is not 0 or 4: update_camera's own test, so the frame's pivot was written), one ray goes from the pivot toward the eye, the orbit's length plus 0.2 m, on the player's physics world (+350h) with the lobby camera's filter. Its hit gives the pull needed: how far in from the orbit the eye must be to stay 0.2 m short of it (at most the whole orbit: the eye at the pivot); no hit, or a hit that is no number, needs none. While the orbit turns (its unit way from the pivot differs from the last frame's of the same orbit, the frames 1 to 100 ms apart), a second ray of the same length and filter goes where the way will be 0.3 s on at that turn (the way plus its change times 0.3 s over the frame's time, at most 0.6 off, 31 degrees; a change under 0.01 is no turn), and its hit gives the pull that wall would need. The pull shown is a state kept between frames (`Pull`: off, or a player's orbit with its pull and the counter's millisecond): a new orbit (the first frame after one in another mode, or another player's) shows the pull it wants at once; an orbit going on moves its pull toward the larger of the two by 1 - e^(-r dt) of the way, r 10 a second in and 3 out, dt the time since its last frame (QueryPerformanceCounter, at most 0.1 s), then takes the pull the wall on the way needs when it has less (at once: the eye is never shown behind that wall), and a pull under 1 mm with none wanted is none. The first version (five parallel rays, the eye put at the hit at once, in and out) threw the eye in and out where a ray met a bar or a branch of the detailed collision near the player (the owner, 2026-11-09, in a local game: "the camera jumps"); the second eased in too (8 a second, one ray) and showed the eye behind a wall for a few frames (the owner, 2026-11-23: "almost good, but camera can briefly clip outside still"; then, of the pull in at once: "maybe we can still smooth, just start smoothing a bit earlier?", hence the ray ahead). The eye is put the pull in from the orbit's distance on its way, the view's turn kept; the handler's distance (+354h) is not changed, so the wheel moves the eye at once. No pull: the view is the game's, untouched.

**The eye in the body** (the owner, 2026-11-23, of revision 72: "camera can still go inside the character (sometimes they are tucked in a corner, where to the back no free space is available)"). The pull had no floor: a wall 0.2 to 0.6 m behind the pivot (the place raised 1.4 m, about the neck) put the eye 0 to 0.4 m from it, inside the capsule (0.76 m wide) and the model drawn round it. **0.69d** (retail exe, `tools/re-kit/v069d/functions.tsv`) has the same orbit: third_person_view_camera_controller's pivot is the player's transform raised (0, 1.4, 0) (0x2002AE6D0), its eye pivot + distance × (0.2 right − forward) (0x2002AE430), its ray from the pivot toward the eye, the distance + 0.2 long, group 10h mask 8, the distance cut 0.2 m short of the hit (0x2002AE080); and its tick (0x2002AE3B0) places the camera only when that distance is above 0.75 m (0x2009E5D0C), else leaves it where it was. The kill camera's preview (0x2002AE7A0) takes the least of two rays (at its angles and turned by 0.1 and 0.5 rad) and, below 0.75 m, places the camera at the last angles that had the room. **Revision 73** (#2574): the eye never nearer the pivot than 0.75 m (or the orbit's distance, if less); where the way had that room, the pull the same but no deeper; where it had not, the pose shown the frame before (its turn and its eye) held, tested again by a ray of its own (0.69d's rule), and with none to hold (a new orbit in a corner) the game's view turned about the level's up by 15-degree steps to the first that had the room (the owner, of a first version that raised the view to look down over the head: "shouldn't camera just move sideways for first view?").

**Stuck** (the owner, 2026-11-27: "broke camera rotating, since the camera now gets stuck"). The hold replaced the game's view, turn and all, every frame the game's way had less than 0.75 m of room, and the pose held kept its room (its way was the one that had it), so it stayed held whatever the drag did: the handler's yaw (+34Ch) went on turning, the view shown did not, and it snapped round once the drag reached a way with the room. A drag round and round in `check_camera_walls_026g.py` (yaw 3 degrees a 16 ms frame twice, 1 back once) showed the shown turn the game's in 166 of 241 frames by an upright wall 0.5 m behind (held up to 37 frames on end; at 1 degree a frame 56), 78 of 241 in a corner of walls 0.3 m behind and left (held up to 172), none at all in a box of walls 0.4 m round. A first rework (the eye lifted off the way, up or to a side, to stay 0.75 m out, the turn always the game's) was "not good" (the owner, 2026-11-27): "let's have the original logic for moving camera when player has controls (walls are not passed through though)", "it is just spawn camera position should not be inside character", "camera can move a bit to the side". **Now**: the code is revision 72's (#1576: the pull in front of the first wall, at once, the ray ahead, out by 1 - e^(-3 t); the view's turn never touched) plus a spawn rule. A new orbit (its first frame: another mode or another player the frame before) whose way has less than 0.75 m of room (`NEAREST`, or the orbit's distance if less) is turned about the level's up by the least 5-degree steps to one side or the other, nearest first, to 180, whose way's ray finds it; with none, the way with the most room. `Orbit::turn_about_up` turns this frame's view about the pivot and writes the handler's warmup yaw (+34Ch, `fields_026g.tsv` `warmup_yaw`): process_warmup_mode (0x242200) adds the drag to it and update_inverted_view turns the view by rotY of it, a yaw of +d being a turn of -d about the up (the check: the stock view at the yaw left equals the shown one). So the game's own orbit is at the spawn's turn from the next frame and the first drag goes on from it: no state of ours to hand over, no snap. Once the orbit goes on there is no nearest: by a wall close behind the eye may come into the body. The spawn costs up to 71 rays, once. Its ray meets neither players (824h/3) nor hit models (40h/11h) nor grenades (818h/8). Nothing a match computes: the view alone (camera_director::apply and the renderer read +48h; no simulation code does).

**Checked**: `check_camera_walls_026g.py` (Unicorn) runs update_camera from its start in the original and the build on a made-up player (turned 30 degrees, a yaw, a pitch and a distance of 3 m), a frame a call, ray_test a plane square to the way or nothing, the performance counter a clock of its own: with nothing in the way the view and the registers at camera_director::apply are the original's bit for bit, one ray as above; a new orbit with a wall at 1.5, 2.9 or 3.1 m has the eye at once 0.2 m in front of it, at 0.1 m at the pivot, past 3.26 m nothing; in an orbit going on, a wall that comes has the eye in front of it in that frame, and when it goes the pull keeps e^(-0.3) of itself in the next 100 ms; a turn of 0.01 rad of yaw in 10 ms sends the second ray where the way will be in 0.3 s, and a wall only that ray meets pulls the eye in by 1 - e^(-0.1) of what it would need, one ray again and the eye going out once the turn ends, the original's view again bit for bit after a while; a spawn with a wall 0.6 m across the way, in a corner, with walls behind and to both sides or in a box 1.5 m wide has its yaw turned (55, 75, 150, 35 degrees) and the stock view at that yaw, the eye 0.75 m out or more in front of the walls, in a cupboard 0.8 m wide the way with the most room; the next frame the same view and the first drag the stock turn on from it; an orbit going on that turns onto a way 0.5 m from a wall has the player's turn and the eye at once 0.3 m out; dragged round and round from the spawn's yaw by a wall, in a corner, a dead end, a box, under a ceiling and in a cupboard, the turn and the eye's way are the stock ones at every frame and the eye in front of every wall; modes 0 and 4 and a player without a physics world are the original's with no ray. `cargo test -p patches camera_walls` checks the rule, the steps and the spawn's turn. RUN in a game (the first version, 2026-11-09: in front of the walls, but jumping; the eased one, 2026-11-23: briefly behind a wall); the ray ahead started for the owner that night.

### 3.104 The kit shown, in one call (written 2026-11-23, README patch 199) — PROVEN in the code and under Unicorn; not run in a game

`lobby_menu::on_profile_changed` (0x222330) is the one place the exe shows the lobby movie a kit,
and the only caller of `root.fill_player_profile_items` and `root.update_profile_slots_count` (one
reference to each name in `.text`). It runs on a status from srp (`on_client_status_received`,
0x21D813: the sign-in, a kit or preset switch, Play, a perk switch's answer) and on a move srp
accepted (`process_succeeded_inventory_action`, 0x2762BE). It gives the kit in two calls. First
the items value ([esp+58h], its `profileId` and `items`) at 0x222A23. Then it works out the
counts: the pockets from modifier 0Fh into lobby_menu+3121h (0x222AE5), the containers from
modifier 0Eh into [esp+0Fh] (0x222B09), the two held to six quick slots (0x222B18..0x222B5A). It
gives those at 0x222CD6 (containers, pockets), a call that names no kit. Between them are only
local branches, so both always run, in that order. The value lives until the function's end
(released at 0x222F11).

Revision 72's lobby drew the items at once, on the counts of the kit shown before. Pockets that
kit lacked or had as containers sent their items back (`PaperDollBase.handleQuickSlots`,
`dropSlot`), and srp took them off the kit (bug report 2026-11-23).

Patch 199 gives the movie the kit in one call:

- A lohook before the items' Invoke (`lobby_menu.profile_items`, 0x222A07) exits past it
  (0x222A28; EAX, its result, is not read there).
- A lohook before the counts' Invoke (`lobby_menu.profile_counts`, 0x222CA1; also the target of
  the je at 0x222C7A) sets the items value's `item_slots` (the pockets, [esp+10h]) and
  `artifact_slots` (the containers, [esp+0Fh]) with the AS3 interface's SetMember (0x7C6A20). It
  gives that value to `root.fill_player_profile_items` and exits past the counts' Invoke
  (0x222CDB).
- The stock `PlayerProfileBase.fillProfileItems` opens the paper doll's slots from those two
  members before it sets the items.
- A value of no AS3 movie gets no members: the items are given alone and the stock counts' call
  follows.

`check_profile_kit_026g.py` runs both sites to their Invokes' next instruction in both exes
(`tools/check profile-kit`). Only the lobby: nothing a match computes.

### 3.106 A line when the game cannot take the mouse (written 2026-11-23, README patch 202) — PROVEN in the code and under Unicorn; not run in a game

A Windows player on revision 72 could not aim in matches: his inputs reached the server with
keys but no mouse rotation, fire or aim, while the menus worked. A restart of the PC fixed it,
for another player too. The game logged nothing.

The platform mouse (`vostok::input::platform::mouse`, vtable 0xA25518) holds an
IDirectInputDevice8 at +28h, its window at +24h, a spin lock at +30h and set_exclusive's flag at
+34h. `set_exclusive` (0x3B9800) sets the cooperative level DISCL_FOREGROUND with DISCL_EXCLUSIVE
when its argument is set (5), else DISCL_NONEXCLUSIVE (6; the constructor's). It then Acquires.
`mouse::execute` (0x3B9680, the poll; named by its own line's function name, 0xA254B8) reads the
state with GetDeviceState (vtable+24h, DIMOUSESTATE2):

- read: copied into the mouse (0x3B96DE, 0x3B9610);
- DIERR_NOTACQUIRED or DIERR_INPUTLOST: Acquire (vtable+1Ch, 0x3B971A), then:
  - Acquire failed (`jl` at 0x3B971E): return, no input, no line;
  - Acquire taken, read again: read, or lost again ("mouse device is lost", the engine's line,
    0x3B97D2), or another failure (0x3B9704);
- any other failure: return at 0x3B9704, no input, no line.

So a device the game cannot Acquire (DIERR_OTHERAPPHASPRIO while another window is in front of
a foreground level, for one) leaves every poll empty, silently.

Patch 202 (the Rust patch `mouse_acquire`, `vostok/mouse_device.rs`) writes one line to the
patches' log each time the poll's outcome changes, never per poll. Three lohooks, nothing
changed in what they replay:

- `mouse.read` at 0x3B96DE (`lea eax,[esp+14h] / mov ecx,edi`, 6 bytes): read.
- `mouse.read_failed` at 0x3B9704 (`xor edx,edx / xchg [ebp+0],edx`, 5 bytes): EAX the failed
  HRESULT, EBP the mouse's lock (mouse + 30h, kept from 0x3B9695 to the returns).
- `mouse.acquire_join` at 0x3B97E8 (`xor eax,eax / xchg [ebp+0],eax`, 5 bytes): the failed
  Acquire's `jl` and the lost-device line's two paths join here. Only from the `jl` is ESI the
  mouse (EBP - 30h) and EAX Acquire's HRESULT. The line's paths leave the device (0x3B9724) or
  the line's frame (0x3B97DF) in ESI, so a join with ESI not the mouse is no failed Acquire.

The last outcome is one `Poll` (Read, Refused(code), Unread(code)) under a lock; it starts as
Read, since the game took the mouse before its first poll. A line goes out when a poll's outcome
differs from it:

```text
srp: mouse: cannot take the mouse: DIERR_OTHERAPPHASPRIO (0x80070005), exclusive, another window in front
srp: mouse: cannot read the mouse: DIERR_NOTINITIALIZED (0x80070015), non-exclusive, the game in front
srp: mouse: taken again
```

A code has dinput.h's name when it is one the device gives (DIERR_OTHERAPPHASPRIO = E_ACCESSDENIED,
E_HANDLE, DIERR_NOTACQUIRED, DIERR_OUTOFMEMORY, DIERR_NOTINITIALIZED, DIERR_INPUTLOST,
DIERR_INVALIDPARAM, DIERR_UNPLUGGED, E_PENDING, DIERR_GENERIC); others are given in hex. The level
is the mouse's +34h. The window in front is user32's GetForegroundWindow (not imported by the
game: GetModuleHandleA and GetProcAddress) against the mouse's +24h: "the game", "another window"
or "no window" (a locked or switching desktop). It is asked only for a line.

`check_mouse_acquire_026g.py` runs execute whole in both exes with the device stubbed
(`tools/check mouse-acquire`): the same device and engine calls, mouse state, return and kept
registers in every poll, and the lines above only from the patched exe, once per change. The
lost-device line's paths are run with a failed HRESULT's look in EAX: no line. A log line only:
nothing a match computes.

### 3.107 A reload left after the magazine is in (written 2026-11-26, README patch 205) — PROVEN in the code and under Unicorn; not run in a game

The full account, 0.69d0's and the content's seats: `reload-commit.md`.

- **The game's one load.** `weapon_core_reload_state_base::on_animation_end_impl` (0x310E40, thiscall,
  ret 8: `mov esi,[ecx+120h]` / `call load_magazine` 0x2E17D0 / the recoil's reset 0x332140 / `mov byte
  [esi+5F5h],0` / `mov byte [[esp+8]],1`) is slot 9 (+24h) of exactly six vtables, the plain 0xA14D14
  (303), 0xA15088 (311), 0xA151FC (314) and the sound handlers' 0xA04DEC, 0xA050D4, 0xA051CC; the clip
  end's callback 0x30DB60 calls it and sets the state's ended byte +12Dh. Nothing else of a reload
  touches the ammunition (its initialize puts a chamber-on-reload gun's round back, 0x30FDD2; its
  finalize 0x30E420 only unsubscribes).
- **The subscription the patch adds**, where the game subscribes the state to its clip's end
  (`"\x01"`): `reload.listen` 0x30DB0F (0x30DA60's `mov byte [ebp+134h],0FFh`, EBP the state) and
  `reload.listen_again` 0x30DC7C (0x30DBB0's `mov [ebx+134h],cl`, EBX the state), for a state whose
  vtable's slot 9 is 0x310E40: subscribe_event_channel (0x391C40: ESI the user's animation player
  +750h, the name `reload_commit`, a functor of the manager 0xA14CBC tagged 1 {the entry, adjustment 0,
  the state}, the state as the key, a null resource slot, 0; ret 14h). `reload.stop_listening` 0x30E476
  (0x30E420's `mov byte [esi+134h],0FFh`, ESI the state; the sound handlers' finalize jump there):
  unsubscribe_event_channel (0x3921A0: EAX the name, the channels, the key; ret 8). The functor's
  invoker 0x246200 calls the entry thiscall (the state, the animation_callback_params), as 0x30DB60.
- **The event** (`reload.commit_event`, the runtime callback): params +0 the state's weapon or its user
  (as 0x30DB74..0x30DB7B accepts), domain +20h 1: 0x310E40 with done bytes of the patch's: the
  magazine loaded, the recoil reset, +5F5h 0, the state not ended.
- **The end's load the same as the event's**: `reload.load_at_end` 0x310E41 (`mov esi,[ecx+120h]`,
  ECX the state): with +5F2h (chamber_a_round_on_reload) and +5F1h (chambered) set, +5E5h += 1 and
  +5F1h = 0 before the load (as 0x30FDD2..0x30FDD8). load_magazine is then the same twice as once.
- **Nothing new in a world**: the subscription is the state's own, made again by its deserialize.
- **The clips stay the first pick's** (added 2026-11-27, after rev74's report "broken when weapon
  shoots all bullets and does full reload"). Each selection of the player's animation
  (`base_player::select_animations` 0x2D9690, run by tick_animations 0x2D8EE0 while
  m_need_to_select_animations +33Eh is set: an input change 0x2D899D, the aim's tick 0x2E0A59, ...)
  calls the state's slot 8, and a two-clip reload picks its clips there from the rounds now:
  314's `get_weapon_lexeme` 0x30FE90 the empty clips for `weapon+5E5h == 0` (`sete bl` 0x30FEAC) and
  its slot 8 0x30FDF0 the empty hands (+168h, else +164h) the same way (`sete al` 0x30FE21); 311's
  0x30F5A0 the two shells' for `+5E5h != 1` (`setne cl` 0x30F5C4), its hands 0x30F4F0 for that and a
  stack (+538h, entry +22Ah) whose count (+260h) is not 1. The weapon pick writes
  m_index_of_animation_to_wait (+134h) = `(pick*8 + state+144h - [+130h]) >> 2` (0x30FEE4, 0x30F5FA),
  whose handle the end callback 0x30DB60 waits for (0x30DB8E). After patch 205's seat the rounds
  changed: an empty 314 reload picked the tactical clips at the next selection, started them, and
  waited for their end (a tactical reload played from its start, no bolt); a 311 one-shell reload
  the two shells'. The four lohooks `reload.pick_empty` 0x30FEC9 (EBX), `reload.pick_empty_hands`
  0x30FE24 (EAX), `reload.pick_two_shells` 0x30F5D7 (ECX), `reload.pick_two_shells_hands` 0x30F571
  (ESI), EDI the state each, set the pick to the clip set +134h names once it is not 0FFh (the
  weapon's: the last pick; the hands': this one's weapon pick, written before them). +134h is 0FFh
  from initialize (0x30DA60) and finalize (0x30E476), written by the first selection (the reload's
  start: its live counts, the game's pick), and a world's (0x30DC90 writes it, 0x30DC7C reads it).
  The 311 hands: the first pick's (its one-shell exception, an empty gun with one shell left) is
  kept without a state: with the two shells' clips the gun held none (a reload starts below capacity,
  0x2E3E01), so 0 rounds now is before the seat (the game's own pick), 1 the one shell's hands, 2 the
  two shells'. 303 (0x30E1F0, hands +154h) picks by the posture alone. 0.69d0 keeps its pick in a
  byte of the state (+2D8h, +2E0h; its expressions 0x2003904A0, 0x200390B60), serialized.
### 3.111 A second sight's side from the lobby movie: `46 05` (written 2026-11-26, README patch 207) — PROVEN in the code and under Unicorn; not run in a game

The Attachments window's Left/Right toggle of a weapon's second sight (UpgradeWindow.onSideButton,
SightPlace) calls `ExternalInterface.call("srp_set_upgrade_value", host, upgrade, value)` (three
AS3 uints; the value 0 left, 1 right). The exe makes it the lobby request the decal editor's accept
sends, `46 05 <active kit> <host> <upgrade> <u64 value>` (lobby_requests.md, items.md §3); the
server checks the side (session `items_rules::place_upgrade_with`) and sends the account after a
weapon's `46 05`, or after a refusal, so the movie redraws from what the server holds.

**Where a lobby movie call arrives** (PROVEN): GFx's ExternalInterface handler (0x2AF940) calls slot
4 of its handler's vtable (0x2AF966) with (movie, method, arguments, count). The lobby menu's handler
is its `survarium::flash_external_handler` base at +F0h (RTTI 0xA476C4, the hierarchy 0xA47700:
`handler@input` at +ECh, `flash_external_handler` at +F0h, `flash_function_handler` at +F8h),
vtable 0x9FFEDC, slot 4 = **lobby_menu::scaleform_callback 0x28C2C0** (thiscall, `ret 10h`): it
builds the event {movie, name, arguments, count, 0} on its stack and calls
**lobby_menu_logic::call 0x2812E0** (stdcall(logic, event), `ret 8`) with the logic at
ECX+5B8h (the menu+6A8h). call compares the name with its 70h names (0x9C56C8) and calls the
delegate of that index (logic+1C00h+20h×index, 0x2813AB; registered by name at 0x281750..: e.g.
`mov eax,29A830h` start_decal_edit's handler at 0x2817CC, stored by 0x283610 with the menu,
logic+2A24h, as its `this`); a name it lacks is logged when the engine's log asks (0x281351) and
answers al 0. The game's own named events (show_match_statistic, 0x271960) enter call directly,
not through scaleform_callback. The 0xF8h base's slot (0x28C280) is the function-name handler, a
second way in, which the patch does not need.

**The site** `lobby.callback` (0x28C2C0, a lohook of 7 bytes: `sub esp,14h / mov eax,[esp+18h]`,
branch-free; nothing aims inside): ECX the handler, the site's ESP+8 the name, +0Ch the arguments,
+10h the count (`survarium::lobby_callback_frame`). Its exit `done` is the function's own `ret 10h`
at 0x28C2FD (after its `add esp,14h`, so with the stack as at the entry), as hud.callback's and
options.callback's. Patch 207 takes `srp_set_upgrade_value` there (EAX 1, the menu's handlers' al
1; GFx's caller drops it) and leaves every other call to the game, unchanged.

**The engine call: send_apply_decal 0x270950, not accept_decal_edit 0x263950** (both read in full):

- accept_decal_edit (`void(ESI the lobby character, host, decal)`, `ret 8`) does nothing outside a
  decal edit (`cmp byte [esi+0D514h],0 / je 0x263A68`). In one it ends it: the edit flag off
  (0x263971), the preview's scene decal 999 taken away (0x263994 → 0x231B0), 0x225130(al 1) on the
  menu, and it reads the value from the edit's own state (+D548h/+D54Ch) and the record's index
  from +D52Dh (0x263A1A), then the markers (0x265F80). To use it the patch would have to open an
  edit's state on the menu's character (the flag, +D52Dh, +D548h) and leave it closed again with
  the movie's decal editor never told: its state is the decal editor's, not a side's.
- send_apply_decal (`void(lobby client, kit, host, cosmetic, low, high)`, stdcall, `ret 18h`) is
  the request and the client's write alone: `46` begun on the lobby link (0x37A0E0, which sends
  nothing without a link, 0x37A12A), `05`, the four values (0x270984..0x270A10), sent (0x379640);
  then the host found in the inventory (lc+1EA978h..+1EA97Ch, find_item_by_id 0x277AA0), its first
  record whose item id is the cosmetic's given the u64 (0x270A70..0x270AC6; nothing without one),
  and copy_account_items (0x270320: the account's items +1E78ACh made their inventory records
  again). accept_decal_edit calls it with the network client's lobby client (the client's vtable
  +3Ch, 0x219960: +1E0h) and its active kit (lc+1EA964h) (0x263A28..0x263A5C). It is the engine
  call: `engine_send_apply_decal` (engine_026g.tsv).

**The client's own copy.** send_apply_decal writes the bare value into the record whose item id is
the upgrade's. A weapon's records are srp's weapon kit (`weapon-kit`, weapon-kit.md): its second
sight is either the kit record's own (no scope, camouflage, muzzle or grip: the record of its item
id holds the wide kit value, bit 55 the side) or a dict id the kit of another item names (no record
of its id). In the first case the game's write puts 0 or 1 over the kit (the record becomes a plain
scope-slot record of the optic, the kit lost until the account comes); in the second it writes
nothing. So after the send the patch gives the host the records the server will hold — the host's
records unpacked (`Logical::unpack`), the second sight's side set, packed again
(`Logical::pack`) — only when they are the host's own with other values (the same count, each the
same item, dict id and slot), and runs copy_account_items again (`engine_copy_account_items`, ESI
the lobby client), as the send did after its own write. A host gone after the send (none in the
game: the send changes no vector) or other records: a line, the account sets it.

**The boundary** (upgrade_value.rs, parsed once): the method's three arguments are whole numbers
(a GFx uint, an int not below 0, or a Number; the native handlers read the +8 of theirs,
0x29A837); the value is a `weapon_kit::Side` (0 or 1): any other value sends nothing and writes
one line to the patches' log, once a run (`srp: upgrade_value: srp_set_upgrade_value(host,
upgrade, value): the value is no side ...`). The host and the upgrade are items of the account's
inventory, the host's records a weapon kit (only a weapon's are: srp's servers pack a kit for
`is_weapon` items alone) whose second sight is the upgrade (its own item id, or the dict id the kit
names being the upgrade item's): else nothing is sent (a refusal's line, at most one a second).
The same side again is sent (the server answers the account, the movie redraws).

**Checked:** `check_upgrade_value_026g.py` (`tools/check upgrade-value`, Unicorn): the callback
from its start to its return in both exes, the lobby menu's handler, logic, game, network client,
lobby client and inventory made up; the dispatch, the message's begin and send and kernel32's log
calls stubbed; send_apply_decal, its buffer growth, find_item_by_id and copy_account_items the
game's own. A weapon whose kit is its second sight's and one whose scope's kit names it (beside a
decal), each to either side, with uint, int and Number arguments: the request's bytes
`46 05 <kit> <host> <upgrade> <u64>` sent once, send_apply_decal reached with (the lobby client,
the kit, the host, the upgrade, the value, 0), the host's kit with the new side and its other
records as they were, copy_account_items twice; a value 2, 0xFFFFFFFF, 0.5 or -1, another item's
sight, a missing host or upgrade, an armour, a string or a missing argument: nothing sent, the log
line once in the run; each returns by `ret 10h` with EBX, ESI, EDI, EBP as at the entry and no
native dispatch, which the original makes each time; start_decal_edit goes to the native dispatch
with the same `this` and event in both. With the repair of the client's copy taken out, seven
cases fail. The patch's logic and the vostok wrapper have cargo tests. **Not run in a game.**

### 3.113 A filter whose temporary target was not made (written 2026-11-27, README patch 216) — PROVEN in the code and under Unicorn; not run in a game

**The report** (revision 73, 2026-11-26, an Artifact Hunt match, AMD, Windows 10, 2560x1440): an
access violation reading 10h at 0x2B3777 on the game's first thread (WinMainCRTStartup ->
engine_world::tick -> one_way_render_channel::render_process_commands -> renderer::render ->
render_flash_ui 0x13CED0 -> flash_renderer::present 0x2AF0F0 -> Renderer2D::Display 0x50D6A0 ->
the render queue -> PopFilters 0x527AC0 (HAL vtable +A8h) -> drawUncachedFilter 0x2B3E40
(+ACh, returning to 0x527C6B) -> PopRenderTarget 0x2B35F0 (+5Ch, returning to 0x2B4326); every
return address checked against its call). The players' dump holds the HAL (EDI 0x0CDB59E0): its
render-target stack (+1E8h data, +1ECh size, 2F0h an entry, the target at +0) after the pop is
[the main 2560x1440 target, **0**, the filter's 64x64 temporary just popped], its filter stack
(+1F4h, +1F8h size) empty, HALState (+8) 2BFh. EAX=2 EDX=0 ESI=3 EBP=0 as PopRenderTarget leaves
them reading the new top's `pRenderTargetData` (+10h).

**The stock defect** (PROVEN, the bodies read and run with Unicorn):

- `HAL::PushFilters` (0x2B3A50), an uncached primitive (cache state +18h 0, 0x2B3C64): with
  MaskStackTop (+1E4h) not 0 and no mask of its own it disables the masks (0x2B3C16..0x2B3C58:
  OMSetDepthStencilState, context vtable +90h, with +FC24h when the stencil is available +FB79h,
  else +FC28h when the depth buffer is +FB7Ah, the reference MaskStackTop), sets HS_DrawingFilter
  80h (0x2B3C5A), asks CreateTempRenderTarget (HAL +50h = 0x2B2BD0, call at 0x2B3CF0, the size at
  ESP+30h/+34h) and pushes its result with PushRenderTarget (+58h, 0x2B3D38) unchecked; with a mask
  of its own it then reads [result+10h] (0x2B3D7A); last, the filter stack gets {primitive, result}
  (0x2B3DFD).
- `HAL::PushRenderTarget` (0x2B3240) given 0 pushes the entry (its saved viewport and matrices) and
  returns (0x2B33C4..0x2B340D), the matrices already changed.
- `HAL::CreateTempRenderTarget` (0x2B2BD0) returns 0 when the buffer manager's
  (`RBGenericImpl::RenderBufferManager::CreateTempRenderTarget` 0x528900: sizes rounded up to 32,
  no memory limit here, +14h 0) texture creation fails, or when CreateRenderTargetView fails
  (0x2B2C49): Direct3D's refusal, out of memory or past its size limit.
- PopFilters (0x527AC0) pops the filter stack's entry, then drawUncachedFilter returns at once for a
  primitive without a target (0x2B3E7D -> 0x2B44C8): its PopRenderTarget (0x2B4324) never runs, and
  the null entry stays. PopFilters clears HS_DrawingFilter when its filter stack is empty (0x527C74).
- The next filter pushes a real target over it; its PopRenderTarget reads the new top's target, 0
  (0x2B3765..0x2B3777): the report's fault. A null entry on top (a filter nested in the failed one)
  is read by PopRenderTarget's first lines instead (0x2B3655, reading 8).
- `HAL::drawCachedFilter` (0x2B44E0), a primitive cached one pass from its target (state 1,
  0x2B4532): CreateTempRenderTarget for the last pass (0x2B4861, size ESP+2Ch/+30h), pushed
  unchecked (0x2B48F9) and popped (0x2B4A2A): a 0 faults at 0x2B3655.

**The patch** (the Rust patch `scaleform_temp_target`, two lohooks, `sites_026g.tsv`):

- `scaleform.filter_target` (0x2B3CFC, `mov esi,eax / mov eax,[ebx] / mov edx,[eax+58h]`): with EAX
  0, the masks' state set again as drawUncachedFilter sets it after its pop (0x2B4326..0x2B4360),
  HS_DrawingFilter cleared when the filter stack is empty, and the exit `unfiltered` to 0x2B3DFD:
  the filter stack gets {primitive, 0}, nothing is pushed, and PopFilters' drawUncachedFilter
  returns at its start as before. The content is drawn into the target below, unfiltered.
- `scaleform.cached_filter_target` (0x2B4863, `mov ecx,[esp+38h] / mov esi,eax`): with EAX 0,
  `FilterPrimitive::SetCacheResults` (0x5298C0) with 0, none, 0 (drawUncachedFilter's uncached
  result, 0x2B4312), and the exit `skipped` to 0x2B4A77: the end's loop sets its temporaries not in
  use and lets them go (the second still 0). The primitive is not drawn that frame; the next draws it
  through PushFilters.
- Each failure is logged with the size asked for, the 1st, 10th, 100th, ... of the run.

The trigger in the report is not known: the size asked for is the next report's. Rendering only: no
row in `../../crates/session/src/v026g/simulation_changes.tsv`.

**Checked:** `check_scaleform_temp_target_026g.py` (`tools/check scaleform-temp-target`) runs the
HAL's own PushFilters, PopFilters with drawUncachedFilter, PushRenderTarget, PopRenderTarget and
drawCachedFilter in both exes on a made-up HAL (its vtable's GetEvent, shouldRenderFilters,
CreateTempRenderTarget, the context's methods and the arrays' helpers answered): a failed target
with no mask, under a mask, with the primitive's own mask and nested in another filter leaves both
stacks as they were, the masks set again (stencil state, reference 2) and one log line; the next
filter's pop, the outer filter's pop and a made target as the original's; a failed cached pass lets
the cache go and leaves the stack. The original leaks the null entry and faults at 0x2B3777 (EAX=2
EDX=0 ESI=3 EBP=0), 0x2B3D7A and 0x2B3655. Two builds with a site's bytes the original's fail their
cases.

**Also** (the report's breadcrumbs): `weapon_pickup::died` recorded a death's breadcrumb at every
pass that simulates it (the frame's prediction and each rollback's re-simulation), 10 to 18 times a
death (864 of the report's 901 events); it is recorded once a life now, under the log line's guard
(`DEATHS_SAID`). `check_weapon_pickup_026g.py` checks one breadcrumb for a death replayed.

### 3.108 A 0.69d scene's local probes as 0.69d composes them (written 2026-11-23, README patch 203) — PROVEN in the code of 0.26g and the data; the 0.69d side from the earlier bytecode read; captured headless (probe-tiers-069d.md)

0.69d averages the probes of its local tier by their weights (`sum(w L) / max(W, 1)`) and shows the
global tier only where `1 - W` remains; 0.26g lerps each probe over the ones before it, so between two
abutting local probes the outdoor light of the global ones showed through (Rudnya's church nave, the
tester's reports of 2026-11-23). The whole of it: `probe-tiers-069d.md`.

- **The gate** (PROVEN): a probe with a radius below 0 (the 0.69d converter's mark of a local probe)
  in a scene whose `mie_fog_base_height` (scene_view+280h) is a 0.69d exposure profile's marker
  (33000 to 33999). Stock level_07's probe of radius -0.4 is in no such scene.
- **The compiles** (Rust `probe_tiers`, sites `probe_lighting_<gsba>.*`): the four box effects without
  smart attenuation compile techniques 2 to 7 after their own, three rounds through patch 178's
  return-to-the-technique's-start, each with its pixel shader (`environment_probe_tier_*`, content
  three-maps-021-lighting@16), blend and the weights' texture (rt 32).
- **The draw** (sites `env_probes.next`, `.technique`, `.done` in render_environment_probes
  0x180980): from the first local probe on, the local probes run three times (weights into rt 32,
  the light under them damped by what the weights cover, their light shared by the weights), then
  rt 32 is cleared back to 1 by the stage's own clear_surfaces (0x180820, a new `engine_026g.tsv`
  row) and the loop's render targets are bound again.
- **What changes:** the local probes of a 0.69d map (Rudnya v0.69's 62). Every other scene and probe
  draws as before. Rendering only: nothing a match computes or a world holds changes (no
  `simulation_changes.tsv` row, no world format change). Needs the lighting pack's programs: the exe
  patch, three-maps-021-lighting@16 and the map's pack (rudnya-069d@9, its local probes marked) ship together.
- **Checked:** `cargo test -p patches probe_tiers` (the rounds, the transitions, the gate). Captures
  (patch 176) of the reports page's views and the kept poses before and after, and of unmarked maps
  with and without the patch and the content (probe-tiers-069d.md). No Unicorn check.

### 3.114 An additional model takes its item's camouflage (written 2026-11-27, README patch 217) — PROVEN in the code and under Unicorn; not run in a game

**The report** (the owner, 2026-11-27, revision 74): "applying camo to exoskeleton doesn't paint
legs". exo-camo@1 (#2687) gave both exoskeleton bodies (1805, 1807) `camo_available` and `_aoac`
masks for their torso and legs maps. The torso was baked; the legs never were. The owner's
`streamed_textures` held about fifteen `<camo>4_7783…duty_03_torso_s1{d,f,n,s}.dds` bakes
from 11-27 04:47..04:49, one for each camouflage tried, and no `duty_03_legs_s1` bake. The log
asks for no legs `_aoac` and logs no failure: the bake was never asked for.

**Why** (PROVEN, the bodies read and run with Unicorn):

- profile_skin_visual_cook::on_configs_loaded (0x204560) begins each kit slot at record n, the count
  (0x204A20..0x204A58: EBX and [esp+18h]). For the slot's item it fills record n's
  camouflage_decal_cook_parameters (+34Ch):
  - its bake flag +C04h: `parameters/camo_available` (0x204BC4), 1 with decals (0x204F23);
  - with `data/camouflage`, the camouflage layer's names (0x204BEC..0x204D54: the name, `_nmap`, no
    fresnel, `_smap`, at P+520h, +5ACh, +638h, +6C4h);
  - the camouflage's file name in the bake's name (P+7A4h, 0x204DD2..0x204DF8), then the decals'
    part (0x204E54..).
- It counts the record (0x2054C3). Each `additional_models` entry is then a record of its own
  (0x205520..0x205607): its tag, base_model and part_name (or the `_hud` pair) and material. The
  entry gets nothing more: no camouflage, no flag, no name. An entry with neither model is skipped
  (0x205596).
- Then the item's bake name gets its model's file name (0x205622..0x205638: 0x204500 gives the text
  after the path's last `/`) and the slot ends at 0x20563D.
- bake_decals (0x129830) asks a class-6Ch bake for each record whose +C04h is set (0x1298EB), with
  the surface the record's index (P+794h, 0x129935). An additional model is never baked, so a
  camouflage paints an item's first surface (`part_name`) alone. The exoskeleton bodies' legs are
  such a model (Duty's `additional_models[3]`, Freedom's `[2]`).
- camouflage_decal_cook_parameters (0x119760, 8B8h bytes): two decal layers of 270h at +0, the
  camouflage's four names (8Ch buffer_strings, 80h of room) at +520h..+6C4h, an identity float4x4 at
  +750h, the bake's name at +7A4h over 104h bytes.

**The patch** (the Rust patch `additional_camo`, one lohook, `sites_026g.tsv`):

- `skin_cook.item_done` (0x20563D, `mov eax,[esp+6Ch] / mov [esp+70h],eax`, 8 bytes).
  - No relocation falls in it (the .reloc table).
  - Three jumps land on its first byte and none inside it: 0x204A9F (an empty slot), 0x2051C5, and
    0x20540A (an item without a model).
  - EBX is record n. The slot made a record when the count is past n.
- When record n bakes a named camouflage (+C04h set, P+520h not empty), the handler reads the frame's
  entry ([esp+20h]). It classifies each of its `additional_models` entries as the native does: a
  model (the `_hud` pair or `base_model`) or skipped. Each model that has `camo_available: true`
  gets the item's camouflage on its record (n + 1 + its index among the models):
  - the four names and both matrices (P+4E0h, P+750h);
  - +C04h set;
  - a bake name of the camouflage's file name and its model's (`camo_atlas_m81_woodlandduty_03_legs_s1`);
  - no decals: they are placed on the item's own surface.
- An entry that is no table, or entries that make another count of records than the cook's: nothing
  is painted, and a line is logged (the 1st, 10th, 100th, ...). An entry without the key is as
  before, and no stock entry has it.
- bake_decals then bakes the record's surface as it bakes the item's: the surface's own
  `<diffuse>_aoac` decides what is painted, and none leaves it as it is (0x12E8E9).
- The two exoskeletons' legs have file names no other model has (`duty_03_legs_s1`,
  `freedom_exo_legs_s1`, exo-camo@1). So their bakes are theirs, as the item's are.
- Content: exo-camo@2 sets `camo_available` on the legs' entry in the four data tables of both bodies.

Cosmetic: the look only, the lobby's and a match's. No row in
`../../crates/session/src/v026g/simulation_changes.tsv`, and nothing in what a game writes.

**Checked:** `check_additional_camo_026g.py` (`tools/check additional-camo`) runs the game's own code
from the item's additional_models read (0x2054C9) through the site to the loop's test (0x205645), on a
cook data made by the game's constructor (0x127C30), then bake_decals' record loop
(0x1298CC..0x1299B8) on it.
- The Duty and Freedom bodies' legs bake with the item's camouflage and their own names. So does a
  HUD model after a skipped entry. The original bakes the item's surface alone.
- These leave the cook data byte for byte the original's: no key, `camo_available: false`, an item
  that bakes no named camouflage (no flag, decals only), a slot with no record, and entries that do
  not tell which record is whose (logged).
- The registers and the stack after the site are the original's.
- A build without the hook fails the Duty, Freedom and HUD cases.

**Not run:** a game. The bake's look on the legs was only rendered offline for #2687.

### 3.115 The player's weapon view (written 2026-11-27, README patch 219) — PROVEN in the code and under Unicorn; not run in a game

The owner, 2026-11-27: the sights of revision 74 should be customizable, not old or new. The settings,
their defaults and ranges, the scopes' surround and what to look at are in `weapon-view-settings.md`.

**The angles** (patch 161's lens, `attachments/view.rs`):

- `weapon_view.camera` (0x1F3505) reads the five console variables once a frame.
- `srp_weapon_fov_world` gives no lens: the foreground pass keeps the world's projection, as
  revision 73.
- Otherwise each of the gun's two factors is multiplied by its scale before 0.69d0's interpolation
  (`Profile::focal_at`): the hip's, and the sights' or the scopes' by what the gun is aimed through
  (the table's `Relief` of its fitted optic). A scale of exactly 1.0 gives revision 74's floats.
- `weapon_view.no_gun` takes the hip's scale.
- `trig::focal_length` takes half-angles up to 90 degrees: past 45 it is sin / cos of the
  complement, each fdlibm kernel within its range; to 45 its floats are unchanged.

**The eye** (patch 219, two lohooks):

- `hands_ik.aim_alignment` (0x295AA5, order 2, after patch 172) reads the call's pushed argument:
  `[esp]`, the `Item` bone's matrix (EDI = [ebp+0Ch] plus its index x 40h, pushed at 0x295AA4;
  `hands_ik_frame.item`). The weapon at `[esp+1Ch]` must be the one the camera sampled; then
  `-shift` times that matrix's third row is kept for the return.
- `hands_ik.aim_aligned` (0x295AB2, `movss xmm0,[esp+0Ch]`, 6 bytes; no branch into 0x295AB3..B7; ESI
  the result, esp+24h of the site) adds it to the result's translation. Then comes the progress's
  blend (0xEF780 below 1) and the copy to the `Weapon` bone (0x295AFA).
- **Why that is the aim offset `shift` larger.** calculate_aim_alignment gives
  `inverse(T(0,0,a) x rotY(pi) x L x B) x Item`. With `a + s` that is the same matrix times
  `Item^-1 x T(0,0,-s) x Item`, a translation of `-s` times Item's third row (row vectors).
- The shift: minus the player's centimetres (farther), for iron sights no more than
  `aim_offset_026g - [+6D8h]` nearer, +6D8h the translation z of the aim offset matrix (the cook makes
  it at 0x24A8E7 with 0x573C0, the identity at 0x24A8F2 without the key). A sight in the gun's eye
  plane: `Relief::shift` (never within 6 cm of its reticle).
- Nothing is written to the weapon. The camera, the `Item` bone and everything a world holds are
  as they were.

**The Settings' call** (`options.callback`, order 5): see `weapon-view-settings.md`.

**Checked:** `check_attachments_026g.py` and `check_weapon_view_options_026g.py`, as
`weapon-view-settings.md` says. `check_aim_pose_026g.py` still passes: it stops at the call's return,
before the new site.

**Not run:** a game.

### 3.116 A material's own shaders, constants and textures (written 2026-11-28, README patch 221) — PROVEN in the code and under Unicorn; captured headless on Cologne (v0.69)

The owner, 2026-11-28, on Cologne (v0.69)'s river ("it doesn't let light through as easily and
tints it and doesn't have on the surface the same detail"): 0.69d's water program translated for
0.26g, under its own name, drawn only for the ported materials; "I like patching exe, we can do
that more often". The program and its pack are resource-porter's (`shaders/forward_water_069d.ps`,
`scripts/build_water_069d_shader.py`, the pack `water-069d`; `docs/porting-water.md`).

- **Why the exe** (PROVEN). 0.26g cannot compile a program at run time (build 802's cook has its
  recompile arm compiled out); every program is a blob, `shaders/sm_4_0/<family>.ps/<permutation>`.
  A material picks its effect class by `effect_id`; the class's compile names the families in code:
  `effect_fstage_simpe_water_materials::compile` (0x1E5FE0) passes `forward_water` (technique 0) or
  `forward_water_local_reflections` (1) to compile_begin (0x1E6017..0x1E6037), binds
  `engine/water_waves2` as t_normal_map (0x1E6048) and sends `packed_water_parameters_0`,
  `foam_intensity` and `soft_intersection_factor` (0x1E6211..0x1E62C5). No material field names
  a program.
- **The mechanism** (one shared module, `material_shaders.rs`; every material effect but the
  texture site). A material's effect table (the tree its compile merges, `material/<stage>/effect`)
  may hold:
  - `srp_pixel_shader = { from, to }`: compile_begin's begin_pass (`material.begin_pass`,
    0x1CD1B6, the pushed PS slot at [esp], `compile_begin_frame.pixel_shader`) gets `to` when the
    pass's family is `from`. Every material effect's every pass goes through compile_begin, so a
    new effect class needs no new hook for its program.
  - `srp_constants`: an array of `{ name, value = [x, y, z, w] }`, sent with set_constant<float4>
    (0x1A8900) at compile_begin's epilogue (`material.begun`, 0x1CD361: the five pops before
    `ret 18h`, where the cache pass's jne and the build's fall-through meet; EBP the compiler,
    ESP+28h the merged tree), after begin_pass and before the effect's own constants. A set keeps
    a name's first value and a program without the name skips it
    (`shader_constant_table::apply_bindings` 0x3D7F40), so a native program is not affected.
  - `srp_textures`: an array of `{ slot, texture_path }`, bound at an effect class's own texture
    site in place of its block, through `texture_for`: the forward water's t_normal_map
    (`water.normal_texture`, patch 130's site, now a chain: this patch's handler order 1, patch
    130's 0.21 wave normals 2; a material has one key or the other). Another class takes part with
    a lohook of its texture block calling `texture_for` (set_texture copies the path, 0x3D9921).
  - A name from a config is copied into the arena's pool (`vostok::names`, 4 KiB, append-only)
    before the engine gets it: begin_pass keeps its names by name, and the config lives as long as
    its compile data. A malformed key is logged and left out; a material without the keys compiles
    exactly as before.
- **The program's permutation** (PROVEN in the data, as patch 130's twins). `shaders/masks` lists
  no define for `forward_water_069d.ps`, so every pass asks for its one blob, 67 `_`. The pack's
  blob is compiled for vertex input type 1 (the static meshes a water plane is: 0.26g's own
  forward_water.ps of that type reads TEXCOORD0..2 the tangent-to-view rows, 3 the world position,
  4 the view position) with the cascaded shadow; native's `_3__2_1..._1` permutation (shadow map
  quality 3, shading 2, type 1) is what the river drew with before (a capture with every
  permutation's blob replaced by stripes of its own period).
- **Cost**: the program is 398 instruction slots (261 without the shadow); 0.26g's forward_water.ps
  of that permutation 381, 0.69d's forward_water_stage_default.ps about 200.
- **What changes:** what a marked material draws. Nothing a match computes; no row in
  `../../crates/session/src/v026g/simulation_changes.tsv`.
- **Checked:** `check_material_shaders_026g.py` (Unicorn, patch 130's harness): compile_begin whole
  in both exes for three families and six configs (the family swapped exactly when `from` is the
  pass's, the constants sent in order and a malformed one skipped, nothing else changed, ret 18h
  and the callee-saved registers); the forward water's compile to past its t_normal_map: our
  program and the material's normal map for a marked material, patch 130's for srp_water_v021d, the
  original's otherwise. The patches crate's tests and Clippy; the self-test. Captured headless
  (capture.py) on Cologne (v0.69): the river drawn by the program (map 543, ground_03 and four views
  from above against 0.69d). Rudnya (v0.69)'s pond (a native water material) from above, two poses,
  three runs (the original revision, the patch, the original again): the patch's frames differ from
  the original's as two runs of the original differ from each other (mean 1.3 to 2.7 of 255, grass
  and water move between runs), no frame is pixel-identical run to run.

### 3.118 The IK solver's locator names without vsnprintf (written 2026-11-28, README patch 226) — PROVEN in the code and under Unicorn; measured in a replay; not played

**The names** (PROVEN, read in the exe). hand_to_weapon_ik_solver::set_weapon_locators (0x392AE0,
`ret 8`: the solver, the weapon's model instance; from weapon::activate 0x244644, 0x246AB5 and
0x291F7F, each world restore activating every player's weapon again) makes for LeftHand and
RightHand (0xA21108, 0xA210FC) the names "%s_idle", "%s_reload", "%s_reload_pivot", "%s_lobby"
(0xA23544, 0xA2354C, 0xA23558, 0xA23568), twice each (the first-person and the third-person
records), sixteen calls of fixed_string<32>::createf (0x20B410; EAX the string, the format and its
argument on the stack, cdecl; these three its only callers in the exe). createf sets the string
{+0 begin = +0Ch, +4 end, +8 begin + 20h, +0Ch 32 bytes} empty and calls
buffer_string::appendf_va_list (0xE45D0): _alloca of capacity - begin bytes, _vsnprintf_s
(0x420EF7) into them with that count, the bytes written copied at the end one by one, a NUL after
them. An output that does not fit gives -1, and the copy then runs towards the end of memory (the
game's own crash; no name here is longer than 22 bytes).

**Where it costs** (the replay of match 4424, 16 players, revision 75): createf and the CRT under
it about 1 % of the simulation thread's samples.

**The patch** (`locator_names_026g.asm`, a `code` hook at 0x20B410: its six bytes `push edi / mov
edi,eax / lea eax,[edi+0Ch]` a jump; nothing branches into them). A format "%s" followed by text with
no '%' in it, a non-null argument and at most 31 bytes of output in all: the string's begin, end and
capacity as the original sets them, the argument's bytes, the text's and a NUL written into its 32
bytes (the bytes past the NUL untouched, as the original leaves them), EAX the string. That is what
_vsnprintf_s writes for "%s" and plain text. Anything else: the original's three instructions, then
0x20B416.

**What changes:** the time. The same strings, so the same locators found; nothing a match computes
changes, no row in `../../crates/session/src/v026g/simulation_changes.tsv`.

**Checked:** `check_locator_names_026g.py` (Unicorn 2.1.4; `tools/check locator-names`), the CRT's
_vsnprintf_s a model ("%s", "%%", -1 when the output does not fit): createf in both exes on the game's
sixteen names and 3000 seeded formats and arguments (lengths around 32, empty ones, "%%" and "%s" in
the text, formats not starting with "%s", a null argument): 0 differ (2115 written by the patch, 488
past 31 bytes fault in both); set_weapon_locators whole on 200 made-up models whose get_locator
(vtable +24h) finds some of the names: the same names asked in the same order, the same records.

### 3.117 The broadphase's ray walk with its stack on the stack (written 2026-11-28, README patch 225) — PROVEN in the code and under Unicorn; measured in a replay; not played

**The walk** (PROVEN, read in the exe; Bullet's btDbvt.h, DBVT_INLINE rayTestInternal).
btDbvt::rayTestInternal (0xB5CA0) is stdcall with eight arguments (root, rayFrom,
rayDirectionInverse, signs[3], lambda_max, aabbMin, aabbMax, the BroadphaseRayTester; `ret 20h`;
ECX unused: `rayTo` is gone from the compiled code). Its only caller, btDbvtBroadphase::rayTest
(0xB4FE0), walks m_sets[0] then m_sets[1], each when its root is not null, with the callback's
m_rayDirectionInverse (+10h), m_signs (+20h) and m_lambda_max (+2Ch, by value). The walk pops a node,
computes bounds[0] = mi - aabbMax and bounds[1] = mx - aabbMin (SSE subss) into the stack frame,
reads them back as two 16-byte vectors (a store-forwarding stall each), runs btRayAabb2 on them
(subss, mulss, comiss: tmin > tymax, tymin > tmax, the max and min, the same for z, then
lambda_max > tmin and tmax > 0), pushes childs[0] (+24h) then childs[1] (+28h) of an internal node
that passes and gives a leaf that passes (childs[1] 0) to the tester's callback: ECX = [tester],
`push [node+24h]` (its proxy), `call [vtable+4]` (process, `ret 4`). Its stack is a
btAlignedObjectArray: btAlignedAlloc (`[0xA7AAF0]`, through bullet_alloc into the multithreaded
arena) of 128 pointers (200h bytes, 16-aligned), all 128 zeroed, doubled when two more do not fit,
freed (`[0xA7AAF4]`) at the end. gNumAlignedAllocs/Free (0x1F1D38C/0x1F1D390) are only ever
incremented in the exe.

**Where it costs** (the replay of live match 4424 with 16 players, revision 75, 2026-11-28, the
in-process sampler of `private/perf-2026-11-28`): of the simulation thread's samples, the walk's own
code 6.7 %, the allocator under it 7.2 %, bullet_free 0.3 %. Its callers are the character
controllers' sweeps (btCollisionWorld::convexSweepTest from step_down_sweep_test_impl,
step_forward_impl and can_straighten) and the ray tests (bullets, srp's patches' engine_ray_test).

**The patch** (`dbvt_ray_026g.asm`, a `code` hook at 0xB5CA0: its six bytes `push ebp / mov
ebp,esp / and esp,-10h` a jump; nothing branches into them). The same walk:

- the stack is 256 pointers of the patch's own frame; an internal node whose two children do not
  fit walks its subtree in a call of the patch itself (the same arguments, that node as the root).
  The stack is LIFO, so in the original too that subtree's leaves are the next ones given, in the
  same order (the node's test is made again: a pure compare);
- for each axis the offsets of bounds[signs[a]] and bounds[1 - signs[a]] in a node (mi or mx) and
  their subtrahends (aabbMax or aabbMin) are chosen once a call; the ray's origin and inverse
  direction are read once a call (const references in Bullet: the callbacks, btSingleRayCallback
  and btSingleSweepCallback, do not write them);
- each node: the six bounds (node - aabb, subss), then the x and y slabs ((bound - from) * inverse,
  subss and mulss), their four compares, the z slabs and their compares, lambda_max > tmin and
  tmax > 0: the original's operations on the same operands in the same order, comiss and the same
  jumps (NaNs go where they went), no store and reload;
- the callback as the original calls it (ECX = [tester], [vtable+4], the proxy pushed); nothing is
  kept in XMM registers across it.

**What changes:** the time, and gNumAlignedAllocs/Free no longer count these blocks. The same
leaves reach the same callbacks in the same order with the same floats, so nothing a match
computes changes; no row in `../../crates/session/src/v026g/simulation_changes.tsv`.

**Checked:** `check_dbvt_ray_026g.py` (Unicorn 2.1.4; `tools/check dbvt-ray`) runs
btDbvtBroadphase::rayTest whole in both exes, the allocator's pointers a model that hands out
blocks and checks each free: 3000 seeded cases (trees of 1 to 300 leaves and a second of up to 40,
boxes that hold their children and 15 % that need not, 2 % of coordinates 0, -0, infinities, NaN,
denormals or 1e30; rays of every direction, an axis of 0, 1 % of inverses special; lambda_max 1,
in [0, 1], in [-1, 3], 0, NaN, 1e30; cast boxes of 0, of up to 5 and 5 % inverted), 40 chains
of 200 to 1200 internal nodes whose boxes are the whole space, and 300 chains of 260 to 1500 whose
boxes are their children's union over small leaf boxes (the ray leaves the chain at some depth, so
the patch's own call is given the arguments that decide its subtree's leaves). The callback's process
is a stub that records ECX and the proxy and leaves random EAX, ECX, EDX and XMM0..7. 0 cases differ
(18594, 22973 and 7028 leaves); the patch called itself 27 and 634 times in the two deep sets (the
check fails if it never does); the original made 6236 allocations, all freed, the patch none;
instructions 22.5 M -> 11.5 M, 5.0 M -> 3.1 M and 40.5 M -> 21.7 M (the allocator a stub). The check
fails when the last compare's `jbe` is made a `jb`, and on each of four mutants of the recursive call
(aabbMin and aabbMax swapped, lambda_max not passed, the overflow test one off, the inverse direction
passed for the signs).

### 3.121 Any quick place on any quick key (written 2026-11-29, README patch 256; the rules: `quick-slots.md`, "Any place on any key") — read in the code; built, not run (no Unicorn check yet), not played

The owner, 2026-11-29: "the idea is to move them all around somehow". Each kit keeps an order of its
six quick places (`quick_order::Order`, srp's); the local game maps its player's keys by it.

- **The input** (PROVEN in the code). process_first_person_mode sets bit 14 + n for quick use n + 1
  whatever the action's state (0x242034..0x2420C7); its end (`input_builder.end`, 0x2421B0, the early
  exit 0x241284 too) is patches 252's (-2), 206's (-1), 149's (0) and 78's (1). Patch 256's handler
  runs first (-3): each pressed key's bit becomes the bit of its place's walk ordinal
  (`Order::keys` over quick_slot_to_inventory_slot 0x2FE7F0 for ordinals 0..5, to its first 17h:
  `vostok::quick_keys::Walk`); a key with no place sets none. The others add and read ordinals as
  before. process_quick_slots (0x2D8D80) and everything after it are the game's.
- **The hud** (PROVEN in the code). update_local_player_state's loop (0x23B792..0x23B7B1): cell n
  (EDI) from ordinal n, `cmp eax,17h / jz 0x23B7B3` at 0x23B79B, `lea eax,[ebx+eax*4+10Ch]` and
  update_quick_slot (0x23A200: the item's info against the cell's cache at ui+1B5Ch + n x 8, drawn
  when it differs or when there is no item or an artefact) at 0x23B7A0..0x23B7A8. The `code` hook
  `hud.quick_walk_end` (0x23B79B, five bytes) jumps on to 0x23B7A0 with EAX as the walk gave it. The
  lohook there (`quick_slots.activity`, order -1, before patch 77's activity at 0) decides: the
  cell's key's place: EAX that ordinal's slot, Continue (patch 77 and the `lea` follow); no place
  while a later key has one: clear_quick_slot (0x23A380, ESI the ui, the cell pushed, ret 4: what the
  hud's reset calls for all six at 0x23B5C1) and the cell's cache written 0 (the reset's memset at
  0x23B5D7), only when it is not 0 already, then exit `next` (0x23B7AD); otherwise exit `end`
  (0x23B7B3). Patch 77's handler now returns its generated exit type (the site has exits).
- **The order** is srp's block's entry 9 (three bytes a kit, nine a place), read at both options
  reads (orders 9, after patch 156's 8) and dropped at game_world::on_deactivate (order 6); none, or
  an entry srp does not send (a nibble 14 or 15, a place twice): the game's own order, logged. The
  player is the site's (EBP: the network client's local player) or the builder's local player, by
  its place and kit (+115h).
- **What changes:** nothing a match computes (the input's bits are the walk's ordinals). The
  options carry a new entry (srp-validate's options check takes it; the game's own 0xE4 check bounds only the LZMA2, and other patches step over an unknown tag).
- **Not run:** Unicorn (a check is to be written: the builder's end, the hud's loop with gaps and its
  end, patch 77 after it), a game.

### 3.120 Six quick places in all, the oxygen tank's among them (written 2026-11-29, README patch 254) — PROVEN in the code and under Unicorn; not played

The owner, 2026-11-29: "the idea is to have total 6 slots including oxygen tanks" (`quick-slots.md`).

- **The keys** (PROVEN). Quick key `n` (0..5) is `inventory::quick_slot_to_inventory_slot` (0x2FE7F0):
  the table 0x925FD8's slots (the pockets 13..18, the back 3, the other armour) whose item's kind
  (+24Ch, `inventory_item::inventory_item`'s second argument, stored at 0x2FFBCD: 1 for a medkit, a
  grenade set, a trap set, an artefact and an oxygen tank, 0 for armour, a booster, a weapon) is set
  and that is no artefact (vtable +58h), then every container. The hud's six are the same
  (`update_local_player_state` 0x23B796).
- **The containers** (PROVEN). `setup_from_profile` opens `min(artefact slots, 13h - first)` of them
  from `first`, the first quick slot with no item (0x2FD1C3..0x2FD291), and stores the count at
  0x2FD29F (`mov [edi+16Ch],al`; ECX `first`, EDX the range's pointer, stored next at 0x2FD2A5). The
  tank (slot 3) is outside 13..18: with it, the container past six keys had no key and no hud cell.
- **The patch** (`tank_place_026g.asm`, the Rust patch tank_place's one `code` hook at 0x2FD29F): with
  an item of oxygen_tank's vtable (0xA1C874) in the back slot (+118h) the count is at most
  12h - `first`; then the store and back at 0x2FD2A5. EDX is pushed and popped; every other register
  but AL is the original's.
- **srp's half:** `KitLayout::pockets` is at most five beside a worn tank, so a kit never holds six
  pockets' items with it (the sixth's goes to the storage; `KitPockets` closes the last plain pocket,
  the perks' slots keep theirs) and the tank always has its key.
- **What changes:** what a match computes (one container fewer with a tank where the six are full):
  `simulation_changes.tsv`'s `next` row. The world format is the same (a count the validator already
  bounds by 19 - the range's start).
- **Checked:** `check_tank_place_026g.py` (Unicorn): setup_from_profile's end in both exes for every
  first slot 0Dh..12h and every count, the back empty, a backpack (armor's vtable 0xA1C944) and a
  tank: the count the original's but with the tank, the pointer and the registers the original's.
  **Not run:** a game.
### 3.119 The oxygen tank's key pressed for the player at a spawn (written 2026-11-29, README patch 252; the rules: `tank-autostart.md`) — PROVEN in the code, the builder and the match's end run with Unicorn in both exes; not run in a game

The owner, 2026-11-29: a tick in Settings that starts the oxygen tank at a respawn. The player's own game presses the tank's quick key for him, through the input a key makes: nothing a match computes changes.

- **The tank's key** (PROVEN). `oxygen_tank::action` (0x33E3A0, vtable 0xA1C874 slot +2Ch, `ret 8`): pressed (the byte at ESP+4) with air left (`cmp [ecx+26Ch],0`) it calls `set_active` 0x33E400 with AL = (+268h == 0): a toggle. A press on an on tank turns it off, so the patch presses only a tank that is off with air (`ItemClass::OxygenTank(Readiness)`, `inventory.rs`, the class the item keys of patch 149 read too). It reaches the tank as a quick key does (3.105: `process_quick_slots` on a changed bit, `inventory::action` 0x2FCAA0).
- **The input** (PROVEN). `on_before_processing` (0x241090, the handler's vtable 0xA04048 +14h) sets the mask +33Ch to 0 every frame (0x2410D1); `on_after_processing` (0x241170, +18h) builds it with `process_first_person_mode` (0x241250) in mode 0 (0x2411CE) and in mode 2 through `process_third_person_mode` (0x2421C0: 0x2421D6, 0x2421E3), the builder's only callers (every rel32 call and pointer of the image). `game_world::tick` (0x1F77E0) sends it when it changed (`input_changed` 0x1F64C0, 0x1F7872), for a living player (+33Ch) whose handler builds (+35Dh): `change_local_input` (0x1EEDE0, 0x1F7923) → `game_world_core::change_input` 0x1FAB50, the relayed inputs' path; the last sent (+344h) is the mask, sent or not (0x1F7944). The simulation applies an input at its time through `player::apply_new_input` 0x1F36D0 (the world's events) → `base_player::apply_new_input` 0x2D86E0, which acts on the edges against the applied mask +330h (zeroed by a spawn, `base_player::initialize` 0x2DAC99).
- **A life** (PROVEN). `base_player::initialize` (0x2DAC00) writes the spawn time to +328h (0x2DAC43, m_inserted_time_in_ms), which the player's serialize writes (0x2DB2FE): a re-simulation and a loaded world give a life the same value. `fields_026g.tsv`'s `player.spawned`, the key patches 76 and 196 already take for a death.
- **The patch** (`rust/patches/src/tank_autostart.rs`, `tank_autostart.toml`): at `input_builder.end` (0x2421B0), order -2 of the chain (patch 206's second sight -1, patch 149's keys 0, patch 78's chord 1: the bit is a quick key's to them), it reads the handler's game world's network client's local player (none, not alive, or a replay's client: no life) and the first of the six quick slots holding an oxygen pack, and steps one machine (`step`: `Waiting`, `Pressing(life)`, `Done(life)`): a new life with `srp_tank_autostart` on and its tank off with air is `Pressing`, its quick-use bit (14 + n) set at each input until the tank reads on (then `Done`); a death while pressing is `Done`; the same life again is nothing. `game_world.deactivate` (0x1F9520, order 5) puts it back to `Waiting`: the next match's lives are new whatever their times. The setting is patch 83's (`hud_options::TANK_AUTOSTART`, user.cfg, the Settings' `root.srp_check_option`); the tick is the Gameplay tab's left column's last row (`Settings.as`).
- **What changes:** only the bit a key makes. No new bit, no simulation change: no row in `simulation_changes.tsv`; the other games, the server, bots (the server's inputs) and replays play the relayed input.
- **Checked:** `check_tank_autostart_026g.py` (Unicorn; `tools/check tank-autostart`): `srp_tank_autostart` registered by configs.start (0x1EA210) and set as its byte; `process_first_person_mode` whole in both exes over a made-up local player and kit (bandages, the tank on the back: quick slot 2): off, nothing; on, a new life's first input is the original's mask for the slot's quick key down (alone and over forward), held while the tank reads off, released once on, nothing when off again in that life, dead, the same life again, dead while pressing; a new spawn time presses again; a tank on or empty, no tank, a replay's client: nothing; `on_deactivate` run to past its lohook (its first instructions done) forgets the match. `check_hud_options_026g.py` (the eighth setting), `check_item_hotkeys_026g.py` (the keys' masks with this hook in the chain), the crate's tests and Clippy, `scripts/hud-options/check.sh` (the tick in Ruffle). **Not run:** a game.
