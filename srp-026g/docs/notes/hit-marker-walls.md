# No white hit marker through walls (patch 167)

The owner, 2026-11-21: "white hit crosses are not seen when shot through walls (except for
leaves)", "red ones are still shown when killed"; then "Through a wall, kill shows exactly what
'Kill marker only' shows"; then "should show through glass, foliage and cloth". Exe patch 167 (`client-patches/rust/patches/src/hit_marker_walls.rs`,
`src/vostok/hit_marker.rs`).

## The rules

- **The marker:** the white bars around the crosshair on a hit on an enemy
  (`root.crosshair_enemy_hit`, `Crosshair.setDamage`; `hide-hit-markers-scores.md`).
- **Through a wall:** a hit that does not kill, by a bullet that went through a wall before the
  body, shows no marker: as "Kill marker only" treats a hit.
- **A kill through a wall** shows exactly what "Kill marker only" shows: the whole kill marker,
  white at the centre and the red ends, none of the hit's own white bars.
- **A wall:** the level's collision and a prop's, of a material whose `armor` (game.materials) is
  above 0: walls, floors, wood, metal, cars, trees' trunks, glass_hard (0.10). A material of armor 0
  is not one: in the live data glass, glass_car, foliage, cloth, plastic, paper. It is the
  piercing's own rule: try_pierce lets a bullet through armor 0 for nothing (k = 1, patch 175).
- **Not a surface:** another player's body, a trap, a lamp (what a bullet hits as an object).
- **Unchanged:** a hit with no surface in between or only surfaces of armor 0; a ricochet off a wall straight
  into the body; a gun-stock hit; grenades (the game gives them no white marker).
- **Shotgun:** the pellets of one shot that hit the same player count together: one that reached
  him clear shows the marker, with all the shot's damage. So does a clear hit not shown yet when
  a hit through a wall follows it.
- **The next hit** that is not through a wall shows the marker as before, its size all the
  damage collected on that player.
- **The hit marker list** (Settings, HUD): All is the rules above; Kill marker only and Hidden
  as they were.
- **Unchanged too:** the kill feed's wall icon, the marks of where the player is hit from, every
  sound, what other players see.
- **Replays:** the replay's hud follows the same rules.
- **Nothing a match computes changes** and nothing in the worlds: no `simulation_changes.tsv` row,
  no world parser change.

## How

- **The game** (PROVEN, the 0.26g exe): a bullet's hit on a player goes `bullet::try_pierce`
  (0x32D960) -> hit_impl (0x2D9B90) -> `player::generate_hit_event` (0x1F3C70), which adds the
  pain the victim lost over pain's maximum to the shooter's `inflicted_damage_collector` (player
  +0F534h: the victim's place, the time, the fraction, at most 1; reset for another victim, and by
  player::tick 0x246F10 some time after the last hit). It is world state, saved with the player.
  `player::st_draw` gives the drawn player's collector to `game_world_ui::draw_damage_collector`
  (0x238230, at 0x247467), which calls `root.crosshair_enemy_hit(fraction, 200, false)` when the
  victim or the fraction changed from its copy. Only bullets reach the collector (0x1F3CAA).
  The kill marker is another call, `crosshair_enemy_hit(1.0, 200, true)` (0x23CF20, the kill
  event's), which the movie draws the same with All and with Kill marker only (#2022).
- **A bullet's surfaces:** check_collision (0x32D4E0) gives try_pierce the triangle's material
  (bullet +4Ch) and the hit receiver the ray met (0 for the level); try_pierce reads the
  material's armor at its +4Ch (0x32D980). The bullet keeps only counts (+84h, +88h), so the
  patch notes what it went through.
- **The patch** (three lohooks, `sites_026g.tsv`):
  - `bullet.pierced` (0x32D88A, check_collision once try_pierce let the bullet through): a round
    (ranged ammo) through a surface whose material's armor (its +4Ch, read from the game as
    try_pierce reads it) is not 0 is noted by its key
    (its id, +4: the manager's count of bullets fired, which a reloaded world gives it again),
    the last 128. Not its +5Ch, m_born_time_in_ms: change_trajectory moves that on at every
    pierce (0x32EE7E), so the hit on the body behind the wall had another;
  - `damage_collector.hit` (0x1F3D76, generate_hit_event's store into the collector): the
    shooter's mark, by place: a clear hit pending its draw, or walled (the collector, the victim
    and time it shows) when the bullet was noted and no clear hit is pending;
  - `damage_collector.draw` (0x238272, draw_damage_collector once the collector changed and it
    took its copy): a walled mark of what the collector shows skips the marker's call; a pending
    clear hit is drawn and no longer pending. The copy is the game's, so the next change is seen
    as in the original.
- **Rollback and re-simulation:** the marks are this game's alone, kept beside the world. A hit
  made again by a re-simulation (the same bullet into the same collector, victim and time; the
  last 128 hits kept) leaves the mark as it is: the hud drew it already, and the draw's copy does
  not change, so the hook's draw is not reached for it. A hit new to this game (one the
  re-simulation makes for the first time) makes its mark from the bullet's key as before.
- **Before 2026-11-29** (the owner, playing rev75: "walls shots still show white markers") every
  hit made again took a new mark. A clear hit made again after its draw stayed pending (no draw
  came to clear it), so the next hit through a wall, until the collector's reset 500 ms after the
  last hit, showed the white marker; a re-simulation going back over a clear hit and a walled one
  after it did the same. A world load re-simulates every hit after its time, and another player's
  late input brings one, so a target hit in the open and then through his cover showed it. The
  Unicorn check's re-simulation cases show the marker with the revision 75 code.
- **Before 2026-12-02** (the owner, playing rev80: a player standing behind cover and shot at
  always showed the marker) the key was the id and +5Ch. The pierce is noted before
  process_front_face_piercing's change_trajectory moves +5Ch on, so no hit through a wall ever
  matched its note and every hit was clear. Seen in a replay of a live rev80 match (School,
  Research) with a log of the hooks: bullet 42 noted at the wall with 78522, its earlier hits
  78437 and 78514; 118 of the 129 hits clear, and most of the 11 walled ones followed a clear
  one still pending, so they showed it too.
- **Limits:**
  - a hit's mark follows the bullet only from the moment this game ran the pierce: a world
    received with the bullet already through the wall (a late join, a resync in its flight) shows
    that bullet's hit;
  - the marks are not rolled back with the world: a re-simulation can leave a clear hit pending
    where it no longer is, and a walled hit re-simulated after it then shows the marker.
- **The kill marker** (PROVEN, not touched by this patch): the world's kill event drives it
  (`process_kill_cross_events` 0x1FB6C0, `on_kill_cross_event` 0x233770), not the collector.
  The original loses it for a kill first simulated in a re-simulation, which this patch made
  silent through a wall; patch 191 keeps it (`kill-marker.md`).
- **Checks:** `../../client-patches/check_hit_marker_walls_026g.py` (Unicorn: the three sites in
  both exes, the marker the hud gets in each case above, a lethal round through a wall and its
  kill event walked to the kill marker's invoke in both, the registers the original's, the kill
  marker's and the draw's bytes but the hook's the original's), Rust tests, the hud movie's Ruffle
  harness (`../../scripts/hud-options/check.sh`, its HudHarness: a kill after a hit's white bars
  with All draws what Kill marker only draws). Not yet played.
