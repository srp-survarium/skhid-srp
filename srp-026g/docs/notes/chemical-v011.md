# Chemical Plant v0.11 day, evening and rain

The original v0.11 plant has only day. All three projects share level 12,
loading screen 40, the minimap and vegetation. Evening and rain are new
combinations with no original plant images to match.

| Mode | Day | Evening | Rain |
| --- | ---: | ---: | ---: |
| Protective Device | 206 | 282 | 284 |
| Team Deathmatch | 207 | 283 | 285 |
| Blackout | 246 | 707 | 708 |
| Free for All | 167 | 709 | 710 |
| Freeze Tag | 432 | 711 | 712 |
| Artifact Hunt | 333 | 713 | 714 |
| Catch the Artifact | 627 | 715 | 716 |
| Arms Race | 677 | 717 | 718 |

## Day

The early port of Chemical Plant used the same older renderer as level 13
Vostok. Its daylight project now takes the same conversion as level 33
[Vostok Radar Station](v011-weather.md). It retains its IDs, geometry, lamps,
original starts and 16 original probe cubemaps. The four day projects get the
`srp_renderer_v011w` profile in place, keeping one choice per mode.

The profile comes from `material_instances/post_process/level_04_day.material`
in the original 0.11e archive (CRC32 `e48be802`). Applying the conversion
described in `v011w-renderer-1.json` to `level_03_day` reproduces the Vostok
profile. Six fields differ for Chemical Plant. Inscatter distance is 400 m,
the linear cloud colour is (2.9084, 2.7515, 2.3563), the desaturation limit
is 3.3 and the filmic shoulder strength, linear strength and toe denominator
are 0.04, 6.5 and 0.02. Day also uses the original grain, aberration and
ambient occlusion saturation, and the converted cloud rotation of 90 degrees.
The level_04 project gives specular multipliers of 1 on the global probe and
5 on `environment_probe(2)`. Keep the port's edge width for the global mask.

## Team starts

The original 22 points per team run along the two ends of the map.
`v011w-chemical-spawns-1.json` extends each set into a side building
to form a Г. Team 0 gets points 44–47 in the TV building and team 1 gets
48–51 in the building overlooking the rocks and pipes. Each building has
two points downstairs and two upstairs. Each point has its own ally box.
Each building has one enemy box covering both floors. The new points
inherit priority 2 and six seconds of protection from the ordinary starts.

The edit runs on `day_2`, `day_4` and `day_ah` before the weather copies.
That covers Protective Device, Blackout, Team Deathmatch, Freeze Tag and
Artifact Hunt. Free for All, Catch the Artifact and Arms Race use the
unchanged `_8` projects.

The nine team projects read back with 52 points apiece. Local samples of
walker collision at 0.125 m intervals found at least 7.1 m clear ahead
and 3.19 m of headroom at the new starts. The nearest damage volume was
over 6 m away. These checks cover the rooms and their connecting passages.

## Bot geometry

The [shared bot maps](player_bots.md#shared-bot-maps) use two sources
for nine choices. They are `v011e_level_04/day_2` for
Protective Device and Blackout, and `v011e_level_04/day_4` for Team
Deathmatch. The four other dumps are for comparing each weather against
its source. Evening matches after normalizing the project name. Rain
adds collision for two overhead shades and bulbs. Sharing day means bots
ignore those small obstructions. Both rain pairs have reviewed digests in
`bot-project-exceptions.tsv`. Each source has five bush volumes and both
use the level's 8,103 grass cells.

The grid key includes the spawn positions. Tactics also depend on the
grid and the map file. A spawn-only change preserves the sight key.
Rebuild both day grids and tactics after moving team starts. Check all
six fresh dumps and refresh the rain digests after reviewing the differences.

## Evening and rain

1. Copy the finished `v011e_level_04/day_{2,4,8,ah}` for that mode. The plant
   keeps its buildings, existing lamp bindings, sound environments, spawns and
   server objects. The new project lives alongside day under `v011e_level_04`.
2. Take the whole `environment` object and root `srp_renderer_v011w` table
   together from [Vostok Radar Station v0.11](v011-weather.md), either
   `v011w_level_03_evn/evening_4` or `v011w_level_03_rain/rain_4`. The table
   selects the alpha renderer. The sun, sky, clouds, rain settings and tone
   curve follow Vostok without a plant-specific adjustment.
3. Use all 16 `environment_probe` objects from `v021d_level_04/evening_4` or
   `v021d_level_04/rain_4`. Both versions have 16 probes, but their numbers
   refer to different parts of the plant. Each volume keeps its position,
   size, multipliers and [runtime texture](map-probes.md) together. Some rain
   volumes share a cubemap. These were baked for the v0.21 geometry, so local
   reflections can differ where the buildings changed.
4. Append the three weather-layer sounds from that same plant project.
   Evening has three cricket sources. Rain has thunder, drops and wind.
   Replacing the environment and probes in their existing slots and putting
   new sounds and lights last preserves the indices of all other client objects.

### The two rain lamps

The 0.21d day, evening and rain share 162 ambient lights and 20 lights.
Rain adds two warm spotlights below `atp_awning` models. Both awnings are
absent from 0.11. The two nearest covered walkways have metal undersides
at (−33.300, 7.577, 48.400) on `perehod_01` and (65.100, 8.009, 62.690)
on `perehod_02`, measured on the render triangles. The fixtures hang from
those points. The cone, bulb and light are respectively 0.312, 0.478 and
0.738 m below the mount. Each downward light retains the donor's 4 m range.

The 0.11 lights already use both original names. Give the pair distinct
names, keep the shade, intact and broken bulb and collision together, and
bind the bulb and cone at the end of each project's own visual list.
Only rain gets these fixtures.

## Fog along the tracks

The fog comes from the port, not from 0.11: 25 stages, 5 m apart, of four
`ported/v011e/track_fog` emitters across the bed. The first starts 150 s into
a match, the last at 510 s, and all stay to its end, in every mode and weather.

An emitter kept 100 cards alive, 10,000 in all. The render thread sorts and
builds every card in every frame (`render_particle_emitter_instance::render`
0x1684C0 under `stage_lights::accumulate_particle_lighting` 0x1961B0). That was
two thirds of its time in the view along the tracks, about 2 us a card on a
Ryzen 9 5900X, and the lit pixels cost the GPU as well.
`chemical-v011-track-fog-1.json` halves the cards and the rate. Alpha over
life is full from 12 % to 72 % instead of a peak at 49 %, so the bed stays
hidden with 11 layers instead of 22 (straight down, computed).

Measured on 2026-12-31 in a headless replay of map 207 with nobody in it, all
stages grown, 2560x1440, no ambient occlusion and no anti-aliasing, on that
processor with an RTX 3060 Ti under DXVK. The GPU's timestamp queries were off
for the first row and on for the others, where they cost frames themselves.

| View | Before | Half the cards | No track fog |
| --- | ---: | ---: | ---: |
| Along the tracks from the moss, fps | 30 | 72 | |
| The same, with queries | 45 | 48 | 115 |
| From the walkway, with queries | 76 | 97 | 147 |
| Inside, z 62, with queries | 53 | 80 | 147 |

A third of the cards showed holes from the walkway. Not measured: a match with
players, Windows, evening and rain (they use the same particle).

## Build order

`v011w-chemical-config-1.json` copies the two base mode configs per weather
before `modes.tsv` assigns the weather IDs (3 for evening, 2 for rain).
`v011w-chemical-weathers-1.json` runs after the project and mode edits. It
copies the four projects per weather, derives the other six mode configs
from day and appends the 16 `maps_dict` entries. The edit stops if a donor
or target group has an unexpected size. Then `v011w-chemical-lamps-1.json`
adds the rain fixtures and `v011w-chemical-day-1.json` restores day.
`v011w-retire-redux-1.json` removes the nine older Vostok level 13 choices
from the dictionary. The older projects remain inputs to level 33's layout.

For a local test build the composed content, including the lobby map table
and server game data. With `SRP_MATCH_MODES=4`, use `SRP_MATCH_MAPS=283,285`
to offer both variants in Team Deathmatch. A private room with a PIN can
start with one player.
