# A door as a body of the game's physics (0.26g)

Can a static body come and go in a match, so that a door stops walkers alike in every player's game? Run on the exe's
own code: `check_door_body_026g.py` and `check_door_rollback_026g.py` (`tools/check door-body`, `door-rollback`) over
`physics_rig_026g.py`, a whole `bullet_physics_world` made, ticked, saved and loaded by the original and by the players'
build in Unicorn, and `bullet_rig_026g.py`, the exe's bullet manager over it. The same answers in both. PROVEN = read in the code and run there. Addresses are image VAs (base 0x10000). See also
`exactness_rig.md`, `collision_world.md`, `outside_a_world.md`.

## The answer

| the door is made so | do all games agree? |
|---|---|
| the body put in when it shuts, taken out when it opens (`bullet_physics_world::add` / `remove`) | **no**: 7 of 60 games parted |
| the same, and every walker's kept answers thrown away at each move | nearly: 0 of 60 games parted, but it is not safe (reason 2) |
| **the body goes in with the map and stays; a move switches its groups, and every walker's kept answers go** | **yes**: 0 of 240 games |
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

## What a door needs, then

- The leaf's body goes in with the map's own, in every game at the same point of the load, and is never taken out.
- Shut and open are its groups and masks in its broadphase handle (`[btCollisionObject+C8h]`, u16 at +4 and +6): every
  sweep and every ray asks them first (`needsCollision` 0x73D70, 0x75BD0). 0 and 0: nothing meets it.
- At every move, a load's among them, the nine caches' heads and tails of **every** controller are set to 0: also of
  the kits that are not in the world, whose answers wait for their next spawn.
- It moves at one place of the tick, never on a body in the doorway.
- Not covered: things that fly by the solver (grenades, batteries). They meet a body through the pair cache, whose
  pairs are made when two boxes begin to overlap and are not asked again when groups change.

## Under forced rollbacks

`check_door_rollback_026g.py` runs the way that holds (the leaf stays, its groups are switched) as patch 292 rolls a
replay back (`side-state.md`): each tick is heard 50 to 400 ms late, played without and then again, 2.7 times a tick with
a depth drawn anew each tick (the patch's own count) and 9 times with 400 ms kept. The door is told to move every 2 s; two
scripted men march through the doorway and push at the leaf, bullets of 15 to 700 m/s fly through the leaf, the open
doorway and into the wall, by the exe's own shot, flight, pierce, ricochet, save and load. When all of a tick is known, its
world must be the straight run's to the bit.

What it does not hold: a match's other parts around it (animations, hands, statistics), hits on players' bodies, grenades.
And a run whose games agree can still be wrong in all of them: with the body put in and out the men stand against air in
the straight run as in the other, so the check also asks that they get through the open door.

## The other way's faults

Taken back at the step's end, a walker never touches the leaf. Measured: a sprinter stops 1 to 26 cm before it (a body:
at it); at 45 degrees he stands still (a body: he slides along it); a jump at the shut leaf leaves him hanging in the
air as long as he pushes, because the fall is taken back with the step.
