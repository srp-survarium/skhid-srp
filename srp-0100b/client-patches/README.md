# Client patches for 0.100b

**The 0.100b server needs no patch of `survarium.exe`.** The original client
connects as it is, once the login certificate below is in place. What else is
here is optional.

| | |
|---|---|
| Original exe | 12 235 264 bytes, sha256 `6cde21fac0fc508c140814c83d8a9d0158c0bff8f99c322cd7454c3d3103f737` |

## 1. The login certificate (needed)

- **What:** `survarium_login_server.crt` goes over the game's
  `resources/ssl/survarium_login_server.crt` (keep the old one).
- **Why:** the client verifies the login server's certificate against that
  file. The game's own ran out in 2014, so its first sign-in attempt fails
  with "certificate verify failed" (the client's second try skips the
  check). This one is the same name and key issued again (valid to 2037);
  the key is in `../certs/`, which the login server reads. It is the same
  file as `../certs/survarium_login_server.crt`.

Start the game with:

```
survarium.exe -no_splash_screen -client=<host>:1234
```

## 2. Optional: the hit report (`hit-report/`)

A small DLL, injected by a loader, for a server that wants the client's own
hit detection. Nothing of the file on disk is changed: the patch is made in
memory and taken back when the DLL unloads.

- It replaces the empty `network_client::on_player_hit_received` vtable
  entry, so the client sends the hit it detected to the match server.
- It removes the "match in process" check from the two places where the
  client attaches the local player's controls
  (`network_client::process_sync_response`, 0x005C5AB4, and
  `process_player_respawn`, 0x005C5C48: nine bytes of `cmp`/`jne` become
  `nop`s), so a player can move in a match that is kept in warmup.
- It is locked to the exe above: the PE timestamp, the image size, the
  original vtable entry and the original bytes of both sites are checked,
  and an unknown client is left alone.

`hit-report/README.md` has the wire format and how to build it
(`build.bat`, Visual Studio's compiler).

## 3. Developer patches from the SRP project (`../resources/patches/`)

Four small assembly patches that the SRP project's tool
`scripts/nasm-decompiler` builds and applies to the exe
(`cargo run --bin nasm-decompiler -- --patch-name <name> patch-survarium`;
each has the original bytes in `<name>_og.asm` and the new ones in
`<name>_patch.asm`, with its address in the first line). By their names and
sites they turn on the engine's console and the game's console
(`enable_console`, 0x6D392A; `enable_game_console`, 0x6D41CE) and change the
login menu's status handling (`login_menu_set_status`, 0x6F1E77) and the
match client's UDP setup (`udp_match_client`, 0x7477D2). They are tools for
development; the server does not need them, and they were not looked into
further here.

## 4. Optional: the contact ambient occlusion (`ao-contact/`, exe patch `ao_contact`)

0.100b's ambient occlusion (`ssao_accumulation.ps`, blobs `_0` for `r_post_process_quality 0` and
`_3` for 1 to 3) reads depth only, compares each pixel with screen-space neighbours, jitters them
by the 4 x 4 texture `engine/ssao_rotate` tiled once every 4 screen pixels, and fades nothing with
distance. The 3 x 3 filters after it (`ssao_filter_upsample.ps`, `ssao_filter_upsample_temporal.ps`)
cannot take out a pattern that repeats every 2 half-resolution texels, so the jitter is left on the
screen as a fixed grid. `ao_contact` draws 0.26g's patch 240 program instead: 0.69d's contact
occlusion (`../shaders/sm_4_0/ssao_contact.ps`), whose 3 x 3 sample tile the same filters remove
whole. Rendering only. No native blob is replaced: the program is a new family,
`shaders/sm_4_0/ssao_contact.ps/<82 underscores>`, and the exe asks for it by name.

**The exe patch** is four pairs in `../resources/patches` (`<name>_og.asm` and `<name>_patch.asm`,
the file offset on the first line, the format `scripts/nasm-decompiler` applies), 19 bytes:

| Pair | File offset | What |
|---|---|---|
| `ao_contact_rdata_size` | 0x240 | `.rdata`'s VirtualSize 0x1B5E03 -> 0x1B5E1D, over the new name (the section's file padding, zeros, raw size 0x1B6000, before `.data`) |
| `ao_contact_name` | 0x999010 | `"ssao_contact"` at VA 0x9A9E10, in that padding |
| `ao_contact_pass0` | 0x7ADC5B | `effect_ssao_accumulation::compile` (0x7BE840), technique 0's `begin_pass("post_process0", NULL, ps)`: `push 0x966DDC` ("ssao_accumulation") -> `push 0x9A9E10` |
| `ao_contact_pass1` | 0x7ADD42 | technique 1's, the same |

The pushes keep their base relocations (the image moves with its name); the PE timestamp, the
image size and the sites `hit-report` checks are untouched. On Windows:
`cargo run --bin nasm-decompiler -- --patch-name <name> patch-survarium` for each pair; anywhere
with `nasm`: `python ao-contact/ao_contact_0100b.py apply <stock exe> <out exe>`, which checks
every original byte first (patched sha256
`889468d85f66e3e8ae0219295cd1671e405c87844bbd3580ed88cc36cead1628`).

**The program** ships the way 0.100b content does, as a resource-porter bundle over the stock
`resources.db` (sha256 `160dc7180b3e89279570d087442c3ad867aa5fe25bb2bf7789a8f7aaea628409`):

```
srp-0100b/shaders/ao.sh bundle <stock resources.db> <bundle>      # fxc under Wine, dbgrab
vostok-port apply --base-db <stock resources.db> --bundle <bundle> --work-dir <w> --output-db <new resources.db>
```

`ao.sh` compiles with the stock blobs' compiler and profile (their RDEF: HLSL compiler
9.29.952.3111, the June 2010 SDK; `fxc /Zpr /O3 /T ps_4_0 /E main`, `../../srp-026g/shaders/fxc.sh`)
and gives the blob the stock `ssao_accumulation.ps/_3` include records. The engine finds no
`shaders/masks` entry for the new name and asks for the all-underscore permutation, so one blob
serves every quality: 16 samples, 18 fetches, where the stock takes up to 34 (`_0`) and 66 (`_3`).
A packed db was checked: the new blob reads back by its hash and the stock blobs are unchanged.

**Bindings.** `compile` binds by name, in both techniques, `t_random_rotates` = `engine/ssao_rotate`,
`t_position` = `$user$position`, `t_normal` = `$user$normal` and `t_normal_and_depth` =
`$user$gbuffer_position_normal_downsampled_x2`; the stock blobs declare only the first two, the new
one `t_position` and `t_normal`. So the G-buffer normal is already bound to the pass: the patch
adds no binding and the program does not rebuild normals from depth. The pass runs after the
G-buffer, decals and the pre-lighting stage (render stage 5), so `$user$normal` (R10G10B10A2_UNORM)
holds the frame's final normals, decoded as `skylight.ps`'s blob decodes them (Lambert azimuthal,
z negated: view space, z ahead). `$user$position` is R16_FLOAT linear depth in metres. Samplers are
the engine's global ones by name (`s_position`: point, clamp). The constants: `ao_parameters` at
offset 16 of `$Globals` (behind `near_far_invn_invf`, as in the stock blobs), `m_P` and `screen_res`
(offset 288) of `static_globals`.

**Parameters.** `stage_ambient_occlusion::execute` sends `float4(ssao_saturation,
ssao_radius_scale, 0, 0)` from the map's post-process material. They are anchored on the map both
builds have, Vostok (level_03): 0.100b's day material has saturation 2 and radius scale 1.5, 0.69d's
level_03 `ssao_intensity` 4 and `ssao_radius` 1 m. The program's exponent is 2 x saturation and its
radius radius scale / 1.5 m: 4 and 1 m on Vostok's day and rain and in the lobby, 4 and 0.67 m on
its evening (radius scale 1), 2 and 0.67 m at the engine's defaults (1, 1). The result is packed as
0.100b packs occlusion (the value over 2.5, which the lighting multiplies back): 0.4 x occlusion in
x, so an unoccluded surface is lit as with the occlusion off (the pass clears to 0.4 then; the stock
program reaches 0.5, 1.25 times that light), and the pixel's depth in y, which the filters weigh
their taps by.

**Checks.** `tools/check ao-contact-0100b` (`ao-contact/ao_contact_0100b.py check`, Unicorn): the
pairs match the stock exe byte for byte, the patched image differs only there, and `compile` run in
both exes asks for `ssao_contact` instead of `ssao_accumulation` in both techniques with the same
bindings. No 0.100b client runs headless here (the build has no camera script or replay path), so
the programs were run from their bytecode instead: `ao-contact/grid_0100b.py <stock resources.db>
<bundle> <out>` runs the stock `_0` and `_3` blobs, the new blob and the stock
`ssao_filter_upsample.ps` after each in `ao-contact/dxbc_run.py` (a ps_4_0 interpreter over fxc's
listings) over a ray-cast room (an uneven floor, walls, boxes, a pillar; the targets' formats as the
engine makes them), with level_03_day's parameters. 2026-11-29:

- the stock filter over a 3 x 3 tile of the half-resolution target leaves 0.00008 of a 0.36 swing
  (float rounding); over a 2 x 2 tile, the stock jitter's period, 0.024;
- the period-4 grid's share of the occlusion's detail (its power at 1/16 cycle a pixel and finer):
  stock `_0` 5.28 per mille, `_3` 4.55, contact 0.04; its strongest period-4 bin 216 and 259 times
  the bins around it for the stock, 3.7 for contact (noise); contact's own tile (period 6 on the
  screen) 0.40 per mille, no peak (3.7);
- mean occlusion factor: stock 1.13 and 1.12 (it brightens open surfaces by up to 1.25 and greys a
  wall 30 m away), contact 0.98 (corners and contact shade only, nothing past 50 m).

In that room the grid is faint in the lit frame (its share of the frame's detail 2.24 and 1.99 per
mille stock, 2.07 contact, 2.35 off: the room's own texture dominates); how strong it is in the
game, and how the contact shade looks there, wants a 0.100b capture, which nothing here makes yet.
