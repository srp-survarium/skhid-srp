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
  Yellow 100 % since 2026-12-03 ("buff yellow medkit to give 100% pain heal too").
- A bullet hit stops a drug's use or its healing: an exe patch of its own (patch 84,
  `drug-interrupt.md`), for every drug.

## The table (the owner's, 2026-10-31)

The numbers are content-edit's `scripts/content-edit/medicines.tsv` (the one source: `make_pack.py`
reads them too); `scripts/medicines/medicines.tsv` holds each one's ids, keys, icon and seller.

- What each wins at: bandages light, cheap, a bit of everything; orange the full heal with some pain;
  blue a big heal in 1 s; green the full pain cure with the painkiller's effect after it; yellow
  the full heal that cures
  intoxication and radiation.

## How the table becomes a config

- A drug restores `amount` total health over its active time, after its use time.
  The constructor converts it to a rate; the tick applies rate x elapsed seconds.
  Pools: body 1.0, head 0.4, each arm and leg 0.5, pain 1.0, infection 1.0.
- A full heal needs at least the pool's maximum as its total. Partial heals are
  that share of the maximum: bandages' 35% body = 0.35; orange's 40% pain = 0.4
  over three seconds; yellow's 100% pain = 1 over three seconds (0.5 until 2026-12-03).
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
- The match changes: the Medikit's pain heal (`simulation_changes.tsv` row 40). The new items
  change no older game (none has one).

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
- The antitoxin keeps its own place: the light cure (0.1 kg) that also halves toxic damage for
  its active time: 15 s (the owner, 2026-11-20: "it should last 15 seconds"; 10 s before), its
  50 % of the infection pool spread over them (the total is the config's, the rate follows the
  time). The one antitoxin of the data: `gameplay/items/drugs/antitoxin.options` (item 82), 0.26g's
  own; no pack adds another. A bullet does not stop it (drug-interrupt.md).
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
  (10 s). None of the painkiller's skills: no Potent Painkiller (its protection or its time), no
  Numb Legs, no Unflinching. The kit's modifier 58 (the drugs' hit coefficient) applies as to any drug.
- The data (content-edit `medkit-painkiller-1`): its config takes the painkiller's own
  `data/damage_protection` and its active time as `data/srp_painkiller_sec`, copied from the
  painkiller's config by the content build (`add_value`'s `copy_of`): retuning the painkiller retunes
  it. A medkit with `srp_painkiller_sec` is one that relieves after its heal; its protection records,
  linked from the press as every drug's (set_active 0x33D638), act only once its heal is over (exe
  patch 94, `medical::protect`). The card: UI property 186 `st_inv_painkiller_after`, the seconds.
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
  protector in turn, so the pain's damage is x 0.9 (the medkit's) x 0.9 (the painkiller's, 0.87 with
  Potent Painkiller 3): 19 % (21.7 %), not 20 % (23 %). Numb Legs and Unflinching follow the
  painkiller alone (`Relieved`, each source told apart). Two painkillers cannot run at once (one
  item, the press ignored while in use).
- The yellow medkit's pain heal is 1 (100 %), the table's `pain` (was 0.5).
- The bots carry neither (`bots/stock.rs`: the Medikit, the bandages, the antitoxin, the military
  medkit): nothing of theirs changes.
- Not played; the simulation changes (`simulation_changes.tsv` `next`).

## Drunk: the painkiller and the green medkit's effect at once (the owner, 2026-12-03)

The owner: "we can come up with some interesting effect if you use two, for example the 'vodka'
effect from stalker", "the highest level one [...], but it also stacks", "so you get heavily
debuffed, but get a double bonus too", "the 'vodka' effect starts 2 seconds into usage, so it has
skill component to it".

- Both protections stack (above). Drunk: from 2 s after both reliefs run (the later one's start:
  the painkiller's press, or the medkit's heal's end or its cut) until the first of them ends; if
  the overlap ends before 2 s, never. Its strength rises over 1 s and falls over the overlap's last
  second (`medical_skills::DrunkKeys`, `Drunk`, `Running`).
- What it does (exe patch 94), every game alike (from the two drugs' courses, which the world
  holds: a late joiner, a resync and a replay agree; the `next` row): the aimed sway's offsets
  (`technical.breath_vibration`, after Steady Breath's) x 3 and every shot's dispersion
  (`technical.dispersion`) x 2 at full strength.
- What it shows: the game effect `srp_drunk` (gameplay/effects/effect_srp_drunk.options, a
  post-process copied from 0.26g's intoxication one: a double image by its channel blur that swings,
  a radial blur that grows), played on the drunk player at its tick as the artefacts' glows are
  (held while drunk, `effect::kept_clock_at`), its track's time the seconds of being drunk, the fall
  at 20 s of the track.
- The numbers are the painkiller's `data/srp_drunk` (content-edit `painkiller-drunk-1`): `delay_sec`
  2, `fade_sec` 1, `sway` 3, `dispersion` 2, `fall_track_sec` 20; the picture is the effect's
  keyframes.
- STALKER's (OpenXRay `CActorCondition::UpdateCondition`, `effector_alcohol`): the alcohol level (0
  to 1) lerps `alcohol.ppe` (a double image swinging by up to 3 % of the screen, colour pulses, grey,
  noise, a 36 s cycle) and `camera_effects\drunk.anm` (a 20 s cycle of the camera's pitch -14 to
  +30 degrees, heading +-10, roll +-20): the strongest level is the level 1, the animations whole.
  None of the game effect types 0.26g's data uses animates the camera (110 particles and glows, 111
  a threshold's set, 112 the post-process, 113 the hud's flashes), and the post-process's properties
  the data uses (colour grading, bloom, channel and radial blur, blueshift) have no noise: no roll or
  pitch of the view, no noise, the double image is a channel blur (LIKELY: what the properties do
  is read from their names, not the renderer). Its sway is the aimed one only (the hip shots: the dispersion).
- Not played.
