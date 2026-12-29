# Medicines (the owner, 2026-10-31)

The bandages, the Medikit and three coloured medkits (blue, green, yellow), each made whole from one
table: `scripts/medicines/medicines.tsv`. `scripts/medicines/make_pack.py` makes the pack `medicines`
from it (its row in `release/content.tsv`); content-edit `medicines-1` points the bandages' and the
Medikit's dictionary rows at their new configs; the texts are in `client-patches/localization/*.tsv`.

## Pain-relief investigation (2026-11-03, live revision 44)

The original per-second interpretation was incorrect. The native medkit
constructor (0x33CAC0) divides each configured influence amount by the
configured activity duration: 0x33CD15..0x33CD1D calculates its reciprocal,
and 0x33CDB2..0x33CDB9 stores `amount / duration` in the runtime influence.
`medkit::tick` then multiplies that rate by elapsed seconds. Thus a config
amount is the **total health restored over the course**, before modifiers
and pool clamping. The old card generator multiplied it by duration, masking the too-small totals.

Checked the currently offered revision-44 ZIP (SHA-256
`f5cb33d42148b61e96fa5dc002721da2739694a6250334a89800a6b83d6a2e18`)
and its server-bound executable (SHA-256
`0f3e3ab4c637a743777b496d43c87014bb8048265be8bab712b7619c113c5622`).
Relocated the actual shipped medicine configs, ran the native constructor
through influence loading (including native config lookup), and ran the
native tick and `increase_health` routines in Unicorn in 100 ms steps.
Fixture modifiers are identity; owner/pool lookup and unrelated observer,
injury-removal and activation-list bookkeeping are stubs. No incoming hits,
natural regeneration, network rollback or HUD is simulated. The pain pool
starts empty with its native maximum of 1.0.

| Medicine | Delay + activity | Advertised pain relief | Native result |
|---|---|---|---|
| Orange Medikit | 2 + 3 s | 40% | 13.33% |
| Yellow Science Medkit | 2 + 3 s | 50% | 16.67% |
| Blue Military Medkit | 2 + 1 s | 50% | 50% |
| Green Black Market Medkit | 2 + 2 s | 100% | 100% (clamped) |
| Bandages | 1 + 1 s | 35% | 35% |
| Antitoxin | 1 + 10 s (15 s since 2026-11-20) | None | None (50% infection healing) |
| Painkiller | 1 + 10 s | None | None (protection only) |

This confirms under-healing, **not** a yellow-specific zero-healing result.
Yellow's extra infection influence is loaded and processed without dropping
its pain influence. The reported orange/yellow difference still needs an
in-match reproduction; this isolated check cannot settle it. Correct totals
for the intended orange/yellow pain relief are 0.4 and 0.5, respectively,
with the card formula corrected too. The fix changes those two totals only;
all other medicine amounts, durations and protection stay unchanged. Blue and
bandages have a one-second active duration, so the old calculation happened
to be correct. Green's amount of 1 already fills the pain pool, so clamping
hid the incorrect card formula. Other full-heal influences similarly still
fill their pools by the end of the course.

`client-patches/check_medicine_healing_026g.py` runs the native constructor,
tick and health-add routine for all seven medicines, with independent expected
amounts for every pool. It checks activation delay, half and full courses,
pool caps and unchanged totals when duration doubles. `--configs` also checks
extracted final archive files. The calculator now exports course totals and
correctly derived rates; medicine cards calculate total / pool maximum.

## The owner's rules

- Green, yellow and blue medkits, from the builds that have them ("they should be present in some
  patches"); not the later medkit model (0.69 changed it): the old box, the stock medkit's look.
- All five stand on their own: none better than another in everything.
- One table for all of them ("we can just rebuild it completely for all items").
- Yellow heals intoxication and radiation, always completely; gradually is fine.
- Pain (the owner, 2026-10-31): orange 40 %, blue and yellow 50 %, green 100 %, bandages 35 %.
  Orange 100 % since 2026-12-03 ("Orange medkit heals 100% of pain", "yellow one should be left as
  is"): the owner's "buff yellow medkit to give 100% pain heal too" meant the orange one, so the
  yellow's 100 % of revision 82 is 50 % again.
- A bullet hit stops a drug's use or its healing: an exe patch of its own (patch 84,
  `drug-interrupt.md`), for every drug.

## The table (the owner's, 2026-10-31)

The numbers are content-edit's `scripts/content-edit/medicines.tsv` (the one source: `make_pack.py`
reads them too); `scripts/medicines/medicines.tsv` holds each one's ids, keys, icon and seller.

- What each wins at: bandages light, cheap, a bit of everything; orange the full heal with the pain;
  blue a big heal in 1 s; green the full pain cure with the painkiller's effect after it; yellow
  the full heal that cures
  intoxication and radiation.

## How the table becomes a config

- A drug restores `amount` total health over its active time, after its use time.
  The constructor converts it to a rate; the tick applies rate x elapsed seconds.
  Pools: body 1.0, head 0.4, each arm and leg 0.5, pain 1.0, infection 1.0.
- A full heal needs at least the pool's maximum as its total. Partial heals are
  that share of the maximum: bandages' 35% body = 0.35; orange's 100% pain = 1
  over three seconds (0.4 until 2026-12-03); yellow's 50% pain = 0.5 over three seconds (1 in
  revision 82).
- The immutable base pack supplies the medicine configs. The manifest's later
  `scripts/content-edit/medicines.tsv` edit applies the authoritative amounts
  and cards, so retuning that table does not require rebuilding the base pack.
- Every config is 0.26g's `medkit.options` with the row's keys, icon cell, faction, levels, times,
  weight, heals, injuries and card, at `gameplay/items/medicines/<name>.options`; read back, it is
  the row and nothing else of the template differs. Also the stamina key spelt as the exe reads it,
  as every live item has it (`weapon-balance-1`). `parameters/heal_amount` stays the template's: no
  code or movie reads it.
- New paths: no live config's value changes its type (the release's type check refuses that; the
  stock Medikit's amounts are whole numbers, its 40 % is not). The old `gameplay/items/drugs/`
  bandages and medkit stay in the archive, named by nothing.
- The cards: use, active time and weight, and `medical-cards-1`'s rows (135 arms and legs, 136
  body and head, 137 pain), yellow's also 13 (intoxication, the antitoxin's); no "Heal amount"
  (12).
- Descriptions: the coloured ones one line of what they heal, as the bandages'; the Medikit keeps
  its own.
- Levels: `item_level` 6 for blue and yellow, so Renaissance and Fringe sell them from rank 1
  (srp's rule: the level - 5); green 3, Black Market rank 3. `match_making_level` 3 for the
  medkits, 1 for the bandages, as before: a kit with one is matched as before.
- Sellers: a config's `parameters/faction` (the coloured ones); srp sells a supply whose config
  names a faction from that faction, as gear (`prices.rs`); no stock supply names one. The bandages
  and the Medikit stay the Scavengers' (`scripts/content-edit/shop.tsv`).
- The match changes: the Medikit's pain heal (`simulation_changes.tsv` row 40; all of it, `next`).
  The new items change no older game (none has one).
- The bots carry the Medikit (`bots/stock.rs`) and reckon its pain heal (`bots/plays/heal.rs` `ITEMS`,
  the bench stand-in's `MEDKIT_PAIN_TOTAL`): 1 since 2026-12-03, so a bot reckons a Medikit to leave
  no pain: it no longer presses the bandages after one for the pain, and of the items that answer its
  need it takes the Medikit where the others would leave pain (`choose_of` ranks by the need left).

## Intoxication and radiation (PROVEN in the data and the exe's tables)

- The `infection` pool takes both toxic and radiation damage
  (`gameplay/hit_params/human_hit_params.options`: of a player's hit zones only `infection` and the
  hips are not invulnerable to radiation; toxic and radiation hits on the others go to `infection`
  through `bdb_coeff`). Below full it gives `poisoning`; `radiation_sickness` lasts 10 s
  (`affect_duration_sec`).
- The affects (`hit_affects_type_enum`, its names' table in the exe's `.data`): death 0, bleeding
  1, concussion 2, hand_damage 3, leg_damage 4, critical_poisoning 5, poisoning 6,
  radiation_sickness 7, blindness 8 (the medkit's own 3 on the hands and 4 on the legs agree).
- Yellow: `infection` 1 total (full over its 3 s active course), and `remove_affects` infection 6 and 7. No pool's threshold
  sets radiation_sickness (7): the infection pool's are poisoning below full and death at 0, and radiation
  and toxic hits both give poisoning (0 of 698,871 saved worlds hold affect 7; 53,231 hold poisoning,
  `drugs_zones_artefacts.md`). Yellow's removal of 7 does nothing.
- After a 1 s delay the antitoxin (item 82, 0.1 kg) halves toxic damage for 20 s and
  restores 1/30 of the infection pool per second. Extending the active time from 15 s
  to 20 s raises the total in `scripts/content-edit/medicines.tsv` from 1/2 to 2/3.
  The game reads `gameplay/items/drugs/antitoxin.options`. A bullet does not stop it
  (drug-interrupt.md).
- A press takes the unit at once; a press while the same item is active is ignored and spends nothing
  (`medkit::action` 0x33D70A); the heal starts at the first tick past the delay, and the wounds go then
  (0x33D86D).

## The coloured medkits

| id | name | colour | from | sold by | icon cell |
|---|---|---|---|---|---|
| 390 | `military_medkit`, Military Medkit | blue | 0.27d0 (id 390) | 3 Renaissance | [16, 3] |
| 1196 | `blackmarket_medkit`, Black Market Medkit | green | 0.46c2 (id 1196) | 2 Black Market | [17, 3] |
| 391 | `science_medkit`, Science Medkit | yellow | 0.27d0 (id 391) | 4 Fringe | [18, 3] |

- 0.26g has no medkit model, in the world or in the hands: a medkit is its config, its dictionary
  row, its lobby icon (`LobbyMenu_AmmoIcons`, the "consumables" atlas) and its quick-slot icon in
  the match.
- Icons: 0.27d's atlas cells as they are (the same box as 0.26g's orange one); the green from
  0.46c2's single icon, placed in its cell where 0.27d placed the same box. The cells are free in
  the live movie (other packs draw in columns 4 and 5). The yellow is 0.27d's [14, 1] drawn in
  [18, 3]: the quick slot (below) would show [14, 1] as the Scavengers' oxygen tank.
- The quick slot: the hud movie turns an icon cell into an id, (column - 1) x 22 + row - 1, whatever
  atlas the cell is of, and shows the bitmap it lists for that id (`QuickSlots.as`: 0.26g's
  `NATIVE_HUD_ICONS`, srp's `SRP_HUD_ICONS`). The bandages (23) and the Medikit (14) are 0.26g's;
  the blue (59), green (60) and yellow (61) are srp's rows, their bitmaps the pack's lobby icons
  (`flash/hud/bitmaps/HudItem*Medkit.png`). [14, 1] is id 13, 0.26g's first oxygen tank's. Used up
  in its use time, a coloured medkit's slot shows its gray copy, the Medikit's and the bandages'
  their icon dimmed (`scripts/hud-quick-icons/check.sh`). A new medicine's cell needs an id no
  quick-slot item has, and its row there.
- **Empty artefact containers and the blue medkit.** An empty container still has a visible
  ring. `update_quick_slot` (0x23A250 to 0x23A275) supplies the artefact flag with item 0.
  `create_slot_value` (0x239CC0) gives that slot row and column 0 with `enabled` true. Its
  HUD cell lookup returns −1, passed to `getIcon` as `uint.MAX_VALUE`. Revision 116 began
  caching even this missing cell. Scaleform's Array setter (0x735BB0 to 0x731040) grows
  to index + 1, which wraps to zero and clears the array at 0x730F40. Stock cells can be
  cut from the sheet again. The replacement cells, including the blue medkit, lose their
  assigned images. A drawn slot keeps its own bitmap until it needs a fresh lookup.
  `QuickSlots.clean()` clears the slots but retains the same icon container, so a later
  bar can lose the medkit even with an artefact equipped.
  The reported 80% Onyx (item 76, [20, 1], HUD cell 2) has a valid icon. A disabled
  slot normally skips the lookup. One possible earlier lookup is during warmup.
  `update_local_player_state` walks the local player's containers before checking
  whether to show the slots (0x23B794 to 0x23B7BF), while [Keeper](artefact-skills.md)
  waits for play to start. The screenshots do not establish when an empty container
  reached the HUD. The HUD now reserves a fixed vector for valid cells,
  cuts only those cells and leaves the empty ring visible. `tools/check hud-quick-icons`
  exercises an empty ring, then rebuilds the bar with painkillers, Military Medkits,
  smoke grenades and an 80% Onyx and changes the medkit count from four to two.
- Ids: the donor's own, free in 0.26g and every pack (0.46c2's 759 and 760 for the first two are
  the Rattle pack's).
- Faction: 0.46c2's names (The Renaissance Army / Fringe Settlers / Black Market Medkit).
- Names: 0.27d's ("Military Medkit", "Science Medkit"), the Black Market one and the other
  languages new, each from its table's word for the medkit and the Black Market.
- Not done: 0.46c2's Military perk (-20 % ranged damage for 2 s). A drug can protect
  (`data/damage_protection`, as the antitoxin's `toxic`), but it is not in the owner's table.

## The Black Market Medkit's painkiller effect (the owner, 2026-12-03)

The owner: "green medkit to give [...] painkiller effect after green medkit heals you (you can no
longer use green medkit, if cancelled by damage, painkiller effect starts at that point)", then "just
painkiller effect, the difference is that you don't get painkiller bonuses from skills".

- When its heal ends (its 2 s of use and 1 s of heal), or when a bullet cuts it (in its use time or
  its heal), the green medkit gives the painkiller's effect: the painkiller's pain protection (its
  `damage_protection`, 10 % of the pain off ranged and slash hits) for the painkiller's active time
  (10 s). None of the painkiller's skills: no Potent Painkiller (its time), no
  Numb Legs, no Unflinching. The kit's modifier 58 (the drugs' hit coefficient) applies as to any drug.
- The data (content-edit `medkit-painkiller-1`): its config takes the painkiller's own
  `data/damage_protection` and its active time as `data/srp_painkiller_sec`, copied from the
  painkiller's config by the content build (`add_value`'s `copy_of`): retuning the painkiller retunes
  it. A medkit with `srp_painkiller_sec` is one that relieves after its heal; its protection records,
  linked from the press as every drug's (set_active 0x33D638), act only once its heal is over (exe
  patch 94, `medical::protect`). The card: UI property 187 `st_inv_painkiller_after`, the seconds.
- The state is the medkit's own native course, nothing new (`medical_skills::Relief`, `Course`): its
  active time is its heal's plus the relief's (patch 94's duration hooks at set_active 0x33D41B,
  medkit::tick 0x33D852 and deserialize 0x33DD65, as Potent Painkiller lengthens the painkiller's),
  its heal taken off the tick's part past the heal (`medical.medicine_heal`, 0x33D948), the last
  10 s the relief. A bullet that took health (patch 84) sets its course to the relief's length (its
  drug_activity node linked first when its active time had not begun, as the first active tick and
  deserialize do); a bullet in the relief does nothing. The world holds the course as before
  (`m_activity_time_ms`, `m_delay_ms`): the world format is unchanged, a late joiner, a resync and a
  replay see the same relief.
- The slot shows the medkit in use for its heal and its relief (the quick slot's countdown, patch 77).
  The unit was taken at the press; a second green medkit cannot be pressed while the first's course
  runs (medkit::action 0x33D70A ignores a press of an item in use), its relief included.
- With the painkiller: each is its own drug, both protections linked: the engine applies each
  protector in turn, so the pain's damage is x 0.9 (the medkit's) x 0.9 (the painkiller's, at every
  rank of Potent Painkiller since 2026-12-10): 19 %, not 20 %. Numb Legs and Unflinching follow the
  painkiller alone (`Relieved`, each source told apart). Two painkillers cannot run at once (one
  item, the press ignored while in use).
- The yellow medkit's pain heal was 1 (100 %) in revision 82, the table's `pain` (was 0.5); 0.5 again
  after it, the orange one's 1 in its place (the owner, 2026-12-03, "The pain" above).
- The bots carry neither (`bots/stock.rs`: the Medikit, the bandages, the antitoxin, the military
  medkit): nothing of theirs changes.
- Not played; the simulation changes (`simulation_changes.tsv` `next`).

## The overdose: the painkiller and the green medkit's effect at once (the owner, 2026-12-03)

The owner: "we can come up with some interesting effect if you use two", then, replacing the drunk
look and aim of #3126: "just every single second both are active +20 intoxication damage", "if it
can be more smooth [...] so that it grows linearly than jumps, let's", "in the same way anomalies
make damage (though it cannot be reduced)".

- While both reliefs run (the painkiller's from its press, the medkit's from its heal's end or its
  cut, `medical_skills::Running`; the overlap from the later start to the earlier end), the player
  loses 20 of the infection pool's 100 a second of the overlap. Both protections still apply (above).
- How (exe patch 94, `medical_skills::Overdose`, `vostok::medical::overdose_tick`): at each player's
  simulation tick (`battery.carrier_tick`, order 8), the rate x the overlap's time in the tick (the
  tick's ms, EBP = now - player +324h, or the overlap's elapsed ms at its first tick) is one hit
  through `base_player::hit` 0x2D9AE0, as a continuous damage zone's (`damage_zone_core::hit_objects`
  0x319AF0: a zone's rate x the tick, each tick, through the same call): kind toxic (4), on the face
  (its toxic damage goes to the `infection` pool, as Toxic Smoke's), no attacker (place 0xFF: a death
  of it has no killer, as a zone's), no initiator, no source item.
- It cannot be reduced (the owner, 2026-12-09: "oxygen tanks stop damage from green medkit +
  painkiller"). While its hit is in flight (`overdose_tick`'s `Dose::Applying`), each part it reaches
  passes over all that takes from a hit: patch 94's `medical.unreduced` at hit_by_type 0x32A012 goes
  on at 0x32A12F, past apply_hit_modifiers 0x332810 (modifiers 8 `anomaly_damage` and 41, the
  attacker's level rule), the part's protectors (+0C4h, each a delegate of a record linked into the
  part: a worn oxygen tank's, a drug's, an Onyx's, modifier 51 `toxic_damage` on `infection`; the
  shared protection 0x32A020), the armour with Isolation (0x32A058..0x32A0AC), the after-armour
  functors, second_chance 0x332940 and friendly_anomaly 0x332A30. The health, the wounds and the
  routes (0x32A12F on) are the game's. Any other hit is as before.
- Before (from revision 82), read in the code: a worn, switched-on oxygen tank took all of it (its
  record (face, toxic) on the face part, threshold 30..100 over a tick's dose: 0, oxygen_tank::
  reduce_damage 0x33E6F0; set_active 0x33E400 links the record while the tank is on); Resistance
  (skill 502, +0.05 isolation a rank at 0x32A083) took up to a quarter of its share routed to the
  infection pool (route_damage 0x33FA80 gives the routed hits piercing 0; the face's own piercing
  1000 is over any armour); the drugs' protections did not (patch 94's medkit::reduce_damage returned
  at once in flight), nor the worn items' toxic armour on the face (piercing 1000), nor modifiers 8,
  41, 50, 51, 54 (no attacker, none in today's data).
- It sticks: the infection pool does not regenerate; the antitoxin and the yellow medkit cure it.
  What the player gets is the game's own: the pool's hit effect, the toxic sounds
  (`min/max_toxic_damage_sounds_interval`), the poisoning below full, death at 0.
- Every game alike: the dose follows the drugs' timers, which the world holds, at the tick, so a late
  joiner, a resync and a replay take the same doses; the pool is in the world. The world format does
  not change.
- How long (no skills; the painkiller's relief is its 1 s use and 10 s active from the press, the
  medkit's 10 s from its heal's end, 3 s after its press): the medkit first, the painkiller pressed x
  s into its relief, 10 - x s (200 - 20x); pressed together, 8 s (160); the painkiller pressed y s
  before the medkit (y from 1 to 8), 8 - y s; Potent Painkiller lengthens the painkiller's (+5/+6/+7 s
  since 2026-12-10: pressed up to 5 s before the medkit at rank 3, the whole 10 s), a skill
  that shortens a use time moves its start. Neither relief can be ended early (a bullet does not stop
  the painkiller, and in the medkit's relief does nothing; a used item cannot be pressed again while
  its course runs); only the second press's moment sets the overlap. From a clean pool an overlap of
  5 s kills (5 x 20 = 100).
- Data: the painkiller's `data/srp_overdose/toxic_per_sec` 0.2 (content-edit `painkiller-overdose-1`).
- Precision: each tick's dose is the rate x whole ms of the drugs' timers; the overlap's last tick may
  count up to a tick's length more or less than the timers' end (where the medkit's tick runs in the
  player's tick: not read), a fraction of 1 of the 100.
- The first dose loads nothing (read, then measured 2026-12-03): the dose's hit takes a gas zone's own path
  (`damage_zone_core::hit_objects` 0x319CAA and the patch both call `base_player::hit`; `hit_by_type`
  stores the health, then `check_affects` and `body_part_parameters::play_effect`, 0x32A2B3..0x32A2BD).
  `play_effect` (0x32A7A0) only emits from resources the pool holds: the infection pool's `intoxication`
  effect is a child of the damage model's cook, asked for with the player (0x320C54), and its
  `color_grading_texture` a child of the effect's own cook (0x259E0C). Measured in a headless game with
  every thread sampled (a new process and an empty driver shader cache each run, two maps, the medkit
  and the painkiller pressed within 0.3 s): from the medkit's press to 4 s into the first overdose,
  neither the simulation's thread nor the main one was out of its frame wait longer than the 0.25 s
  between two samples, and no thread worked more. A 2.95 s stall of the owner's game at a first dose
  (2026-12-03) did not come again at the first dose of his next game on the same exe.
- Not played; the simulation changes (`simulation_changes.tsv` `next`).

### The overdose's look (the owner, 2026-12-10)

"A heartbeat sound", "we can build proper new 'overdose' effect too", "can even change rendering to
make lights more bright", "should be strong and debilitating because the skill is too strong
otherwise", "I don't want it to just close half the screen w/black".

- While the overlap runs, the picture of the player the hud shows (the local player; in a replay the
  one watched) is drawn through the overdose: the view blurred and doubled (a second copy offset,
  drifting round as the overlap goes on, half of the picture at 5 s), its lights blown out (the whole
  view brighter and the bright parts spilling round them, with each heartbeat), its colours more
  saturated and tinted a sick warm yellow with each beat, a slight sway with the beat. The whole
  screen stays seen; it grows from the overlap's start to its full at 5 s. A heartbeat from the
  overlap's first moment, 92 a minute rising to 150 at 5 s (`medical_skills::OverdoseLook`), each
  beat two thumps (the second 170 ms after the first, `OverdoseFrame`), and the game's own heartbeat
  (the breath hold's `sounds/collections/human/breath_hold/default/heart_beat`, nine takes; nothing
  imported) as a hud sound. As it was the moment the overlap ends; nothing for a dead player.
- Strength, to tune by eye: `OVERDOSE_STRENGTH` (every part) and `OVERDOSE_GLARE` (the overexposure)
  at the top of `srp-026g/shaders/sm_4_0/aberration.ps`, 1 as made; a change is the pack's next
  version (`overdose_pack.py`). The beat's pace: `OverdoseLook`'s `FIRST_PERIOD_MS`,
  `LAST_PERIOD_MS`, `FULL_MS` (the exe).
- How. The game's thread (exe patch 94): each player's tick (`battery.carrier_tick`) keeps its place's
  overlap; every frame (`player_icons.update_start`, order 11) the viewed place's goes through
  `OverdoseLook::frame`: a beat feeds the picture (the machine's clock at the beat and how far the
  overlap has gone) and plays the heartbeat, the end clears the feed; leaving the match
  (`game_world.deactivate`) clears it and stops the beats sounding. The render thread: the frame's
  last post-process pass (`stage_postprocess::execute` 0x1B33D4, renderer-026g.md 10.1) is turned on
  with its chromatic aberration while the feed beats, at any post-process quality
  (`postprocess.last_pass` 0x1B3378: the frame's byte +13h; the environment's aberration amounts are
  then 0, `postprocess.aberration_constant`), and aberration_parameters.w (0 in 0.26g, read by no
  0.26g program) carries 1 + the level's thousandths + the pulse (`OverdoseFrame::carried`).
  `aberration.ps` (the four permutations with the aberration, pack `overdose-view`) draws 0.26g's
  aberration, sharpen (with its floor from the pack's version 2, renderer-026g.md 10.3) and grain
  and, while w is over 0.5, the overdose between the sharpen
  and the grain. The same DXBC under DirectX 11 and DXVK.
- Cost: only while overdosing, the pass's 18 more taps a pixel (two 9-tap blurs) and 8 for the
  glare; the pass runs then even where the environment has none of its parts.
- Nothing a match computes: no world field, no server change, no row in `simulation_changes.tsv`.
- Checked: `medical_skills` unit tests (the beats' pace, the end, a rollback; the pulse and its
  carriage in one number); `check_medical_skills_026g.py`'s `check_overdose_view` (Unicorn: the
  viewed player's tick, patch 94's frame handler, the two render sites: the pass turned on with the
  environment's aberration 0, or left on with its own, w at a beat and falling between beats,
  nothing without the overlap and the frame it ends); `tools/check overdose-view` (the pack's blobs
  rebuilt from the source match the pack, the stock blobs' include records; their reflection, the
  names, slots and constant layout, is the stock blobs'); stills of the formulas on the CPU in
  `private/renders/overdose-effect/`. Not run in the game: the picture on a GPU, its cost, the
  heartbeat's load.

- Not played.
