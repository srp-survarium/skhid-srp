# Night vision in a mission (patches 630 and 632)

## For who writes a mission

```kdl
night-vision on                 // the squad has it: each player brings the goggles down with their key
night-vision on put-on=#true    // and they come down as it reaches him
night-vision off                // taken away
```

It lasts until the mission ends and has no battery. A checkpoint keeps it; a restart from a checkpoint made before
the step takes it away. One who joins late or comes back has it, and with `put-on=#true` has it down over their eyes.
The tube gets power with the first frame seen through the player's own eyes: goggles put on while a scene's camera
holds the picture stay dark until control of the eyes returns, and are then seen coming up (black, the click, green).
`put-on=#true` also brings them down for one who has had them up since they were given and never had them down.
Nothing of it goes to the player's account.

The key is `night_vision_goggles` in the game's key settings, `L` as shipped. Outside a mission that gave night
vision it does nothing.

## How it goes through the game

| Step | Where | What |
|---|---|---|
| the step | `crates/mission` (`Goggled`), `crates/mission-run` | the story keeps what was said last; checkpoints keep it |
| the command | match server, `game/mission/night.rs` | `Command::NightVision` (0x2E) when the story's word differs from what the games were told, and again after a restart |
| the world | `crates/mission-rule` (`night.rs`, layout 41) | one byte: none, had, had and put on |
| the player's goggles | `crates/night-vision`, patch 632 (`goggles.rs`) | down or up, warm-up and die-down in milliseconds, the click; drawn on the player's PC at once |
| the switch, told | client report kind 11 (`srp_validate::goggles`), `night_vision::Telling` | the game says where its player's goggles are, again until the world shows it; each switch numbered |
| who has them down | match server, `game/mission/night.rs`; `mission_rule::GogglesBook` | believed only while the mission has given night vision; dropped with a player who leaves, a restart or `night-vision off`; commanded 250 ms apart at the closest |
| the world, per player | `Command::GogglesDown` (0x35), layout 45 | one bit a place; a new life keeps it |
| the picture | patch 630 (`night_vision.rs`), `shaders/sm_4_0/night_vision.ps` | a third technique of the post blend (beside the game's and patch 350's), drawn instead of them while the tube gives light |

The picture is drawn from the linear scene before the HUD, so the HUD keeps its colours. A hit, a fall
or a death does not put the goggles out: the picture stays while the player lies and, once dead, in the view of his
body from outside (patch 640), until the mission gives them anew to the reborn one. It has no picture for a cutscene's
camera, and goggles brought down over one who is not looking through his own eyes get power when he does. A replay is watched through the goggles of the man the camera is on, by his bit
in the world (`night_vision::Watched`): turning to him shows him as he is, his switches warm up and die in front of the
watcher. A player's own screen never waits for the server.
In the free view nobody is looked through and no goggles' picture is drawn: the replay's client has no local player
then (`check_watched_goggles_026g.py`).

## Who has his goggles down, for what draws other players

In the patches: `with_rule(thread, |rule, _| rule.goggles_down(place))` (`crate::mission_rule`), with `place` a
`mission_rule::Place` of the player's place in the match (`Place::new(player.place())`), in a live match and in a
recording alike; none outside a mission. The bit says where the goggles are, not that he is alive; it is clear while
the mission has not given night vision. For the game's own player it lags what he did by the way to the server and
back: draw him by `night_vision::Goggles` (`goggles.rs`), and others by the bit.

A checkpoint keeps the night vision, not who had it down (no saved form for that): after a restart each game puts the
goggles as the mission gives them and says so again.

The sound is the game's `weapons/show_hide_aimed_states/show_state`, asked for when a mission's match begins.

## The goggles seen on heads (patch 644, `mission_goggles.rs`)

A man who has a pair is seen with it: a player of a squad with night vision, up on the brow or down over the eyes; a
man of the mission's (a cast group or character with `night-vision`) down, while his bit says so; nobody who holds a
pair in his hand. `State::goggles_on_head` says which. They, and the bag on a man's back, are drawn exactly while the
game draws his head: so never for the one out of whose eyes the picture is, who plays or who is watched in the first
person.

Where they sit is measured offline for each face of the game's data and each thing worn on a head, in the crate
`goggles-worn` (`table.rs`, written by the export script): the pose of the goggles' own model in the Head bone, and the
model of the strap or the mount that holds them there, which lies in that bone's space. Cloth, leather and fur take
straps over them; a hard helmet takes a plate, which goes with the helmet when that is shot off. Where the brow has no
room (a visor, a brim), they stand out before it, tipped up, the eyes free below.

The models are put at the head from the bones of each drawn frame (`player_draw.bones`, and `player_draw.held_item`
for a fallen man who holds nothing), so they follow the head and the body. A man who is not drawn for three frames
loses them from the scene. They come from the pack `mission-goggles-worn`; without it nobody is seen with them, and one
log line says so. `check_mission_goggles_026g.py` runs the patch.

A pair that lies and waits to be taken is an effect of the mission's (`effect <name> goggles`, scenery kind 13): a
model that is there until the effect is switched off. A scene switches it off as long after the act that takes it as
the act's clip has the hand reach the pair. The bag they lie in is two effects, `goggles-bag` (closed, kind 14) and
`goggles-bag-open` (kind 16), switched in one step; the closed one goes only when the open one can be drawn.

## The bag on a man's back

`wear on who=<character> thing=goggles-bag` hangs the closed bag on his back and `wear off who=<character>` takes it
off; a skip, captions only and a checkpoint keep what the story said, and it stays on his body if he dies. The server
commands the places that wear it (`Command::BagsOn`, 0x37; state layout 53), again after a restart. Patch 644 puts one
model (`worn_goggles_bag`, pack `mission-goggles-worn`, made in the space of the bone Chest, its strap over the
shoulder) at his chest from the bones of each drawn frame.

## Small detail and distance

Far off, the grain of a surface and single blades fall into single pixels: a speckle as strong as a man among them,
which hides him. So the shader evens a far pixel out with the eight pixels around it that lie at about its depth (none
of it nearer than 5 m, all of it from 20 m; less in a magnified view), and the ring a far pixel is set off against
shrinks to a pixel or two, so that what is as wide as a man keeps its own light against what is behind it. The grain is
weaker than the tube's first. Nothing tells a man from anything else, and there is no outline or glow. It has been
judged with a man at 20 m on open ground; farther men, a fire, a lamp and a magnified scope have not been.

## Rooms

A room has no dark sky and no dark distance, the lamp reaches all of it and the tube amplifies the whole to mid grey:
the picture was one flat light green there. So in a room what is near takes less of the scene's light (0.3) and of the
lamp (0.65 right before the wearer, half of that at 6 m), so that far corners and the far end are dark; what a door or a
window shows 30 m and farther stays as it is outdoors. Not through a magnified scope.

Whether the wearer is in a room is the game's to say (`night_vision::room`), from the place itself and never from the
picture: ten times a second it casts rays into the level round the eye the scene is drawn from, nine up (25 m) and
eight round (30 m, a little up; a tree's leaves are none). It takes both a roof and walls. The share moves to what the
rays say evenly, the whole way in 700 ms; a new place (another man, the goggles down again) is taken at once. It
goes to the shader in the grain's seed (`seed_marks_room`), which reads a number without it as the open. Until
pack night-vision@5 the shader judged this from 24 points of the frame it drew: any post or bank crossing a point
changed the whole picture's brightness by up to a half from one frame to the next.

## Sights

- The marks (a red dot, a holographic reticle, a scope's cross) are drawn by patch 386 into the composed frame at
  `postprocess.reticle`, before the blend, so the picture sees them. Intensified like the rest, a red dot would count
  only in the red channel and drown against a lit wall. So in a frame that has marks, and in no other, patch 386 has the frame copied just before it draws them to
  `$user$accum_diffuse` (the lighting's sum, used up by then and cleared before the next frame; `$user$generic1` will not do, the blend draws into it and would read it as 0), and what leaves the range of the copy's 3 by 3 neighbourhood is the mark's (the frame is smoothed over time, so a plain difference would take every lit surface for a mark):
  what a mark added is drawn at full light over grain, edge and shoulder, with no halo; where a mark darkened the
  frame (a black line) the goggles' lamp is darkened as much, since the G-buffer does not know the mark.
- A magnified scope's view (`weapon.scope_view` with an optic that hides the gun) has a dark edge of its own: the
  tube's edge is not drawn then, and the lamp leaves what is nearer than 3 m, the scope's own body, unlit.
- With post-processing off the blend does not run and there is no night vision picture at all. The stage's option
  byte (opt+11Eh) is 1 by default; no setting of the game's menus is known to clear it.

## What the arms' motion needs (not built)

`night_vision::PUT_ON` is the motion of the arms that brings the goggles to the eyes: its length, and the moment in
it at which the tube gets power (`power_at_ms`). Both are 0 while there is no motion.

## Sites

| Site | Address | Why there |
|---|---|---|
| `post_blend_XX.compiled`, `.pass`, `.grain` | patch 350's | each post blend effect compiles one technique more; `.grain` also binds the G-buffer's depth, normal and albedo for the infrared lamp |
| `postprocess.blend_apply` | 0x1B2A35 | takes technique 2 before patch 350 chooses between 0 and 1 |
| `postprocess.blend_constants` | 0x1B2C13 | the two constants go in the tone curve's `filmic_tonemap_packed_parameters`, which this program has no other use for |
| `game_world.after_move` | every frame | what the world says, and what is drawn |
| `camera.apply` | every scene drawn | the eye from which the room is judged |
| `game.tick` | every tick of the game | the player's switch goes to the match server |
| `hold_keys.key`, `mission_keys.button` | the player's handler | the key, after a mission's talk has taken its own |
| `game_world.deactivate` | the match's scene left | nothing is drawn over the lobby |

## A game without the pack

Patch 630 looks for the shader in the mounted patches before it adds its technique. Without it the game starts
as ever, its log says so once, and the goggles give no picture. When a mission first gives night vision, patch 632
shows one line on the screen, once a match: the files are missing, update the game
(`st_srp_night_vision_missing`). The server is not told and does not refuse the mission.
