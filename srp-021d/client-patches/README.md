# Client patches for 0.21d (build 2010)

What a copy of the **original** Survarium 0.21d needs to play on this server:
a patched `survarium.exe` and the login certificate. The game is not here;
the tools below work on your own copy. The patched exe itself is never
published.

| | |
|---|---|
| Original exe | `game/binaries/x86/survarium.exe`, 10 463 352 bytes, sha256 `def82eeaed9d544b2e1c1e0ec971f7359c24a942dd52ace6b45e6d82e7c34a0a` |
| Result | the same size, sha256 `e20b043a1e0095ce1d048ffeb82904e1bda92bb15bc5f7a5b50e3f325cdb18db` |
| Checked | 2026-10-12: the tools here, run on the original, give exactly the exe and the certificate of the players' download of skhid.link (`Survarium-0.21d-srp-files.zip`), byte for byte |

## The files

| File | What |
|---|---|
| `patch.py` | Builds the patched exe from the original and the two assembled files. Python 3 |
| `snapshot_upload.asm` | The upload code and its two hooks (nasm source) |
| `battery_spawn.asm` | The mode 3 battery fix (nasm source) |
| `survarium_login_server.crt` | The login certificate (the same file as `../certs/survarium_login_server.crt`) |
| `lobby_menu.py` | Optional: fixes two bugs of the lobby's Flash UI inside `resources.db` |
| `spawn_model.py` | A model of the battery rule, original and patched (shows the bug; changes nothing) |
| `ssao_contact.ps` | Optional patch 6: the ambient occlusion's new pixel shader (HLSL source) |
| `ao_contact.sh` | Builds patch 6's two shader blobs from it (fxc under Wine) |
| `ao_contact_db.py` | Adds those blobs to `resources.db` as new files (`--restore` takes them out) |
| `check_ao_contact.py` | Patch 6's Unicorn check: the SSAO effect's compile in the original and the patched exe |

## How to apply

nasm is needed once, to assemble the two sources (nasm.us; 2.16.03 was used):

```
nasm -f bin snapshot_upload.asm -o snapshot_upload.bin
nasm -f bin battery_spawn.asm -o battery_spawn.bin
python patch.py <game>/binaries/x86/survarium.exe <out>/survarium.exe snapshot_upload.bin battery_spawn.bin
copy survarium_login_server.crt <game>/resources/ssl/survarium_login_server.crt
```

(`snapshot_upload.bin` is 373 bytes, sha256 `f48b8d42…3759`;
`battery_spawn.bin` is 288 bytes, sha256 `7ec2b47a…8bdd`.) Put the result in
place of `game/binaries/x86/survarium.exe` (keep the original) and start it
from that folder:

```
survarium.exe -localization=english -client=<host>:1234 -minimum_resources_memory_size=768
```

Without `-minimum_resources_memory_size=768` some maps run out of memory
while loading.

## What each patch does

Addresses are virtual addresses in the original exe (image base 0x10000;
file offset = address − 0x10C00). Every site is compared with the original
bytes first, so another build or an already patched file is refused.

### 1. The single-instance check

- **Where:** two bytes at 0x1267A, `jnz` (75 22) becomes `jmp` (EB 22).
- **Why:** so that several clients run on one PC (testing). Not needed to
  play.

### 2. The snapshot upload ("option B"; needed for any match)

- **Why:** 0.21d matches are lockstep: every client simulates, the server
  only relays inputs. A client can start or rejoin only from a snapshot of
  the world, and the original server made that snapshot itself. This server
  does not simulate the game, so a client must send its world when the
  server asks (message 0x59). A stock client has no code for that, and
  nothing else in it can produce a snapshot.
- **Where:** 361 bytes of new code in the zero padding after `.text`
  (0x6A1E0B), and two 6-byte hooks into it (`jmp` + `nop`): at 0x1A27A8 in
  `network_client::on_match_ready`, before the 0x42 is sent, and at 0x1A16B1
  in `on_match_packet_received`, the 0x59 case. The new code serializes the
  client's world with the game's own `game_state_history_item::serialize` and
  sends it. No header changes.
- Detail and the other ways that were weighed:
  `../docs/notes/option_b.md`, `option_c.md`.

### 3. Mode 3 batteries

- **The bug:** the rule that places batteries in mode 3
  (`match_time_vi_spawn_rule::tick`, 0x1FC388) keeps the time of the next
  battery in a field that it never serializes, and moves it on once a
  battery is placed. A lockstep client rolls back and simulates again on
  nearly every remote input, so the restored state has the battery unplaced
  while that time is already past it: no battery ever stays.
- **The fix:** a new `tick` in place of the old one (0xA7 bytes) that
  derives the time from serialized fields only, a hook in the rule's
  `deserialize` (0x1FC663) that takes back batteries a rolled-back
  simulation placed beyond the restored count, and 0x70 bytes for it at the
  end of the same padding (0x6A1F90).
- Every client of a match must have the same rule, or their worlds differ.
- Detail: `../docs/notes/battery_spawn.md`; `spawn_model.py` shows the
  original and the patched rule side by side.

### 4. The login certificate (a file, not an exe patch)

- **What:** `survarium_login_server.crt` goes over
  `game/resources/ssl/survarium_login_server.crt`.
- **Why:** the client verifies the login server's certificate against that
  file. The game's own ran out in 2014, so its first sign-in attempt fails
  with "certificate verify failed". This one is the same name and key issued
  again (valid to 2037); the key is in `../certs/`, which the login server
  reads.

### 5. Optional: the lobby UI (`lobby_menu.py`, changes `resources.db`)

Not part of the players' download; the server works without it.

```
python lobby_menu.py <game>/resources.db            apply
python lobby_menu.py <game>/resources.db --restore  put the original back
```

- **The shop's buy slider:** for stacks the cap was `step × step` times too
  low (`../docs/notes/shop_slider.md`).
- **The new-items badge:** it was drawn over the third button instead of the
  second (`../docs/notes/new_items_badge.md`).

The original Flash file is saved beside the db first, and anything but the
known original or this script's own result is refused.

### 6. Optional: the ambient occlusion without its grid (`--ao-contact`, `ao_contact_db.py`)

Not part of the players' download yet; the exe needs the db step, and the db step is only
useful with the exe.

- **Why:** 0.26g's quality-1 program leaves a screen-fixed grid (0.26g's patch 240), and the
  code of 0.21d's own programs has the same ingredient. `ssao_accumulation.ps`
  (`r_ambient_occlusion_quality` 1) and `ssao_accumulation_hq.ps` (2 and more) read the 4 x 4
  `textures/engine/ssao_rotate.dds` at `uv * screen_res / 4`, one texel per screen pixel. That is
  a pattern of period 4 pixels, 2 texels of the half-resolution target (`r_ssao_screen_ratio`
  0.5). The 3 x 3 filter after the pass (`ssao_filter_upsample.ps`, and
  `ssao_filter_upsample_temporal.ps` with temporal filtering; taps one half-resolution texel
  apart) keeps a third of a period-2 signal, `(1 + 2 cos(pi)) / 3`.
  - In 0.21d the effect is small. Quality 1 uses the texture only as a jitter of its step
    (`rnd.xy x 0.0007`), read bilinear.
  - In the captures below the stock programs leave no measurable grid ("In the game").
  - What this patch changes on 0.21d is the look: 0.69d's and 0.26g's contact occlusion, with
    no screen-space halos and a distance fade.
- **The fix:** a new `tick` in place of the old one (0xA7 bytes) that
  derives the time from serialized fields only, a hook in the rule's
  `deserialize` (0x1FC663) that takes back batteries a rolled-back
  simulation placed beyond the restored count, and 0x70 bytes for it at the
  end of the same padding (0x6A1F90).
- Every client of a match must have the same rule, or their worlds differ.
- Detail: `../docs/notes/battery_spawn.md`; `spawn_model.py` shows the
  original and the patched rule side by side.

### 4. The login certificate (a file, not an exe patch)

- **What:** `survarium_login_server.crt` goes over
  `game/resources/ssl/survarium_login_server.crt`.
- **Why:** the client verifies the login server's certificate against that
  file. The game's own ran out in 2014, so its first sign-in attempt fails
  with "certificate verify failed". This one is the same name and key issued
  again (valid to 2037); the key is in `../certs/`, which the login server
  reads.

### 5. Optional: the lobby UI (`lobby_menu.py`, changes `resources.db`)

Not part of the players' download; the server works without it.

```
python lobby_menu.py <game>/resources.db            apply
python lobby_menu.py <game>/resources.db --restore  put the original back
```

- **The shop's buy slider:** for stacks the cap was `step × step` times too
  low (`../docs/notes/shop_slider.md`).
- **The new-items badge:** it was drawn over the third button instead of the
  second (`../docs/notes/new_items_badge.md`).

The original Flash file is saved beside the db first, and anything but the
known original or this script's own result is refused.

### 6. Optional: the ambient occlusion without its grid (`--ao-contact`, `ao_contact_db.py`)

Not part of the players' download yet; the exe needs the db step, and the db step is only
useful with the exe.

- **The bug:** 0.21d's ambient occlusion (`ssao_accumulation.ps` at
  `r_ambient_occlusion_quality` 1, `ssao_accumulation_hq.ps` at 2 and more) turns its samples
  by the 4 x 4 `textures/engine/ssao_rotate.dds`, read at `uv * screen_res / 4`: one texel a
  screen pixel, a pattern of period 4 pixels, 2 texels of the half-resolution target
  (`r_ssao_screen_ratio` 0.5). The 3 x 3 filter after the pass (`ssao_filter_upsample.ps`, and
  `ssao_filter_upsample_temporal.ps` with temporal filtering; taps one half-resolution texel
  apart) keeps a third of a period-2 signal, `(1 + 2 cos(pi)) / 3`: a grid fixed to the screen,
  on every map.
- **The fix:** 0.26g's patch 240 program (0.69d's `ssao_generate.ps`), `ssao_contact.ps`:
  samples on a spiral within a radius in metres, each counted by
  `saturate(cos(angle to the normal) - 0.25)` and `max(1 - 3 d^2 / r^2, 0)`, the result
  `(1 - min(sum / 0.75 N, 1))^intensity`, faded out from 20 to 50 m. Its pattern repeats over
  3 x 3 half-resolution pixels, which the same 3 x 3 filter takes out whole
  (`(1 + 2 cos(2 pi / 3)) / 3 = 0`). 8 samples at quality 1, 16 at 2 and more.
- **The exe** (`patch.py ... --ao-contact`): `effect_ssao_accumulation::compile` (0x13DF42)
  names the pixel shader of each technique with a `push imm32`; at 0x13DF5D `68 F05E8000`
  (`ssao_accumulation`) becomes `68 406F8600`, at 0x13E065 `68 645F8000`
  (`ssao_accumulation_hq`) becomes `68 506F8600`, and the names `ssao_contact` (0x866F40) and
  `ssao_contact_hq` (0x866F50) go into the zero padding at the end of `.rdata` (virtual size
  0x1C4F30, raw 0x1C5000; file offset = address - 0x10C00 there too). A base relocation covers
  each imm32. Nothing else changes: the effect already binds `t_normal` in both techniques
  (and `t_position`, `t_frame_depth_downsampled`, `t_random_rotates`, `t_parameters`,
  `t_normal_and_depth`, by name), so the program reads the G-buffer normal at quality 1 too, and
  `stage_ambient_occlusion::execute` (0x10D312) still picks technique 0 or 1 and sends
  `ao_parameters`. Without `--ao-contact`, `patch.py` writes the same exe as before.
- **The parameters:** `ao_parameters` is the environment's (`ao_saturation`, `ao_radius`, 0, 0)
  (`environment_properties` +164h, +168h; `use_ambient_occlusion` +160h, on unless a weather
  says otherwise). As on 0.26g, `ao_radius` is the radius in metres and `4 x ao_saturation` the
  exponent. 0.21d's fifteen weathers have `ao_saturation` 1.25 to 1.5 and `ao_radius` 1 to 1.5
  (rain 1.5 / 1, day and evening about 1.29 / 1.25, Fort evening 1.25 / 1.5): exponents 5 to 6,
  radii 1 to 1.5 m. The program writes what 0.21d's own write: x the occlusion x 0.4 (the
  apply pass multiplies by 2.5), y the depth, which the filters weight their taps by.
- **The blobs** (`ao_contact.sh <resources.db> <out>`): each is the stock
  `ssao_accumulation_hq.ps` blob's include records and the new DXBC, fxc 9.29.952.3111 (the
  compiler of 0.21d's own blobs) `/Zpr /O3 /T ps_4_0 /E main /D SAMPLES=8` or `16`:
  `ssao_contact.ps` 10 988 bytes, sha256 `8090dc29…e0b3`; `ssao_contact_hq.ps` 15 572 bytes,
  sha256 `5f72b922…5120`.
- **The db** (`ao_contact_db.py <resources.db> ssao_contact.ps ssao_contact_hq.ps`, or
  `--restore`): the 0.21d client mounts one archive, `../../resources.db`
  (`mount_by_config_helper::query_db` 0xB2CE8), and has no patch archives as 0.26g has, so the
  blobs become new files in its file table:
  `shaders/sm_4_0/ssao_contact.ps/<67 underscores>` and `.../ssao_contact_hq.ps/<the same>`.
  The table is followed by 29 zero bytes and `startup.cfg` (3 073 bytes); the script copies
  `startup.cfg` to the end of the file, appends the blobs after it, and writes the four new nodes
  (two folders, two files, in the layout of 0.21d's own) after the table's last one, first among
  `shaders/sm_4_0`'s children; the header counts 4 more nodes. No file's bytes move or change
  but `startup.cfg`'s place. The mount reads the table and fixes its nodes up by walking the tree
  (`archive_mounter::mount_fat` 0x37DB4, `recursive_fixup_node` 0x3B0BB). The first 7 274 078
  bytes are saved first as `ao_contact_original_head.bin` beside the db; `--restore` writes them
  back and cuts the file to 3 601 973 776 bytes. Only the original (the sha256 of those bytes,
  `0715eba3…a043`) is patched. With the blobs above the first 7 274 078 bytes become
  `335d0c66…d366` and the db 3 602 003 409 bytes.
- **The check:** `python check_ao_contact.py <original survarium.exe>` (Python `unicorn`) runs
  the compile in the original and in the patched image: the same 27 effect_compiler calls with
  the same arguments, but for the pixel shader of the two begin_pass calls
  (`ssao_accumulation`, `ssao_accumulation_hq` / `ssao_contact`, `ssao_contact_hq`), both
  techniques binding `t_normal`.
- **In the game** (2026-11-29; headless 0.21d, the comparator rig's `ref021d.py`; School day,
  1280 x 720; the db patched as above, so the stock exe also ran on it):
  - Runs: 12 poses each with the stock exe at quality 1 and 2, with the patched exe at 1 and
    2, and with the occlusion off (0). Poses: `poses/school_day.json`: `in_00/02/04/08/12/20_wall`,
    `in_15_near`, `spawn_t1_0`, `ground_00/03/06`, `horizon_045`.
  - The measure: the share of each frame's detail power at periods 4 and 8 pixels along x and y,
    per mille (0.26g's measure). Each mean is over the 12 poses, against occlusion off:

    | | period 4 | period 8 | largest per-pose period-4 gap to off |
    |---|---|---|---|
    | stock, quality 1 | 1.54 (-0.01) | 5.20 (-0.02) | 0.10 |
    | patch 6, quality 1 | 1.55 (-0.01) | 5.20 (-0.02) | 0.07 |
    | stock, quality 2 | 1.56 (+0.01) | 5.14 (-0.08) | 0.12 |
    | patch 6, quality 2 | 1.54 (-0.01) | 5.05 (-0.17) | 0.07 |
    | off | 1.55 | 5.22 | |

    On these poses neither program leaves a grid: both are within the runs' noise of
    occlusion off.
  - Both programs draw the occlusion (corners darken against off). The stock halos are wide and
    soft (an offset that grows with depth); patch 6 darkens contact (wall foot, debris), as on
    0.26g and 0.69d.
  - No errors; the patched exe loaded the new blobs from the patched db.
- Presentation only: nothing a match computes reads the ambient occlusion.
