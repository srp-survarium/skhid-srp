# The Storm

What the game's files hold of the Storm (Шторм), and exe patch 496, which draws one over the last
minutes of a battery match. Status: built and checked in an emulator, off by default, **not played**.
PROVEN is read in the exe or the data, LIKELY an inference.

## What the developers had (0.26g)

- **An effect of the match, `gameplay/effects/effect_storm.options`.** Every match of every mode asks
  for it (pvp_match_core_cook 0x2CC525, class 6Dh) and plays it once, as the countdown ends:
  timelimit_rule_core::logic_tick (0x318238) calls 0x2D37C0, its only caller, with the match's own
  start. It is part of the simulation and is saved in worlds. PROVEN.
- **It does nothing.** What is played is its `effect`: one child of 0.1 s whose reinforcement factor
  is 1 throughout. The rest of the file, `dangers`, is a list nothing refers to. It is not driven by
  the time left in the match. PROVEN.
- **What `dangers` holds.** PROVEN:

  | Danger | What it does |
  | --- | --- |
  | `reinforcement1`, `reinforcement2` | Over 5 s the respawn wait grows from 1 to 10 times (0x30A580 writes the factor into the respawn rule, 0x316B50 multiplies by it). Conditions on `storm > first_stage > reinforcement1 / 2` being active |
  | `particle` | `fx/artifacts/human_spring`, an artefact's effect, 10 s |
  | `post_process` | Over a second: the grading `color_grading/intoxication` up to weight 8, blueshift down to -25, then bloom, channel blur and a strong radial blur |
  | `empty` | The 0.1 s of nothing that is played |

- LIKELY a storm in stages, each drawing dangers by the match's seed (the core hands a value of the
  match's options to the resource; the names `storm`, `first_stage`), with placeholders for its looks.
  In 0.26g neither stage is in the file.
- **Its picture was not crimson.** That blueshift drains the colour to a cold grey and the grading is a
  pale green. The crimson sky is Skhid's own.
- **Five materials**, `material_instances/fx/storm/`: `clouds`, `distortion_sphere`, `lightning1`,
  `neytron`, `trail`. None of the 88 stock particles uses one, and every texture under
  `textures/fx/storm/` is missing. No sound is named after the Storm; there are 18 thunders
  (`weather/thunder/thunder_01` to `_18`) and winds.
- **Texts.** The battery modes: «Приближается «Шторм». Единственная возможность выжить – найти на карте
  элементы питания и восстановить защитную установку…».

Changing `effect_storm.options` itself would change what every match computes and saves, Team
Deathmatch's too, so the patch leaves it alone.

## The other builds

| Build | What it has of the Storm | Missing in 0.26g |
| --- | --- | --- |
| 0.1.1a, b, c, e | Nothing by name; a long thunder line (c, e) | the thunder line |
| 0.20e, f | Quest texts; four long thunder lines | the thunder lines |
| 0.21d | Quest texts; the 18 thunders | - |
| 0.23h | The first materials: `clouds`, `distortion_sphere` | - |
| 0.25c | The first `effect_storm.options`, the same as 0.26g's but for the type numbers | - |
| 0.26e, 0.26g | The options and the five materials | - |
| 0.27d0, 0.28a2, 0.28d0 | The five materials; the options and the code are gone. A 0.28 hint: no equipment can completely protect from the Storm | the hint |
| 0.30a3 | `textures/sky/storm_clouds_v1`, a storm sky | **the sky**; can be brought over |
| 0.31a2, 0.45a6, 0.46c2 | The five materials and `storm_clouds_v1` (listed; the data of 0.31a2 and 0.46c2 is not here) | the sky |
| 0.69d | `particles/fx/storm/lightning`, its material and `textures/fx/storm/zap1` | **the lightning**; the texture can be brought over, the particle needs a conversion |

Not looked into: 0.14h (unreadable), 0.17a (textures only), 0.69a0; the exes of 0.25c, 0.26e and 0.44a5.
No build has a finished storm.

## What was said of it

- The world's description (section 5): a natural disaster, by some accounts provoked by the Forest. It
  does not say what one looks like.
- PC Gamer, 7 February 2015, on Freeplay (https://pcgamer.com/survariums-promising-freeplay-mode-detailed):
  Call of Pripyat's radiation storms "will be represented here too"; one every two hours or so, with a
  15-minute warning, players finding shelter or leaving the map, and valuable things to be found after.
- The novels were not read.

## The patch

`storm.rs` (the command, the parts), `storm/model.rs` (the phases, plain arithmetic), `vostok/storm.rs`.

```
time left    above 120 s   120 .. 30 s          30 .. 0 s          the end      after it
phase        Calm          Gathering            Front              Blast 5 s    Aftermath
picture      the map's     crimson 0 -> 60 %    60 -> 100 %,       a flash,     the crimson
                           lightning far away   clouds darker,     the blurs    stays
                                                lightning near
```

- **The clock** is the match's own (the time rule's, by the newest time played), so every player has
  the same phase; a late join or a resync lands in the right one. The strikes come from the match's
  id: everyone sees and hears the same. After the end the game's real time runs the blast.
- **The place** is `environment.blended` (0x2A83E1): the frame's environment, blended and about to go to
  the renderer, made anew the next frame. Nothing of the match is written.
- **The crimson** is a colour grading of our own (pack `storm`, `scripts/storm/make_pack.py`), blended in
  up to 85 %: cold colours turn to crimson, others a little, at the luminance they had; only
  strong blues (the sky, a deep blue shade) get darker, by 40 % at most. Its preview mode grades a screenshot. The sun's,
  clouds' and fog's own colours turn too.
- **Rooms** go with the sky because the grading is over the whole picture. The probes themselves stay
  the day's: the direction and the shape of a room's light do not change.
- **Left alone:** the sun's direction and strength, shadows, the fog's density (not thicker, so what is
  seen far away still is), the wind.
- **The blast** plays the developers' own blur, from `dangers.post_process`, once the match is over.
  Their blueshift and grading are left out: they would take the crimson away.
- **Thunder**: six of the stock ones, late by the strike's distance (340 m/s). None over a jump of the
  clock.
- **Missing files** are told once in the console, in red; the rest goes on.
- **Modes**: 2 and 3, by their battery rules. A match won by the batteries before its last two minutes
  has no storm.

### Trying it

`tools/test-patch <setup> <packs>/storm-1 --exe <name>` from this branch, then in the console:

| Line | What |
| --- | --- |
| `storm play` | The whole course in a minute, in any match, then off |
| `storm 60`, `storm 10`, `storm 0` | Held as with that many seconds left; 0 is after the end |
| `storm on` | By the match's clock, battery modes only |
| `storm off` | The default |

### Not known until it is played

How crimson the sky is on each map, whether far players stand out as well as before, whether the
lightning reads on maps with few clouds, how loud the thunders are, and the cost of the second
grading (the game's own way to blend two, used by its effects).

### Next steps, not built

0.30a3's storm sky behind the front, changed under a flash; 0.69d's lightning particle; wind; a
switch in the settings once it is liked.
