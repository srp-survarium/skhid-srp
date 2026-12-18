# Faction Wars

Mode 21 is [Blackout](blackout.md) with one difference (the owner,
2026-12-17): "the only difference is that your teammates don't have markers
any longer (not in a map and not in game ui)". Everything else is Blackout's:
its battery objectives, timings and double points, and its Tab view, the Tab
list with both teams' names included. Opponents and teammates must be
distinguished by uniform. Both players and bots use the same two kits. The local wiki at
`/wiki/faction-wars?lang=en&level=1` shows the actual draw pool for each
level. [Equipment by matchup](faction-wars-kits.md) records the current
choices and supply priorities.

## The draw

The initial roster's rounded match level selects equipment level 1, 2 or 3.
A starter at level zero uses level 1. The server builds the draws from faction
uniforms, the Roulette pool and the provisions in
`scripts/content-edit/rooms.tsv`.

Each Faction Wars voting card picks a pair of factions with equal probability
and assigns them to teams at random. The emblems show team 0 on the left
and team 1 on the right. Public PvP and bot cards draw independently, even
when both offer the same map. Private rooms use the same rule. Voting,
changing the roster or retrying a start leaves the pair on that card intact.
The winning card determines the two factions and sides. The match server
chooses one of their draws at the roster's equipment level and keeps the
result for late joiners. Solo Player vs Bots has no ballot and draws both
factions at launch.

- Every two factions meet at every equipment level (the owner, 2026-12-17).
  The server refuses game data where a pairing has no draw.
- The `faction_wars/uniforms` rows in `scripts/content-edit/rooms.tsv` name
  one armour set per faction and level. The two backpack names are in Attack
  and Support order. Each pack must fit the back slot, belong to the same
  level and come from that faction or the neutral pool. Both roles share the
  remaining armour, its modifications and the faction markings. A set bonus
  applies only to a role that wears all the required pieces.
- At level 3 Pilgrim meets Zubr UM-4, Heavy Armor and Nomad. These four sets
  stay the same when the opponent changes.
- The [four faction colours](faction-wars-kits.md#uniform-colours) stay the same
  across roles, equipment levels, opponents and team order. The server reads
  `faction_wars/camouflages/<faction>` from `rooms.tsv` and checks that every
  faction has a different pattern that fits both vest and trousers at every
  level. Older archives without this table use each faction's first shop
  camouflage if available. Each team keeps its first-rank badge in the first
  decal slot on the vest and helmet wherever supported (#4203).
- No exoskeleton is a uniform of the mode (a suit that covers the legs too):
  Duty's and Freedom's are one model in two paints, and "at a distance they
  all look the same" (the owner, 2026-12-17).
- The two kits of a side carry different guns ("noone would want to have
  only ash-12 as a weapon choice"). Pistols are not primaries.
- A row `faction_wars/level_<n>/<a>_vs_<b>` of `rooms.tsv` gives the owner's
  own guns for two factions at a level, `gun=gun gun=gun`: Attack's two, then
  Support's, the first of each `<a>`'s. Any primary of the game, of any level
  and faction: the Fringe's SCAR-H against the AK-12, its P90 beside the
  Ash-12, the Remington 700 against the SV-98. It replaces the computed guns
  of that matchup. The server refuses a row that names no primary, and a
  matchup whose named guns cannot be carried.
- Without a row, each side gets one properly automatic gun: a rifle, a
  submachine gun or a machine gun of 600 rounds a minute and a magazine
  of 20.
- `faction_wars/counterparts` of `rooms.tsv` names the guns that are each
  other's match whatever the factions (`gun=gun`): AKM and SKS, SVD and SVU,
  G3SG/1 and SOCOM 16 ("it should always be socom vs g3"). A named pair comes
  before any other pairing. The server refuses a name that is no item.
- A faction carries its own guns. It takes a neutral one only as a named
  counterpart (the SOCOM 16 against the G3), or where its own would leave a
  side the same gun in both kits (the level 2 Scavengers' AK-74N).
- Otherwise both sides carry the same weapon class in a role where the
  factions share enough classes, else the first role does. Two classes come
  before one class in both roles. Attack takes rifles, machine guns,
  shotguns, submachine guns and sniper rifles in that order of preference.
  Among the plans left, the guns of the highest original grades come first,
  then the two factions' guns that play most alike: the same cartridge, then
  the nearest damage, rate of fire and magazine.
- Raise the uniform's pocket depth to three before skills, or two if the
  heavier load would exceed the carry limit. Keep a deeper pocket if the
  set already has one. Both roles have at least one artifact container.
  Pocket depth and extra containers come from the game's own modifications
  on a worn piece (1170 and 1171 for depth, 1040 and 1041 for containers).
  A weight adjustment on a shared piece carries over to the other role.
  A backpack keeps its own adjustments. First try −15% weight and +3 kg
  carry on compatible pieces. When this still leaves the kit overweight,
  retry with +5 kg (1125) on as few pieces as necessary. The two grades
  cannot stack on the same piece. Both kits must fit without personal skills.
- A kit a player without skills cannot carry is not issued: the plan after
  it is tried.
- Compare the two uniforms before skills. Exclude a draw if a
  uniform has any advantage without a disadvantage against another.
  Compare protection by body part and hit type, weight, carry limit,
  oxygen, pockets, pocket depth, ammunition bags, artifact containers,
  artifact search time, movement, stamina recovery and respawn time.
  This filter checks the measured attributes. Balance in actual play
  still needs review.
- Both teams use the same supply priorities per role. One type of medkit
  comes first, then as many other items as the kit can hold. The wiki uses
  the same match profiles with personal skills excluded.

## Match skills

Each issued kit receives full Athlete and Packrat for the duration of Faction
Wars. The server reads the top ranks from the skill tree, adding only what the
player lacks. These give +5 kg of carrying capacity and reduce the movement
penalty from weight by 15%. A complete set still grants its own bonus. The
account keeps its original skills after the match. Both teams and late joiners
receive the same minimum ranks.

## Bonuses

The owner, 2026-12-17, after playing the mode: "they felt slow, I think
everyone should get +3 speed on all armor that can get it and another
bonuses at random (but for everone the same)". Every issued armour piece is
fully modified (three modifications, "gold"):

- The kit's own needs come first, as before: its pocket depth, containers
  and weight relief.
- Then movement speed +3 % (1114, the kind's top strength) on every piece
  that takes it: the vest, the trousers and the boots. A piece that comes
  with movement speed built in cannot roll it and keeps its own. The
  rules name the modification in `faction_wars/armour_bonuses[]` of
  `scripts/content-edit/rooms.tsv`, modifications' ids.
- Then the piece's other free places are drawn from what it rolls, by drop
  weight, kind and strength as any roll. Never a pay bonus (silver,
  experience, reputation: this mode's pay counts no worn item), nor one that
  would leave the kit overloaded (an ammo bag's rounds).
- Each team shares the draw, including bots and late joiners. Each role
  keeps its own pack and the rolls that pack accepts. The two sides' pieces of one slot
  draw together, the same modification
  (kind and strength) while both take one; then each fills its places alone
  (a slot only one side wears, a kind only one piece rolls).
- Fixed per matchup, not per match (my pick: the simpler one the draw code
  supports). The generator is seeded by the level and the two factions, so
  a matchup's kits are the same in every match and the wiki shows them.
- After the balance filter (my pick): the filter judges the uniforms
  themselves before random bonuses.
- Guns retain their built-in bonuses. Each carries a scope, muzzle device
  and grip where supported (#4201). Factory optics stay mounted. The same
  seeded draw fits each remaining slot from the game's modules table in
  that order, checking compatibility with everything already on the gun.
  Scopes of 4× and above use Roulette's reduced weight. No magazine or
  other weapon form changes.

The wiki lists each kit's armour bonuses under its pieces, each
modification once with the number of pieces that carry it. In the match,
the item cards show them as on any rolled item.

The v101 archive has 18 draws, six at each level. The level 2 Scavengers
wear Pathfinder and have one rifle of their own, the L85A2, beside the
neutral AK-74N.

The match retains personal skills. It replaces gear and camouflage only in
the match profile. Account inventory, supply counts and presets stay
unchanged. Personal gear grants no reward bonuses in this mode.

Room creation, solo bot games and voting use the existing bot maps.
Bots retain Blackout awareness, play the battery objective, start on Attack
and can switch kits on respawn. Reserve supplies follow the issued kits.

## Interface and data

The countdown names the local faction. The kit tabs show only their
localized role names, Attack and Support (#4199). On Tab each team's
column of the Tab list is headed by its faction (the owner, 2026-12-17: "UI
should make it obvious which faction you are on though when you tab in a
match"; "icon for your team is your faction + name and icon for enemy team
above their names left bound is their faction name + icon"): the faction's
emblem, then its name, on one line from the column's left edge, on the line of
the team's name, which gives way to it (`FactionHeader`, `PlayerList.headColumns`).
The emblems are the game's own, the lobby's faction rank message's
(`flash/hud/bitmaps/FactionEmblem*.png`, its pixels as they are), the tallest
a row (30 of the hud's 1080 units) high; a name too long for its column is
set smaller until it fits. Our faction is the one our kits carry as their
name (`ProfileSelector.factionId`); the enemy's is the match's other one.
Without both factions (a match recorded before they were sent, a replay
without our kits) the teams' names stay. The rooms' cards tag the mode white
(`Modes.tsv`; the owner, 2026-12-17: "ffa uses yellow"). The first three matches have their own
introduction.

Teammates have no markers: the player icons movie shows none over their
heads, nor their names, also on Tab or Alt (Blackout shows a teammate's
marker, and his name on Tab); both maps omit teammates, squadmates and
carriers included, and wait for the local team before drawing other players.
The local position, spotted enemies and objective marks remain, as in
Blackout.

The options block uses tag 2. `{2, 1, 1}` selects Blackout and
`{2, 3, 2, team 0's faction, team 1's}` selects Faction Wars. Both initial
and late joiners receive the same pair in `static_info::MatchOptions::factions`
from `faction_wars::Teams`. Exe patch 65
gives them to the hud (`root.srp_faction_wars_teams`) right after
`force_interface_hidden`. A match recorded before they were sent has
`{2, 1, 2}`, which still reads as Faction Wars without them. The clients'
check (`srp-validate` `messages::options`) and the server's reader take
two different factions of 1 to 4 (`static_info::WAR_FACTIONS`). Both live
and replay readers reset their interface policy when they read a new
match. Replay profiles already contain the equipment. No new world records
or simulation rules are needed.

The edit list is generated by `scripts/mode-maps/make.py --faction-wars`
from the dictionary and Blackout configs after their edits. It copies 44
map and weather combinations to `faction_wars/`, using ids 724–767 from
`scripts/mode-maps/ids.tsv`. The map keeps battery rules and sets
`mode.srp_variant` to `faction_wars`. Server startup checks every band
when Faction Wars maps are present. A local pool can select only this
mode with `SRP_MATCH_MODES=21` once those maps are mounted.

## Verification

The local game data check covers all eligible draws in both directions.
The bot ballot check reads the same database. The native harness covers
live and replay option readers and Tab. Ruffle covers the room and vote
cards, labels and transitions to other modes. See the
[work log](../RUST-CLIENT-WORK.md) for what has actually run.
