# The calm walk

A man who does not expect anything walks at about 1.5 m/s with his weapon lowered, stops, looks round. The game has no
such walk. Being calm is a **state of the man**: his weapon stays in his hands, and his body takes its clips from a list
of its own, as the body of a man who carries a battery does. The motions that he can be told to play are a second list.
This note is about the clips and the lists.

| | |
|---|---|
| Clips | pack `calm-walk` (`scripts/calm-walk/make_pack.py`), `animations/single/weapons/srp_calm/player/` |
| Clip list | `gameplay/srp/calm_walk.user_animations`, a copy of the rifles' with the calm clips in it (`content-edit/calm-walk-1.json`, by `scripts/calm-walk/make_list.py`) |
| Numbers | `scripts/calm-walk/calm_clips.py`: entries, lengths, metres. The crate `calm-walk` has the same, and its test holds the two together |

The list serves every weapon that is held as a rifle is: a weapon's own hold is not in it, but laid over the body's clip
from the weapon's states (`weapons-046.md`). The rifles' list is not changed, and no item names the calm one.

## The clips

| Entry of `stand` | Clip | Frames (30 a second) | Second piece at | Metres |
|---|---|---|---|---|
| 0 | stands, looks left and right | 798, again and again | 399 | 0 |
| 6 | walks | 38, a cycle of two steps | 19 | 1.85 |
| 12 | sets off | 80.5 | 61.5 | 3.25 |
| 48 | stops and stands on | 122.9 | 19 | 2.46 |
| 18, 42 | turns a quarter on the spot, right and left | 97.6 | 66.8 | -0.04, 0.01 |
| 30 | jogs | 24, a cycle of two steps | 12 | 2.8 |

- **Pace:** 1.55 m/s for a man without a load. The game plays a man's forward clips at 1.06 times his own factor (what
  he wears and holds, his skills), and the clip moves his body, so his boots do not slide at any rate.
- **Two pieces a clip,** as every walking clip of the game has: one a step. A clip that joins others of its time group
  takes over the piece and how far it has got (`walk_blend.md`). So the start ends in the walk's second step, and the
  stop begins with the walk's first.
- **The jog** is for a calm man who has to keep up with a player: 3.71 m/s, a player's walk. Its hips, legs, way and step
  sounds are those of the game's own forward clip, unchanged; its trunk, head, arms and hands are the calm walk's.
- **Entries 12, 18, 30, 42 and 48** are ways that a calm man never takes. They only carry the clips; nobody presses such keys
  for him. The entry after each is the same way while he fires.
- The turning clips do not turn the body.

## Which clip, when

The crate `calm-walk` says it, from what his keys say and what he plays: the exe patch asks it at the game's own pick of
his clips, and the match server where it reckons his body.

- He stands; with the forward key he sets off, and walks once he has set off. With the key let go he stops, and stands
  once he has stopped.
- **The stop has to begin in the walk's first step,** at least 0.3 s before it ends. Let go later he walks on to the next
  first step. Let go before he has taken his first step, he just stands.
- So **a calm walk comes in lengths:** 5.7 m from stand to stand, or 1.85 m more, or twice that more.
- Made calm while he runs, he goes over to the walk in step.
- **So it cannot end on an exact place:** a man sent to the metre of a door or of a motion of two would pass it, turn
  and pass it again for ever. For the last metre to such a place he is told `CalmPace::Exact`: his legs are the jog's,
  which are the game's own forward clip, the trunk, arms and gun stay calm, and with the key let go he stands at once,
  as any man does. He keeps it until he has no such place, wherever he turns.
- **He jogs where he would walk if the rule says so** (`CalmPace` of `Command::Calm`): his keys are the same. He falls into the
  jog at once from where he stands, as any man does, and goes between walk and jog in step. With the key let go in the jog
  he slows down to the walk and stops from there.

How far that takes him in each tick is the crate's too (`calm_walk::Gait`), so that the match server finds him where the
game has him: within 3 cm over two recorded walks of 5.7 and 9.4 m.

## Motions

A gesture, a pose that he holds, a small act: a clip each, of a list of their own.

| | |
|---|---|
| Rows | `scripts/motions/clips.tsv`: stance, clip, length, whether the left hand is on the weapon, whether the gun is in the picture, the thing in the right hand (patch 626, client_patch.md 3.178), and when a free left hand leaves the weapon and is back. The match server reads it too |
| Clips | pack `motions` (`scripts/motions/make_pack.py`), `animations/single/weapons/srp_motions/player/` |
| Clip list | `gameplay/srp/motions.user_animations`, a copy of the rifles' with the clips in the first places of its tables (`content-edit/motions-1.json`, by `scripts/motions/make_list.py`) |

- **A new motion is content:** its clip in the pack, its row behind the others of its stance, the list made anew. A stance
  has 108 places. A match's options name the clips by these places, and so does a recording.
- **What a clip has to be:** the whole body, from the calm stand and back into it (or into the pose that it leads to), in
  one piece, the body where it is. He plays it only where he would stand calmly: he comes to a stand first, and a step,
  his sights, a shot or the alarm end it over 0.3 s.
- **His left hand** is on the calm hold of his gun, or free where the clip has it. The right one always has the weapon.
  The clips are made with one gun, so a free hand is called back before a motion's last clip ends, by the time of the
  game's ease (0.3 s): it goes straight to the calm place of the gun that he holds.
- **A motion whose clip is still near the gun while the hand is free** says in its rows when the hand leaves the gun and
  when it is back (`leaves`, `back`): until then, and from then on, the hand is on the gun that he holds (a crouched
  man's at its aiming place), and it goes to the clip and from it by the same ease.
- **When it is over** is the rule's word (`mission_rule::Motion`), by the clip's length in the row, which the pack's maker
  measures. The next clip is taken 0.4 s before, so the last 0.4 s of a gesture have to be the calm stand already.

## A man with no gun to be seen

The calm clips and the game's own are made round a gun: without one a man would stand as if he held it ready. So while
a man's gun is put away (`State::unarmed`; a player too, not one who lies fallen):

- **where he stands** and the rule has him play nothing, calm or not, he plays `srp_scene_rest`, the arms hanging
  (`calm_walk::unarmed`). It is the base from which his other motions fade in and to which they fade out;
- **both his hands** are where his clips have them, under every clip: none is put on the gun.

**Walking and crouched he has no clip of this kind yet,** and goes as with his gun. The walk needs clips of its own, with
the legs and metres of the calm walk (the match server moves him by them) and the arms hanging.

## A man with a pistol

He carries it in the right hand beside the thigh, the muzzle down and a little ahead, the left arm hanging. A pistol in
both hands before the belt was looked at too: it reads as a man on guard.

The game lays a layer on his arms while he holds a pistol (`.../<family>/player/stand/3rd_view/on_site/hands_only/idle`),
of three kinds: that of the TT-33's family, of the revolver `magnum`'s and of the Mauser's. They differ by up to 50
degrees a bone, so each family has a calm list, a motions' list and a fallen player's of its own
(`content-edit/pistols-1.json`), with clips that are the long gun's in the legs and the body and, with the layer on them,
the pistol man's in the arms (pack `pistols`, `scripts/pistols/`). The server measures and moves him by the long gun's
numbers, which the pack builder checks.

A mission's game loads all twelve lists with its world (`calm_hold::CLIP_LISTS`: the long gun's three and each
family's) and takes a man's by the gun in his hands (`calm_hold::Clips`). Its left hand is not put on the pistol while
he is calm, and its right forefinger lies along the frame. While a player is down the clips have both of his hands, the
pistol's way too.

The game gives the match up over a list that is missing, or a clip of one that has no file. The content build
(`release/clip_files.py`) reads the lists' paths from `calm_hold::CLIP_LISTS` and makes no patch unless every clip
that they name has its `.b-spline` and `.bones_names` among the files that players will have.

## Where the match server has him

The server reckons every man of its own from his keys, tick by tick, between two worlds of the game. A calm man goes by
the crate's metres there (`bots/body/calm.rs`), in the game's own body and in the simple one, and in the bench's
stand-in for the game.

- **A man of a mission goes calmly as long as his alarm is calm** (`Bots::calm_to_tell`). When that changes, the match
  commands his games so (`Command::Calm`, with his pace) and tells the reckoning the same for the command's last tick
  (`BodyTrack::tell_calm`), 0.35 s ahead of the clock and so before the bot decides that tick.
- **A friend of the players goes calmly while he is at ease** (`bots/alert/ease.rs`): nobody worries him, and he and the
  players beside him have for a while stood or gone no faster than a player's walk, upright. Following or leading them at
  their pace he asks for the calm pace, rifle low; one who sprints after them or before them does not.
- **He alone jogs:** when he has more than `calm_jog_from_m` to go, and then on until he is there. With less to go he
  walks. A group on its round has no reason to hurry, however long its way.
- **He goes by his clips** while he stands or goes straight ahead, without crouch, sprint, sights, fire or jump. Any other
  move is every man's, and he goes over to it from the speed that he had. Crouched in place he plays a motion for a
  crouched man, if he is told one; that moves him nowhere.
- **A world does not say how far his clip is.** The server keeps it beside the feet of each tick, for his clips go by his
  keys alone, and goes on from there when a world corrects his place.
- **`Estimate::lets_go`** says when to let the key go for a point ahead.
- **A bot asks for the pace `Pace::Calm`** (`bots/drive/calm.rs`): he turns to his way before he sets off, comes round a corner
  in a curve, turns slowly, and lets the key go in time to stand where he goes. His round is `bots/plays/round.rs`.
- One who is made calm with the key down walks at once, without setting off.

## Where he has his hands

The game's last step puts a man's hands and fingers on the places that his weapon's model has for them
(`attachments.md`), whatever his clip does with his arms. Those places are made for a man who aims.

- **The right hand** has the grip in both, so its place is good for the calm carry too: the wrist is bent 18 to 28 degrees
  on most guns. Its forefinger does not stay in the trigger guard: it lies on the side of the gun, and
  each row has it.
- **The left hand** is not. Its place wants a forearm that comes from below and behind; the arm of a man who carries the
  gun across his body comes from above and the side. On an AK-74N the wrist would be folded 72 degrees sideways.
- So a calm man has **a place of his own for the left hand**, and fingers that close there: one row a kind of gun in
  `crates/calm-hold`, which exe patch 608 reads. On the AK-74N the hand lies 4 cm nearer to him than
  when he aims, under the wood, the wrist bent 25 degrees.
- **How a row is made:** from the forearm outwards. The gun stays where the clip has it; hand and forearm are turned about
  the handguard until the wrist is nearly straight, the palm and every finger lie on the gun and in nothing, and the
  forearm is free of the clothes. A hold is judged on the whole man, hand and forearm together, never on the hand alone.
- **The left elbow** is the clip's, and the clips are the AK-74N's. A row turns it by the few degrees that its own gun
  needs, so that the forearm is as free of the clothes in the game as in the picture that the row was judged by.
- **The right elbow** is turned too for a gun whose stock stands where the sleeve goes (`right.rs`, a table by gun),
  30 degrees either way at most (further out it stands like a wing). Where that is not enough, the row **carries the
  gun**: turned about the right hand's place, dipped or raised, and moved, and both arms bend and swing after their
  hands (`arm.rs`). A carried gun comes and goes with the left hand's way to its calm place, the elbow with the calm set
  of the right hand's fingers, so both take their 0.3 s; a player at the work of his hands is given that set for it.
  Neither is done for the figure out of whose eyes the picture is, and nothing at all is written for a gun without them.
  Up to 2.7 cm of a stock stays hidden in the sleeve.
- **A gun without a row,** and one with a grip fitted for that hand, is held at its aiming place.
- **Every long gun has a row,** for the players, who bring their own. A mission's men are given fifteen of them
  (`calm_hold::for_a_missions_man`): all that their kits have, for every role and level, but five. The PP-2000
  and the SR-2M are so short that the forearm goes 3 to 8 cm into the vest and the wrist folds by 36 to 47 degrees; the
  P90 and the Vector are of the same kind; on the SR-3M a hand before the foregrip looks as if the man forgot the grip,
  and a fist round a foregrip or a magazine wants a forearm from behind (60 to 120 degrees at the wrist, whichever way
  it is turned).
- **Who would carry one of these has another gun of his level** (`outfit.rs`, `in_place_of`), as loud and about as strong.
  Damage a second at the level's chest armour, close, with reloads in brackets, and how far a warned man hears it (a man
  who suspects nothing hears a silenced shot to 20 m):

**A clip's word about a hand is ours only when it is said to a weapon.** Every thing that a man holds has a hand IK
solver at +200h of its object (0x295560): a battery, which a mission's case is, a medkit and a grenade too, and their
clips say the hands' places to it. A finger corrector a weapon's object has, and a map's animated object
(`object_skeleton_visual`, solver +154h, corrector +7D8h). So 608 asks who called (0x2959A0 or 0x298840, a held object's
handlers) and what kind the object is (its vtable) before it takes anything round a solver for a weapon; every other
word goes to the game as its clip says it.

  | Level | For | He has |
  |---|---|---|
  | 7 to 10 | PP-2000 4.0 (1.8), SR-2M 4.2 (2.1), 240 m | UMP45 3.6 (1.7), 240 m |
  | 11 to 15 | SR-3M 4.4 (2.0), Vector 5.3 (2.0), 80 m | AS Val 4.6 (1.7), 80 m |
  | 11 to 15 | P90 4.0 (1.8), 240 m | AK-12 3.9 (1.9), 240 m |

  A gun that a look names (`gun=`) is never exchanged: it takes the rounds of its role's own gun, or the lobby refuses it.
- **No man of a mission has a gun without a row.** A test goes through every role's kits (`outfit.rs`), and the lobby asks
  the same of each mission when it starts, with the game data that it has: it does not start with a mission whose look
  names such a gun (`gun=`) or could draw one.

## What is known

- **Seen in the real game** (23 December 2026, flat ground), with the same poses on a rifle: the walk at 1.487 m/s, never
  more than 0.75 m from where the server reckoned the man.
- **Measured without the game:** a boot slides at most 4 cm when he sets off, 3 cm when he stops, about 1 cm a step.
- **Seen in the real game** (24 December 2026, a replay on uneven grass and sand, with a trial's stand-in for the
  mission's mark): the list itself, the man's own rifle lowered. He sets off, walks at 1.55 m/s, stops from either step
  and stands; the mark taken from him in mid-walk and given back while he runs. A game that was thrown back 50 to
  400 ms in every frame came to the same worlds.
- **A machine gun** (RPK, the same day, in a house and on rubble): both hands on it, lowered in every step, up at an
  alarm and down again.
- **A pistol does not go with a long gun's clips** (APS, the same day): their arms are a rifle's, his left arm folds
  back at the elbow and the hand is gone. So each family of pistols has lists and clips of its own (below).
- **Not seen:** the list in a match with a server; shotguns and long rifles; slopes over 5 degrees, on which the game
  does not set boots to the ground.

### Twins for bulky armour

A clip whose name ends in `_bulky` is the twin of the clip without it, for a man in bulky armour: the plain one would sink his hand into his clothes. The twin lasts as long and has the same marks, so only the drawing differs; the server moves and times him by the plain clip. Patch 606 picks it as the clip starts (`mission_rule::twins`): the list of motions has the twin, and his torso piece is measured as 2.9 cm or more out (`calm_hold::slung`). Else the plain clip. A new twin is a row of `scripts/motions/clips.tsv` and its files; a family of pistols without files of its own for it gets its plain clip under the twin's name (`make_pack.py`). The content build refuses a twin of another length or with other marks.
