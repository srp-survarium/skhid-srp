# The sound engine (0.26g), and what of it is Rust

Part 7a of [PLAN-RUST-ENGINE.md](../PLAN-RUST-ENGINE.md). The original is `vostok::sound`, 0x56800..0x67000 (names in
`tools/re-kit/v026g`); its v0.100b source was read beside it. Read in the executable; what was only taken from names says so.

## The parts, and who calls whom

- **The game's thread** makes proxies (a sound that plays or may play: point 0x5A6B0, in the head 0x5A840, cone 0x5A9C0;
  asked for through the scene, 0x64F80, 0x65100, 0x652D0, or an emitter, 0x65670, 0x657C0), and posts orders to the sound
  thread (play 0x5ABA0, pause, resume, stop 0x5AFE0, free 0x5B390). It writes a proxy's place and direction and the scene's
  listener (0x587D0, every tick) as atomic half3s, with no order.
- **The sound thread** alone has propagators, voices and buffers. `sound_world::tick` 0x59A60: the orders (0x59DD0), every
  active scene's tick (0x57B80), each scene's volume to its submix and one CommitChanges.
- **A scene's tick**: its fade (0x5C060), every proxy's tick (0x5B470: a sound in the head is put at the listener's place),
  and, once the scene has a listener (+2FAh), `notify_listener2` 0x5C280.
- **A proxy's emission** (0x5CFF0) goes through its sound: a single one (0x64280), a composite (0x63D60) or a collection
  (0x63A50) makes propagators (0x5D2A0), each one recording that goes to the listener.
- **A voice** (0x59E70, 0x63140) is one of 64, with an XAudio2 source voice of one of two pools (0x5E5C0) and a bridge
  (0x5D9D0) that keeps what XAudio2 was last told. Its buffers are filled with decoded Vorbis (0x632A0, 0x660C0) when XAudio2's OnBufferEnd
  (0x5DDE0) posts that one is over.
- **Resources**: cooks of single sounds, composites, collections, falloff lines (`spl`) and scenes, 0x5F480..0x630F0.

## Patch 540: what the listener hears of a scene

The cut is `notify_listener2` 0x5C280, whole: its only caller is the scene's tick (0x57CAE). Rust: `crates/sound` (the rules),
`patches/src/listening.rs` (the order of things), `patches/src/vostok/listening.rs` (the game's memory).

| Module of `crates/sound` | What it says | In the original |
|---|---|---|
| `listener` | who hears, and from which side something comes | the scene's three half3s, 0x57CC0 |
| `way` | how a sound gets from its source to the listener: how far, from where, how much of it is left | 0x5C430..0x5C4CA, the cone in 0x57D70 |
| `loudness` | what the distance leaves; how loud a recording is in itself at the moment | 0x5C7A0; 0x64E40 for the recording |
| `voices` | who has a voice when there are more sounds than voices | 0x5C7A0's end; patch 96 |
| `speakers` | what comes out left and right, and the filter behind the head | 0x57D70, its table 0x5E150, 0x63360 |

- **Reads**: the listener; of each proxy its kind, place, direction, Rattle's quiet (+3Ah), patch 269's byte (+8Ch) and patch
  423's pitch; of each propagator how long it goes (+24h) and how long it is on its way (+1Ch), its length, master, loop and whether its
  gain stays; of each sound its options and its recording's channels and loudness.
- **Writes**: a propagator's gain (+4Ch) and voice; a bridge's volume, matrix and filter, and the same to XAudio2.
- **Still called**: the voice maker 0x59E70, `detach_voice` 0x5CB80, a voice's start 0x63200, and the getters of the half3s.
- **No longer there**: 0x57CC0..0x58760, 0x5C280..0x5CB00, 0x5CD40..0x5CDC0, 0x5DC40..0x5DDC0 and 0x63360..0x63490 are
  `int3` in our build. The table 0x5E150 is still filled at start-up; nobody reads it.
- **Our hooks that were in there** are lines of it now: Rattle's quiet (59), a voice goes to the louder sound (96), a sound out
  of another room plays its left channel (269), a recording's pitch (423). Voice chat pans by `speakers::sides` (66).

### The rules, as players know them

- 1 to 2 m whole, then 2 / distance, or the sound's own line. Nearer than 1 m is 1 m. Up to 0.01 it has no voice.
- A sound that has not come to the listener yet (its delay by distance) has no gain and no voice.
- Pan: always as strong together; from above or below it goes to the middle. Behind the ears a recording with one channel is
  duller: straight behind a quarter of its highs is gone.
- A cone is whole within 60 degrees of its middle, a half from 90 on.
- Two channels: each its own side, never under 0.25.

### Found on the way, kept as it is

- **A recording with one channel that is heard from nowhere** (in the head, or with `pan_3d` off) gets its low-pass filter at
  frequency 0. So the original does it, and so do we. Whether any sound of the game is like that was not looked up.
- The volumetric kind (`sound_type` 2) is never made by the game. Ours takes it for a point.
- The original also reckons a perceived loudness in dB and a window of what may be heard beside it (a propagator's +38h..+48h,
  the scene's +300h). Nothing reads them. Ours leaves them out.

## Where walls and corners would go

`way::straight` is the one place that knows how a sound gets to the listener. What comes after it takes an `Arrival` (how far
it went, from where it seems to come, how much is left). Walls and corners would be another function with the same answer, and
one more number in it, what the way takes of the highs. Nothing of it is built ("Open decisions" in the plan).

## Proof

`check_listening_026g.py` runs 0x5C280 whole in both exes, on the CPU, over random scenes. XAudio2 and the voice maker answer
there, so what is compared is what each voice is told, not samples: the mixer is XAudio2's own in both.
