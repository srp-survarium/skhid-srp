# A door as a body of the game's physics (0.26g)

Can a static body come and go in a match, so that a door stops walkers alike in every player's game? Run on the exe's
own code: `check_door_body_026g.py`, `check_door_moments_026g.py` and `check_door_rollback_026g.py` (`tools/check
door-body`, `door-moments`, `door-rollback`) over `physics_rig_026g.py`, a whole `bullet_physics_world` made, ticked,
saved and loaded by the original and by the players' build in Unicorn, `bullet_rig_026g.py`, the exe's bullet manager
over it, and `thing_rig_026g.py`, its grenade, battery and trap. The same answers in both. PROVEN = read in the code and
run there. Addresses are image VAs (base 0x10000). See also `exactness_rig.md`, `collision_world.md`,
`outside_a_world.md`.

## The answer

| the door is made so | do all games agree? |
|---|---|
| the body put in when it shuts, taken out when it opens (`bullet_physics_world::add` / `remove`) | **no**: 7 of 60 games parted |
| the same, and every walker's kept answers thrown away at each move | nearly: 0 of 60 games parted, but it is not safe (reason 2) |
| **the body goes in with the map and stays; a move switches its groups, every walker's kept answers go, and the pairs of what flies are made anew** | **yes**: 0 of 240 games of walkers; grenades, batteries and bullets below |
| walkers never meet the body; a step that would end in the shut leaf is taken back at `controller.step_end` | **yes**: 0 of 240 games, with the walk's faults below |

A game here is one that comes in late from another's world, or one that hears everything up to 400 ms late and plays it
again; three walkers at the door, 15 s a scene, about three moves of the door in each.

## Why the body alone parts the games

1. **The sweeps keep their answers** (PROVEN). A controller has nine caches of its last 256 sweeps (+210h, +5290h,
   +B3B0h, +11440h, +144A0h, +17500h, +1C570h, +215F0h, +26670h: head, tail, the slots), found by where a sweep starts
   and ends. Only the constructor empties them (0x7B2A2..0x7B467): not `initialize` (a spawn), not `deserialize` (a
   world's load, a rollback). While the world stands still a kept answer is the sweep's; after a body came or went it is
   wrong for good, until 256 others have pushed it out. A walker pressed against a leaf that opens sweeps from the same
   place to the same place each tick and goes on standing against air. One whose ticks are played again after a door shut
   in them finds the answers of the open doorway and walks through the leaf. A game that came in since has other
   answers, so the games part.
2. **A body's place in the broadphase's tree** (PROVEN). The sweeps ask the tree of the axis sweep's ray accelerator
   (`[bullet_physics_world+30h]`+74h, a `btDbvtBroadphase`), the second child first; of two hits at one fraction the
   first offered stays. The accelerator's own upkeep (`collide` 0xB55D0, `optimizeIncremental`) is never called: the
   axis sweep's pair pass 0x947B0 works on its pair cache alone. So the map's bodies, put in once, keep one order in
   every game, whatever moves among them (a walker's leaf is taken out and hung again beside its nearest neighbour,
   which leaves the others' order as it was). A body put in during a match is hung by the boxes of that moment, the
   walkers' among them: in the check's plain room at one of three places. And its place alone changes a step: a man
   whose head touches the beam over the door and whose body touches the leaf ends elsewhere (micrometres; a world is
   compared to the bit).

3. **The pairs of boxes are kept** (PROVEN), for what the solver moves: a grenade, a battery. Such a body meets another
   only through a pair in the axis sweep's cache. The pair is made when two boxes begin to overlap, by the groups of
   that moment (`addOverlappingPair` 0xB3EB0), and nobody asks again. So with the groups switched alone, a grenade that
   touches the leaf goes on lying against a leaf that is open, or in one that has shut; in a game that comes in then
   it does not. 526 of 1,632 games parted where the door moved while a grenade touched it; with new pairs none.

## What a door needs, then

- The leaf's body goes in with the map's own, in every game at the same point of the load, and is never taken out.
- A move, a load's among them, is **one operation of three parts**, none of which holds without the others
  (`World.switch` in the rig):
  1. the leaf's groups and masks in its broadphase handle (`[btCollisionObject+C8h]`, u16 at +4 and +6), its own when
     shut, 0 and 0 when open: every sweep and every ray asks them first (`needsCollision` 0x73D70, 0x75BD0);
  2. the nine caches' heads and tails of **every** controller set to 0, the dead players' too: `remove` (0x7F520) keeps
     them, and a man who comes back to where he died meets the door as it was (shown). A controller that is made later
     starts empty;
  3. the pairs of every body the solver moves made anew: its box put far away and then where it is
     (`btAxisSweep3::setAabb` 0x94C00, `update_single_aabb` 0x750F0), which gives what a game that comes in now has.
     Its own place in the tree changes with it, as with every move of the body; no walker's sweep meets such a body.
- It moves at one place of the tick, at its end. A bullet that crosses the doorway in that very tick meets the door as it
  was, one in the next tick the door as it is.
- **It waits for a man in the doorway, and for a battery**: a leaf that shuts on a battery that is awake pushes it
  through the floor (0.9 m under it, measured). In the way is what is nearer to the leaf than the half diagonal of its
  body, however it lies (a battery: 0.33 m); a thing of another size needs its own. A grenade is only pushed aside: the
  door need not wait for it.
- It opens with a grenade or a battery against it. Opening pushes nothing, nor into the wall behind: the leaf that
  blocks stands in one place and answers or does not; the leaf that is seen to swing is a picture.
- **New pairs wake nobody** (shown). A battery may sleep (after two seconds at rest), and a pair with a static body does
  not wake it: one asleep at the leaf stays as it lies when the door opens, against air if it leaned there, until it is
  taken; one that is awake goes on falling. Either way it does so in every game: a world carries the sleep. A grenade and
  a sponge never sleep (their body's description, +4Ch; 0x357301..0x357317 sets state 4).
- **New pairs move nothing elsewhere** (shown): every thing's pairs are made anew, those with the floor and the walls too,
  and a grenade and a battery at rest in a corner lie to the bit as with a door that never moves. Their contacts do not
  outlive a tick anyway (0x750F0).

## Each moment by itself

`check_door_moments_026g.py` makes each on purpose, for a door that opens and for one that shuts: a man who died at the
leaf and comes back after the move; a move that a game believed for 1 to 8 ticks and that never was, or came later, or was
so; a game that comes in one tick before the move, at it, after it; a bullet in every tick; a man and a battery where the
leaf wants to be; a grenade in the air, a grenade and a battery at the leaf; and what a move leaves alone. Each goes red when the part it is made
for is left out (the answers kept of all, of the dead, of one direction; the pairs; the waiting; a load that forgets the
door, the grenade or the battery).

## Under forced rollbacks

Forced rollbacks in the rig, not patch 292's own: those need a door in a real match, the trial's third step.
`check_door_rollback_026g.py` runs the way that holds (the leaf stays, its groups are switched) as patch 292 rolls a
replay back (`side-state.md`): each tick is heard 50 to 400 ms late, played without and then again, 2.7 times a tick with
a depth drawn anew each tick (the patch's own count) and 9 times with 400 ms kept. The door is told to move every 2 s; two
scripted men march through the doorway, push at the leaf, fall and come back; bullets of 15 to 700 m/s fly through the leaf,
the open doorway and into the wall, by the exe's own shot, flight, pierce, ricochet, save and load; a grenade is thrown
or rolled to the leaf as it moves, a battery falls near it and is taken up. The game believes half of the door's moves
at once and some that never come, so it takes moves back both ways. When all of a tick is known, its world must be the
straight run's to the bit; and at every move a game comes in and must stay with it for two seconds.

What it does not hold: a match's other parts around it (animations, hands, statistics), hits on players' bodies, blasts.
And a run whose games agree can still be wrong in all of them: with the body put in and out the men stand against air in
the straight run as in the other, so the check also asks that they get through the open door.

## What the game itself puts into a match and takes out

Bodies come and go in every live match: a thrown grenade, the battery, a laid trap, our Sponge artefact. The two reasons
that refuse a leaf that comes and goes do not reach the walkers through them (PROVEN):

- a walker's sweeps ask for group bit 2 (`collision_world.md`, section 3), and none of these has it: a grenade and a
  sponge 818h, a battery 0A18h, a trap's hit body 808h. So no sweep ever kept an answer of one;
- hung in the tree or taken out of it, a body leaves the order of all the others as it was. So the map's bodies are
  offered in one order in every game.

| | what meets it | run |
|---|---|---|
| the battery (0A18h / 418h) | bullets, grenades, the level | `check_laid_things_026g.py`: let fall beside a man, walked through, asleep, taken, let fall by a living and by a dead carrier, taken in the air; 138 games around each moment, the same world, but with no bullet at it while it falls (below) |
| a trap's hit body (808h / 10h) | bullets' rays, grenades, batteries | the same check: laid, disarmed by a bullet (it leaves the physics in the bullet's own flight), gone, laid again, taken up, with a bullet a tick beside and into it; 136 games, the same world |
| a sponge (818h / 8, as a grenade: one maker, one capsule, one throw, new pairs every tick) | the level, grenades, batteries; no bullet | 60 scenes on the players' build with three at a time flying among three walkers and bullets: every step and every bullet the same as without them, and 0 of 120 games parted that came in late or were set back |

What moves by the solver agrees between games because its own tick throws its kept contacts away (`update_single_aabb`
0x750F0 cleans its pairs): a grenade in `active_tick`, a battery in 0x301140, a sponge in its tick.

**Two things do part games, and both are the stock game's** (shown in the rig, with no door that moves).

**A bullet at a falling battery.** A bullet's ray asks the tree for a body's box first (`btDbvt::rayTestInternal`
0xB5CA0) and the body itself only then. The box is behind: the battery's own tick brings it up to date (0x301140), and
that comes after the bullets, so they meet the box of a tick ago. How far it reaches depends on what the game played
before: in a game that stayed it is 5 cm wider on every side (`btDbvt::update` 0xAA710 leaves room for the next
moves), in one that has just loaded a world it is not, and no world tells which. So a bullet in the 5 cm between the
two hits the battery in one game and passes it in the other: the flight and the bullets' dice differ. Measured in the
tick after a load, with bullets 5 mm apart: the strip is at the lower edge as the fall begins and over the middle at
its end (4 to 8.5 cm above it, of 11), because the box is further behind the faster it falls; under the strip every
game's bullets pass through. `check_door_rollback_026g.py`'s seeds 8 and 14 (of 1 to 20) meet it and part, at the same
ticks with a door that never moves; with the box brought up to date before the bullets (`update_single_aabb` 0x750F0
of the battery's body) all twenty hold. A grenade is not met by bullets, and a battery at rest lies well inside its
box.

**A grenade over the level.** `bullet_physics_world::add` widens the world's box (+48h) by a body of group bits 0Ah, a
thrown one's 818h among them, and a bullet ends where it leaves that box. A game that loads a world while a grenade is
above the level's highest body, or outside its box, puts it in there: its box is larger from then on, a bullet shot
out of the level lives longer in that game, and the worlds differ. In the game the throw was made in, the body went in
at the hand, inside the box. It takes a throw over the top of the whole level, so it is rare; no door and nothing in
this note depends on it.

## The other way's faults

Taken back at the step's end, a walker never touches the leaf. Measured: a sprinter stops 1 to 26 cm before it (a body:
at it); at 45 degrees he stands still (a body: he slides along it); a jump at the shut leaf leaves him hanging in the
air as long as he pushes, because the fall is taken back with the step.
