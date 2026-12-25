# Bear traps (`base_trap`, dict 68) in 0.26g

Written 2026-10-26 for the PvB bots' traps (WP-T). PROVEN unless marked: read in the exe (`booby_trap_core`
0x3043C0.., `booby_trap_set_core` 0x305950..0x3068E0), in `gameplay/items/devices/blackmarket_trap.options`, and counted in 987
traps of 402 live matches of 12+ humans. The full record with scripts is outside the repo (`traps-record`).

## The item
- The only trap, category 11, a stack, level 1, Black Market. A bear trap: no explosion (`is_explosive: false`).
- Placed on the **release** of its quick-use bit (`inventory::action(slot, 0)` -> `booby_trap_set_core::action` 0x306720 ->
  `try_to_place_trap` 0x305EA0), no hold, no animation, weapon stays in hand. The bit is `0x4000 << (n-1)`, n the trap's rank
  among the kit's filled pockets, boosters not counted (519 placements, no exception).
- Ray from the head along the view, **2.0 m**, the static walk geometry (group 0x404, mask 0x202), flat ground only (normal.y >=
  cos 30 deg), the surface must allow it (`material_can_place_test`), not on another trap's sensor. Armed at once; `armed_life_time` 0:
  it stands for ever. Fired 8 s then gone; disarmed (use 5 s or a ranged hit) 8 s then gone.
  - Where the numbers come from (2026-11-07, A328/A324): both are the item's config, not constants in the code
    (`scripts/content-edit/throwables.tsv`, row `blackmarket_trap`: `deploy_m` 2 = `data/max_deploy_distance`, `slope_deg` 30 =
    `data/max_slope_angle`). The item loader stores `max_deploy_distance` at `[set+0x284]` (0x305A7F..0x305AA7) and
    cos(`max_slope_angle` x 1/180 x pi) at `[set+0x280]` (0x305AA0..0x305ADF: constants 0xA2D7E8 = 1/180, 0x9CC970 = pi, cos 0x39000).
    The placing path loads `[set+0x284]` as the ray length (0x306401) for `get_visible_place_transform` 0x306490, which casts
    with group 0x404 / mask 0x202 (0x3064B6), refuses a hit whose object is in group 0x200 (a trap's sensor: 0x306598..0x3065A0)
    and a hit whose normal y is under `[set+0x280]` (0x3065C3..0x3065D0), then the material tests (0x306618..0x306638).
- Amount per life = the pocket's count; the trap objects = the profile's whole stack; with all out the next placement
  **recycles the oldest**. A death or a respawn removes nothing.

## What it does
- Sensor: a cylinder radius 0.25 m, 0.2 m high; in play a body whose foot point is within **0.6 m** has set it off (565 of 566
  samples). Enemy, ally and placer can trigger it. Modifier 44 (`friendly_trap`) can prevent a
  same-team catch. [Rattle II](rattle.md#rattle-ii) skips the holder and Cascade recipients
  at any speed before victim selection, leaving the trap armed for the next eligible contact.
- Damage: `right_foot` and `left_foot`, `slash`, the config's `amount` each (0.6 to revision 49, 0.55 from 56) times the placer's `device_damage` modifier (0x304B1B), armour piercing 1 (armour does not hold). Both leg pools to 0: no
  sprint, no jump, about 8 s, speed -0.2 per leg. Pain + half of the amount per foot (the foot's slash route 0.5: +0.3 then, +0.275 now) and **both count** (0.40 left of 1.0 in 113 of 122 catches).
  No root: the victim keeps aim and fire. The kill is the placer's; an ally's death is his team kill.
- Humans (12+ matches): 85 % of catches are enemies, 11 % allies, 4 % the placer (median 3 s after placing); 9.4 enemy catches
  per armed trap-hour; 46 % of caught enemies die within 20 s.

## What a world holds
`booby_trap_core::serialize` 0x3052E0 in the world's game-objects section: a placed trap is 77 bytes (state 1/2/3, a u32, the
64-byte transform, a u32, the placing time in ms); `survarium::v026g::match_msgs::traps::find` reads them. The server simulates none
of this; the clients do.

## Nobody's traps (exe patch 605)

A trap is a pocket's in the game, and its owner the pocket's holder. A mission lays traps that nobody brought (the next
section).

"Nobody's" is one question: has the set's inventory a holder ([set+250h], +174h)? What the game asks the holder without a
look whether there is one, and hears for nobody's trap (PROVEN: every way in the exe from an item to its inventory's holder
was looked at; three more ask and never run for a trap that is in no pocket: the placing by hand, its preview 0x247AB0,
and an explosive trap's splash 0x30560C):

| Where | It asks | Nobody's |
|---|---|---|
| a body meets it, 0x304C62 | the cause of the hit | none: the kill has no killer |
| the same, 0x304CCA | their side, and does their modifier 44 spare it | whether the mission lets them pass |
| its hit, 0x304ADA | their modifier 11, the damage | the plain amount |
| after the hit, 0x304B78 | whose catch the statistics count | no one's |
| it is disarmed, 0x304FCF | does it go off then (modifier 46) | no, it is gone |
| a player is near, 0x2472C8 | their side, for the mark | no mark |

**The skills.** Rearm and Bear Trap are an owner's: nothing here. Trophy Trap stops at a trap without an owner, so
nothing goes into a pocket. Sapper and Strong Bones are the other's: as at any trap.

**The kill list.** A death without a killer is told as a suicide (0x237C83 puts the victim in the killer's place). A
kill by nobody's trap is marked in its event, and its row is the trap's picture and the victim's name
(`kill-feed-icons.md`).

## A mission's own traps (exe patch 605)

A mission's world has 24 bear traps that no player brought (`mission_rule::TRAPS`), laid or not. The match's options say
where each lies and which of the mission's sides it lets pass (`mission_rule::tables`); the match server lays one and
takes one away by the rule's commands (patch 600). The mission's sides are its own and not the match's two teams: a player
is of the players' side, a body of its character's (`mission_rule::State::lets_pass`). In any other match there is no such
set: the list of what a world saves, the objects' numbers and the bytes are as ever.

**The set.** One set of the dictionary's `base_trap` (68) with 24 traps, cooked as the first pocket of an inventory of
our own (`vostok/gun_cook.rs`, `start_pocket`), which has no holder.

The world's start waits for the cook with the game's own callbacks, 120 s at most: the game's loading sets no limit, and
the lobby keeps a silent player in a match that long. How long it took is in the log. A game that cannot make the set
gives the match up (`unplayed_match::give_up`): the world's start runs inside `on_match_ready` (through
`pvp_match_core::insert_into_project` 0x2D5860), and patch 120 closes the match at that function's end as the menu's
leave does (reason 2: 0xE0 to the match server, `31` to the lobby). The lobby says nothing of why. Not run in a game. A
recording played back has no lobby to return to, and stops the game as before.

**In the world.** The core's start (0x2D3820) binds every place's things (0x321820), then the map's (0x2D3B29). The set
is bound in between (`world.places_bound`, 0x2D3896), as a pocket's is (0x3067A0). The list of what a world saves has
no count and no names, so this place in it is the world's form: `srp_validate::world::WorldBeyond::own_traps`. A trap that is not
laid is one zero byte, one that lies 77. The game's client puts a pocket's set into the list of what is drawn too
(0x2479D0), for the preview of a trap about to be laid (0x247AB0), which asks for the holder in every frame. Nobody
lays these by hand, so only the traps are put there.

**Whom a trap lets pass.** He is left out of the sensor's contacts (`artefact.trap_contact` 0x307A02, `ignore`), before
`on_enter` takes the nearest of the new ones. What a sensor remembers is not in the world, so a man who was only spared
later, in `on_enter`, could shield a foe in one game and not in one that had just loaded the world. Ordinary matches have
no such fault, for no trap spares anybody there: the game spares the owner's side only with modifier 44, `friendly_trap`
(0x304D06..0x304D58), and nothing gives it. Should a skill or an item ever give it, the fault comes with it, and the
`ignore` at 0x307A02 has to cover owned traps too.

**Laying.** As `insert` 0x304E80 does for a player: into the core's tick list 6, state 1, the collision in, the lie,
the time; not the two words that name the player ([trap+190h] is read by an explosive trap's splash alone, 0x30560C). The
ground is a ray straight down through the point, with a placing's filter (0x3064B1), and 0x306030 makes the lie from its
normal and the point's heading. Taking away is 0x3055B0, what the game does to a pocket that is cleared. A trap's sensor is in the ray's way too: a place
on one is refused, as the game refuses it (0x306591..0x3065A0), and the trap lies nowhere with a line in the log.

**Who lies.** Each place of a trap in the mission's file is one of the 24, at the point that is drawn for the match
(`missions/tables.rs`). The match server lays them all as the match begins, behind its first men's entries (`game/mission.rs`), and lays one again whose
command a trusted world shows to have got lost. A mission with more places, or a trap at no point of its map, is refused
at the server's start.

**Why by commands.** A command is played by every game in the same tick and is sent again when a world shows that it got
lost, and a trap can later be taken away and laid again. Traps that lay from the first tick by the match's options alone
would need none of that at the start, and would be built if a game showed a trap appearing as the match begins.

**The end.** `game_world::unload` (0x1F8B40) is the one way out of a match. The traps leave the world with every
pocket's (`match_core.unload`), and the set is freed once the world is destroyed (`input_list.core_destroyed`, after
0x2D02A0), when nothing that named its traps is left.

## Human traps at a holder's place
**Catches** (the traps record of the counts above: 402 live matches of 12+ humans, every trap followed through the worlds' objects to
its fate; a fired trap's victim the body whose legs went to 0 beside it; kills by killer). A HOLD: one life's feet within 5 m for
30 s or more; KILLING: its holder killed 2 or more enemies during it (the bots' 2-kill cue); his WAY IN: his feet over the 30 s
before it. A trap of a known placer (541 of 987) is at a hold when the nearest killing hold of the placer's enemy within 40 m spans
to within 120 s of the placing; on his way in within 2 m of it.

| Traps at an enemy killing hold, 91 | n | caught the holder | another enemy | an ally | fired, victim not named |
|---|---|---|---|---|---|
| on his way in | 8 | 3 | 1 | 0 | 3 |
| within 10 m, not on his way in | 13 | 0 | 1 | 0 | 5 |
| elsewhere within 40 m | 70 | 0 | 25 | 6 | 14 |

- All 3 holder catches were of traps laid before his hold (on a way he then came in by); of the 3 laid on his way in after his
  hold had begun, 2 fired with the victim not named. Small n: with 3 kills a hold, 3 traps on his way in and no holder caught.
- The placers' own catches (11) were all away from killing holds.
- Script `private/pvb-343-check/fight-world/traps/record_holds_catches.py` (`record-holds-catches.txt`, `-k3.txt`).

**Where** (2026-11-08..12: 329 recorded human matches of 6+, 1,554 placed traps against every body's feet in the 5 s worlds; there
each trap is read once, when laid, so its fate is not known). With the same hold, 2+ deaths of the other team within 60 m for
killing (the worlds carry deaths, not killers): 633 traps lay within 40 m of an enemy killing hold, 83 of them on his way in, a
median 15.6 m from his place (P25 5.8, P75 22.1, P90 26.9); 49 of the 83 were down before his hold. Script
`private/pvb-343-check/fight-world/traps/human_traps_killing_holds.py` (`human-traps-killing-holds-k2-r60.txt`).
