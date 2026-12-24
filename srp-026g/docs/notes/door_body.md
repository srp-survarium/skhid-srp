# A door as a body of the game's physics (0.26g)

Can a static body come and go in a match, so that a door stops walkers alike in every player's game? Run on the exe's
own code: `check_door_body_026g.py`, `check_door_moments_026g.py` and `check_door_rollback_026g.py` (`tools/check
door-body`, `door-moments`, `door-rollback`) over `physics_rig_026g.py`, a whole `bullet_physics_world` made, ticked,
saved and loaded by the original and by the players' build in Unicorn, `bullet_rig_026g.py`, the exe's bullet manager
over it, and `thing_rig_026g.py`, its grenade and its battery. The same answers in both. PROVEN = read in the code and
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
  through the floor (0.9 m under it, measured). A grenade is only pushed aside: the door need not wait for it.
- It opens with a grenade or a battery against it.

## Each moment by itself

`check_door_moments_026g.py` makes each on purpose, for a door that opens and for one that shuts: a man who died at the
leaf and comes back after the move; a move that a game believed for 1 to 8 ticks and that never was, or came later, or was
so; a game that comes in one tick before the move, at it, after it; a bullet in every tick; a man and a battery where the
leaf wants to be; a grenade in the air, a grenade and a battery at the leaf. Each of these goes red when the part it is made
for is left out (the answers kept of all, of the dead, of one direction; the pairs; the waiting; a load that forgets the
door, the grenade or the battery).

## Under forced rollbacks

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

## The other way's faults

Taken back at the step's end, a walker never touches the leaf. Measured: a sprinter stops 1 to 26 cm before it (a body:
at it); at 45 degrees he stands still (a body: he slides along it); a jump at the shut leaf leaves him hanging in the
air as long as he pushes, because the fall is taken back with the step.
