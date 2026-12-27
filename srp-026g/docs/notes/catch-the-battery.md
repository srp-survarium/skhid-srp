# Catch the Artifact (mode 19)

Was Catch the Battery until revision 81; the sections below "Catch the Artifact" are still that
mode's spec where they speak of batteries, to be rewritten after the owner's first match.

The owner, 2026-12-03: "update catch the battery mode to catch the artifact, use artifact from
artifact hunt, same rules as with batteries, though spawns should be either arthunt spawns or some
other open spawns be careful, we used battery spawns for arthunt once and there were places were
artifact couldn't be picked up from. When art is picked up, the same visual effect is seen on
player but no slowdown is applied".

## Catch the Artifact: what changed (built 2026-12-03, not played)

- **The item** (the owner's): Artifact Hunt's artefact, its model, idle particle and carrier glow
  (`mode.catch_battery.item`, the artefact-hunt pack's paths, nothing copied). It is the rule's
  own, as in Artifact Hunt: it lies still at a place or is carried by a place
  (`catch_battery_rule::Artefact`); the gather cook's batteries are still made and registered
  (the registry stays as it was) and never come into the world.
- **Taking it** (my reading of "same rules"): Artifact Hunt's take, Use with the view entering its
  0.3 m sphere within 2.0 m and no level before it, no take time; one at a time.
- **The carrier** (the owner: the glow, no slowdown): Artifact Hunt's glow on his body (his own
  first-person twin for him), drawn by each game. *(picks)* He keeps his weapons and shoots, may
  sprint, has no +5 % regeneration; the Drop key lets it go over the ground under him; a carrier
  who is no longer alive drops it over the ground under him at the next step; a leaver's appears
  at another place (was: at his feet).
- **Places** (the owner's warning): `mode.catch_battery.spawners[] {position}` on every map: the
  44 maps of Artifact Hunt take its spawn points (the same level and weather, same frame), the five
  STALKER ports places 2.5 to 3.5 m from their Free for all points; never the battery search
  spawners. Each is proven by `scripts/mode-maps/pickup.py` in `make.py --catch-battery`: on the
  map (40 m of an FFA point), out of killing damage zones, lying on a surface, not embedded, a
  free stand (standing or crouched) whose eye reaches the sphere within 2 m with a clear line, 1.5
  m from every FFA spawn point. A failing Artifact Hunt point goes to the nearest passing place
  within 1 m, else it is left out (School v0.21: one, 7 places left); a map with none stops the
  build. 7 to 16 places a map.
- **Why the battery places failed for the artefact** (the proof over the 538 battery search
  spawners of the 14 ported maps, as artefact-hunt-maps@1/@2 placed the artefact): 50 fail, 25
  embedded in shelves, crates or walls a battery falls out of, 20 in killing anomaly zones a battery
  is carried out of (Vostok's, School's), 5 with no stand whose eye reaches them (London). A
  battery is a body that falls and rolls and has its own use shape; the artefact lies exactly at
  the point and needs the 2 m view.
- **The hud**: `root.catch_battery_update` has 18 numbers, the 14 below and then the carried
  count and up to three carriers' places (the carriers' dots, on both minimaps); the row's and
  minimaps' pictures are Artifact Hunt's orb and carrier ring; the take's prompt is Artifact Hunt's
  `show_artefact_offer("st_pickup_item")`.
- **The world**: the rule's bytes are new (`catch_battery_rule::wire`: per artefact its kind, a
  lying one's mm and clock, a carried one's place); srp-validate reads them, refuses a carrier past
  the match's places and any battery carried in this mode.
- **Names**: "FFA: Catch the Artifact" in the twelve languages; the mode icon drawn from the
  game's artefact (`scripts/kill-feed-icons/make_artefact_icon.py`, variant 1). Kept: the crate's,
  the patch's, `Pick::CatchTheBattery`'s and the configs' names, the site's URL id.
- **The glow on his bones** (the owner, 2026-12-07: the glow was at the carrier's feet, as Artifact
  Hunt's; artefact_hunt.md, "After the live report (2026-12-07)"): every emitter of
  `human_wood_shine` and its twin is body-shaped, and the patch played both with no skeleton
  (`play_at`, empty attachments), at his transform (+40Ch, his feet) and the camera's (+44Ch).
  Both are now played as the effects' presenter plays a glow on a player (play_effect 0x2AC290): at
  his transform on his hit model (+498h) and model (+F290h), and again when the place's player
  object changes. `ArtefactScene::play_at` and `transforms` are gone: a glow is played only on a
  `CarrierBody`. `check_catch_battery_026g.py` case 9b checks the play's attachments.

## Catch the Battery (until revision 81)

The owner, 2026-12-01: "let's implement catch the battery mode (catch the chicken in quake), who
holds the battery for 2 minutes wins"; "battery always seen on the map"; "maybe there should be
multiple batteries if there are many people".

A free-for-all around the battery modes' battery: whoever carries it is counted, everyone else
hunts him. The rules below marked *(pick)* are mine and open to the owner's word; the rest are his.

## Rules

- **Everyone for himself**, as Free for all (`ffa.md`): each player his own side, its spawns, its
  respawn wait and protection, its maps, voice for all, no team chat. *(pick: "who holds", one
  winner, and Quake's mode is a free-for-all.)*
- **The battery** is the battery modes' own: taken with Use (its 0.5 s take), carried in the hands
  in place of the gun, its carrier 5 % slower. The carrier does not shoot; he strikes with it
  (`battery-hit.md`). The Drop key drops it; his death or his leaving drops it where he was.
  Anyone takes a lying battery. *(pick: the battery as it is in its own modes, nothing new.)*
- **Held time:** each player's total over the match of the time he carried a battery, counted by
  the simulation's steps. It is kept through his deaths and drops; it never goes down. *(pick:
  a total, as Quake's score, not one unbroken hold.)*
- **The first to 3:00 held wins** (`seconds_to_win` 180 in the mode's configs): the match ends
  there, after the usual end delay.
- **The match's time** is Free for all's 15:00. *(pick)* When it runs out, whoever held the longest
  wins, with at least one step held; equal times share the win.
- **One artefact, always** (the owner, 2026-12-04: "there should always be 1 artifact in catch the
  artifact"). Until then one battery up to 6 players, two from 7, three from 13 (the owner, 2026-12-02).
  - The rule still counts by players (`players_per_battery` 6), capped by the configs' `victory_items_count` 1,
    so no second artefact is ever added; none is removed when players leave.
  - A player carries one battery at a time; his held time is one clock whichever he carries.
- **Where a battery appears:** at one of the map's battery spawns of its battery search mode
  (Protective device), as that mode puts its battery there (the owner, 2026-12-02: "if the map has
  spawns for batteries from battery search mode, those spawns should be used instead"); on a map
  without them (the STALKER ports), at one of its Free for all spawn points. Drawn by the match's
  seed among those with no living player and no lying battery within 20 m (any point when none is
  clear). The first at the countdown's end.
- **A battery nobody takes for 60 s** (fallen out of the level, out of reach) appears again at
  another point: none within 20 m of where it lay, when one is clear. The owner, 2026-12-02: "if
  the battery is not picked up by anyone in 1 minute it respawns at another location".
- **Always on the map:** every battery, lying or carried, is on the corner minimap and on the Tab
  list's map of every player, all match long.
  - A carried one is its carrier's dot, shown as a battery.
  - No marker over the carrier in the world through walls. *(pick: the owner's rule for Artifact
    Hunt's carrier, 2026-11-26: "which is wh and is not interesting gameplay".)*
- **The hud:** the match timer alone on top, as Free for all's (the owner, 2026-12-02: "there should
  be no count on top"); under it, where Artifact Hunt has its artefact and in its look, each lying
  battery with the time left before it appears at another point (the owner, 2026-12-02: "there is no
  timer like in arthunt showing that the battery will respawn in 1 minute"); a carried battery is not
  there. The held times are on the Tab list. At the start "FFA: Catch the Artifact. Hold the artifact for 3:00 to win"
  (the exe's welcome, every match); at the end victory to the winner, defeat to the others. *(pick)*
  In each account's first three matches of the mode the mode notice under the timer too, 10 s
  after play starts (from readiness for a late joiner): "FFA: Catch the Artifact / Find the
  artifact and hold it: the first to hold it for 3 minutes in total wins!" (the owner, 2026-12-04;
  `st_srp_hud_catch_artifact_start`, `mode_introductions.md`).
- **Tab list and results:** one ranking, as Free for all's, by held time, then kills, score, fewer
  deaths, roster place; each row shows its held time, m:ss, in the score column's place, on the Tab
  list and on the results screen (the owner, 2026-12-02: "no need for normal score, all sorting and
  all is done like this").
- **Score and pay:** a kill is Free for all's 10, a battery carrier's too (the game's carrier kill
  weighs nothing here); holding pays 5 for each 10 s held (60 for a whole win). Pay as
  Free for all's, the winner by held time. *(pick)*
- **A free-for-all's version, "FFA: Catch the Battery"** (the owner, 2026-12-02, after his first
  match: "it should be ffa: catch the battery", "make sure it is the same as other FFA modes", "it
  has more or less the same % other common ffa modes have"): dealt as the twists are (`ffa.md`,
  "Twists"), not a mode with cards of its own.
  - An open room's free-for-all card draws it by its share: 35 % since 2026-12-26 (the owner:
    "catch the arti also 35%"; every version's share: `ffa.md`, "Twists"), 20 % before.
  - Won, the card plays this mode's map of the card's level and weather (its config, mode 19, its
    rules, pay and results), found in the game data. A Free for All map without one never draws
    it.
  - Never twice in one vote, as no version is.
  - Station (Racket only) does not draw it. *(pick: a map played with a twist only did, Military
    Warehouses until it was retired, 2026-12-26: "only ffa: racket and other variants")*
  - A private room's of players alone is plain, as for the twists: it does not play this mode. With bots
    it is drawn as any version (since 2026-12-22: `ffa.md`, "With the server's bots"). Not in plain Play
    or clan matches.
- **Maps:** every Free for all map, on its Free for all project. Free for all's own configs and
  projects are not changed.
- **Late joiners, resyncs, replays:** everything above is in the world: the batteries, each
  place's held time, the count of batteries, the 60 s. The world's check reads it
  (`packet-validation.md`).
- **Release:** the exe, the match server, the content (configs, texts, the lobby and hud movies)
  together; a `next` row of `simulation_changes.tsv`.

## The server's bots against a holder who stays

Every map shows the holder's dot, so every bot knows where he is, and most people who win sit in one room with it. What the bots know
of him and do about it is one fact and its readers (`bots/know/marked.rs`):

- **He stays** once his dot was within 5 m of where he is for 10 s, or within 10 m for 20 s (he goes from corner to corner of a room),
  and until he is over 10 m from where that began. Each side reads him at every world, its bot alive or dead.
- **His floor** the map does not show. A side has him where the artefact lay when he took it, then where its bot saw or heard him, and
  from there on the floor at his dot nearest to that. A floor its bot looks at without seeing him for as long as it takes to notice a
  man is empty for 15 s.
- **A bot that goes for him** (`plays/at_stay.rs`, for Prowl) ends its walk on a floor that sees his place, of any storey, where its
  gun fights well. It comes there with its view on the place, watches for 6 s, and goes in with its view on the place, once for each
  floor he may be on. Where it sees him from that floor it fights him from there.
- **Seen about where the map shows him** he is noticed as soon as a man who moves, and the leaves' part of it is halved.
- **A grenade** may go at his place by the roll every camper's place has (`reflex/grenade.rs`).
- **How well the bots play** goes by the held time, not by kills: the best bot's over the best person's in the last five minutes
  (`bots/signals.rs`). While a person has held it longer than every bot since the match began, they never get easier.

A bot that holds it is come at in the same way.

## Where the server's bots take it from

A bot tests a take as the game does (`plays/grab.rs`): the view enters the artefact's sphere (0.3 m) within 2 m of the eye, and the walkers'
level is not met before it. The game's ray for that has the filter 24h/2, the walkers' geometry alone (`ragdoll.md`, "The level's queries").
Until revision 115 the bots asked the bullet mesh, which has more: on level 7 a person took an artefact on open ground that no bot was offered.

- **Its view** goes to the middle, as far down as a view goes. Where no floor gives the middle it goes to the upper, right or left part: a
  person on level 8 took it so from the edge of a platform with the artefact at its foot.
- **A stand that failed** waits until the others had their turn; after a second round the play fails and is set aside.
- **In a zone that is on all match** a bot fetches it at the price it pays for a battery there: a straight walk of 25 m at most in and out,
  with no stay, for the press is the take. By that the five places of levels 1 (two), 4, 5 and 6 are open to its kits. Closed stay the three
  with no straight walk to them (level 2's two and level 3's), as does School's ground where a person paid two thirds of his health.
- **When it is worked out.** The stands at the places are made while the map loads, before the bots enter. The price of a walk through a zone
  is each kit's own, four walks a poll: where the first place lies in a zone some bots set out up to a second late.

A test holds the list of the places no bot goes to (`tests/artefact_stands.rs`, on the real maps).

## Open picks for the owner

- The number of batteries by players (1-8 / 9-16 / 17+).
- A total of 2:00 held, or 2:00 in one hold.
- A marker in the world over a lying battery for everyone, or the map alone.
- Its share of the free-for-all cards (20, my numbers on his "more or less the same %"): answered
  2026-12-26, 35 %.

## The exe

A design, not code (2026-12-01). PROVEN = read in the 0.26g exe at the address given (original VAs,
image base 0x10000); LIKELY = inferred, the missing step named. Nothing here was run, under Unicorn
or in a game. The pure rules are to be a crate `catch-battery-rule` (as `artefact-hunt-rule`: one
function from a state and an event to the new state, total over the events); the patch a module
`catch_battery` of `client-patches/rust/patches` (rust_patches.md), the next free patch number.

### What is whose

| thing | owner | what the patch adds |
|---|---|---|
| waiting, the 20 s countdown, "in play", 15:00 | the native time rule (93) | nothing |
| spawns, protection, the last two points | the respawn rule (91) and patch 142 | patch 142 runs for every match of own sides, not only one with a kill target (below) |
| kills, deaths | the native kd rule (94) | nothing |
| the batteries as objects: take, carry, the 5 % slow, the strike (patch 143), Drop, the drop at a death or a leave, their physics and records | the native `victory_item_core` (class 86), unchanged | nothing |
| which batteries are in play, where one appears, the 60 s, each place's held time, the end | our rule (class 482), in the rules blob | everything |
| the batteries' statistics (found, put, stolen, progress) | the native event manager | kept off: there is no battery rule of type 1 (below) |
| the minimaps, the hud, the messages | the hud movie, told by the patch | the calls |

### The batteries: native objects, owned by our rule

**Who makes them** (PROVEN). Only the battery rules' cooks. The gather cook (class 88, static object
at 0x2261B9C, registered 0x2F23A9, client vtable 0x9FD844) asks, in its `translate_query` 0x2F24A0,
the map's project (class 40h) and `mode.parameters.victory_items_count` resources of class 56h (86)
at `gameplay/victory_items/default.options` (0x2F2600..0x2F26CE): one request each, the count a
config byte. Its results handler (slot 11, 0x2F2880, reached through 0x2F3C90 `jmp [vtable+2Ch]`)
creates the rule (slot 9: the client's 0x206310 allocates 170h, runs the core constructor 0x313970
and sets +168h to the game), reads the project's `server_objects.victory_item_spawners` into the
rule (+148h, 0x2F2900..0x2F29E9) and lets it choose as many (slot 20, 0x313B40, by the rule's LCG
+140h), takes each battery (result i+1 at query+40Ch+2E0h x i; the object is the resource less 60h;
battery+2ACh := the rule; pushed into the rule's items +110h..+114h, 0x2F2A0A..0x2F2AC3), then asks
the project's `victory_items_containers` (class 57h) and finishes in that callback 0x2F2F50
(containers into +130h, then the cook's size, `set_unmanaged_resource` 0xF0080 and
`finish_query_impl` 0xF0D00 with 3, 1, 0: 0x2F3082..0x2F30EE). The match then registers the
batteries (`set_game_world_core` 0x313F50: the core's registry +18B4Ch, from id 120, item+0Ch, +4,
+2C0h) and `on_match_ready` (slot 13, 0x314000) inserts battery i at chosen spawner i (vtable +9Ch).
Nothing else in the exe makes a battery: mode 3's rule (89) uses the same cook and items.

**Why the native gather rule (88) cannot simply be put in the mode's rules** (PROVEN):
- the config lookups have no end check (`binary_config_value::operator[]` 0xF6B10): a project
  without `victory_item_spawners` and `victory_items_containers` (Free for all's) reads garbage;
- with fewer spawners than batteries `select_spawners` 0x313B40 reads before the vector's end
  (0x313B8C..0x313B9D), and `on_match_ready` inserts at spawner i unchecked (0x314020..0x314037);
- the statistics start the battery event manager for any rule of type 1
  (`base_game_statistics_handler::start_match` 0x26D8D0, the loop 0x26D980..0x26D9AA), and the
  manager's `start_match` 0x334900 searches the containers for team 0's and team 1's with no bound
  (0x334920..0x33492E, 0x334960..0x33496E): a map without both crashes there;
- its serialize writes every battery with no user (the mask 0x313D30..0x313D53), and a battery's
  deserialize inserts a battery it reads that is not in the world (0x301709..0x301726): a battery
  not yet in play would appear in a late joiner's game.

So rule 88 would need a project of its own on every map (spawners, two containers kept out of
reach) and hooks on its match-ready, its serialize and the statistics: the spec's "Free for all's
own projects are not changed" rules it out, and it is no cheaper.

**The design: our rule is a native gather rule object with our vtable.**
- **The cook** (class 482, 1E2h): a static object as Research's and Artifact Hunt's (client_patch.md
  3.50: `{+0 vtable, +8 class, +10h -1, +14h thread id, +18h 8, +20h the game}`, `register_cook`
  0x102D10, at `game.query_base_resources` after patch 171's), its vtable a run-time copy of the
  client gather cook's 0x9FD844 with three slots ours:
  - slot 7 `translate_query` stays the native 0x2F24A0: it asks the project and
    `victory_items_count` batteries (the mode's configs say 3, the most a match plays);
  - slot 9 `create` (`ret 4`): as 0x206310, an allocation of 170h plus ours, the native constructor
    0x313970 (ESI the object, the argument the query's: it seeds +140h from the options' +577B0h,
    0x3139DD..0x3139E5), +168h the game; then +0 our rule vtable, +108h the TDM rule's interface
    0xA15DF8 (its only slot `ret 1Ch` 0x316540, where the gather's `resolve_links` 0x313EA0 reads
    the project's containers), +10Ch the type 7 (the base's type, written by 0x313900 at 0x31394F;
    the game's types: 0 respawn, 1 gather, 2 time, 3 kd, 4 tdm, 5 Research, 6 Artifact Hunt);
  - slot 10 `size`: ours;
  - slot 11 the results stays the game's (0x2F2880); at its two reads of the project our cook's are
    skipped and the query finished there ("The implementation" below). No project key is read.
  A config the cook cannot parse (`seconds_to_win` and the others, below) stops the game, as
  Artifact Hunt's. LIKELY class 482 is free (Artifact Hunt's scan, artefact_hunt.md); the run-time
  guard (`cooks[482] != 0`: not registered) as Research's.
- **The rule**: a run-time copy of the client gather rule vtable 0xA06AB4 (21 slots). Native, on the
  native layout: slot 7 `on_event` 0x266830 (event 2 alone: a container's, never sent), 8 and 9
  (`ret 8`), 10 0x313FD0 (each battery's `register_animations`), 12 (`ret 4`), 14 0x314070 (every
  battery out of the world; LIKELY at the match's end: the rules loop at 0x2D5827..0x2D582E), 17
  0x3140C0 (fills the hud state's battery list for the local team's spotted ones: no reader in mode
  19, below), 18 0x314230 (+15Ch stays -1: false; read by nothing in the client, modes_maps.md
  11), 19, 20. Ours:
  - slot 11 `set_game_world_core`: the native 0x313F50 (the registration, +158h the core), then the
    tick delegate at the end of the world's list 1 (core+18850h), as the time rule's 0x318050 and
    Artifact Hunt's;
  - slot 13 `on_match_ready`: 0x75AF0 (`ret 4`): no battery in the world before the start;
  - slots 15 and 16: serialize and deserialize ("Wire");
  - slot 20 `select_spawners`: nothing (no spawners).
- **What a battery asks of its rule** (PROVEN, every read of battery+2ACh): +158h the core (the take
  0x300B2E, the drop 0x300FE6, `set_spotted` 0x301C65), slot 7 with event 2 (only for a container,
  0x300B93, 0x30106B), +130h the containers (only for a container id other than FFh, 0x3014E1,
  0x3016AE). The native object has them all: the empty container vector, the core.
- **Nothing else finds it**: a rule of type 1 is looked for by the statistics (0x26D982) and the world
  icons (`update_player_icons` 0x23AA46) only (every `cmp dword [reg+10Ch],1` of the exe). So the
  event manager never starts (+A38h stays 0 from its reset 0x3348A0, called by
  `shared_statistics::clear` 0x2F4C20 between matches), the statistics section has no battery
  records (its serialize and deserialize test it: 0x334DD0, 0x2F5C0B), as Team Deathmatch's, and
  patch 92's hooks find no battery rule (`BatteryCarry::at_tick` returns None; its other sites are
  inside the manager's).
- **One guard** (PROVEN that it is needed): a take, a drop and a spot report to the statistics
  (`set_spotted` 0x301C92, the take 0x300CC7, the drop 0x301123: handler slot 3, 0x26DAA0 ->
  `shared_statistics::on_victory_item_event` 0x2F5570), which calls the manager's `on_event`
  0x334AC0 (0x2F55E1), and that reads +A38h unchecked (0x334AEE..0x334B00). A hook at 0x2F5570's
  entry (`56 8B 74 24 0C`, 5 bytes; EAX the statistics) leaves by its own `ret 0Ch` (0x2F55E8) when
  the statistics' +3198h (the manager's rule) is 0. No mode test: a native battery mode always has
  its rule then. It also keeps 0x2F5590's `m_team_victory_items[team]` (indexed by a free-for-all
  side) out of reach, though types 0 and 1 (a container's) never happen here.

### The match, step by step

The rule's tick (list 1, after the time rule's; then the players' list 2: Artifact Hunt's "The order
inside one step") reads the world and acts; nothing else of the patch changes the simulation.

- **Start**: the first tick with the time rule in play (state 3, core+18FE4h) and no battery in play
  puts `wanted` batteries in (below). A world loaded later has them in play already; a rollback to the
  countdown has none.
- **The carriers** (PROVEN): the battery's `initialize` (0x300B20, when the take is done) sets the
  user's `inventory+178h`: a lying battery's through its slot +BCh (the client's 0x246AE0) in
  `picked_up_by_player` (0x300D19), one from a container at 0x300B81; the drop clears it (0x300FE0);
  `can_use` refuses a player who carries one (0x30071D). During the take (the use's 0.5 s) the
  battery has no user yet but its usable object's users (+3Ch, emptied at 0x300CE3..0x300D01): the
  tick takes it for held then too, so it does not return from under the taker. A place carries at a tick when its player (core+18458h, as 0x31416E..0x314187) is
  alive (+33Ch), in the world (+33Fh) and `[[player+10Ch]+178h]` is set. Each such place's held time
  gains the tick's dt (the ms since the step before: atomic_tick's argument, 0x2D22D6..0x2D22E2),
  at most the target. Held time is a place's, never reset: kd's kills are kept at a leave and a
  return too (`entered`/`left` 0x3239F0/0x323A00 only set `online`).
- **Score**: each 10 s mark a place's held time crosses counts event 20 (put in, by ones) for the
  place and its kit (+115h), through the statistics as patches 80 and 92 count; the server weighs it
  5 in mode 19's static info. 12 marks to win: 60.
- **How many**: always one artefact (the owner, 2026-12-04: "there should always be 1 artifact in catch the artifact"; `victory_items_count` 1, so wanted = min(1, max(1, ceil(players / 6))) = 1 whatever the players). The rule still reads `players_per_battery` 6: wanted = min(the items, max(1, ceil(players / 6))), players
  the core's places in the match (+18FD8h, patch 142's count). While fewer are in play, one more is
  inserted a tick, never taken out.
- **Where**: the map's battery search spawners when its config lists them
  (`mode.catch_battery.spawners`, below), each 20 m round; else the respawn rule's team-2 points
  (+190h, count +19Ch, 38h each, the position +8h, the radius +34h: Free for all's, 20 m on every
  map), patch 142's own reads. The pool: points with nothing inside their radius of the living
  players and the lying batteries, a returning one where it lies (so it appears elsewhere); none
  clear, every point. The index: patch 142's integer mix of the options' seed, the time and the
  battery's number, modulo the pool. Placed with the battery's own `insert` (vtable +9Ch, 0x300900:
  `set_transform`, physics in, +2C8h 1, the last safe transform). Mode 3's tick inserts and
  re-inserts its batteries so in play (client_patch §4, 0x3148A0); live since release.
  - At a spawner, as the native spawner puts its battery (PROVEN, `load_spawner` 0x2F2230 read
    2026-12-02): its `spawned_item`'s rotation (`create_rotation` 0x725E0, x87 sin and cos, the
    engine's own: the native modes compute the same matrix at every game's load), then its
    position (`create_translation` 0x573C0, `multiply_affine` 0xEE700, the rotation first): the
    transform at the spawner's +18h, which mode 3's insert takes.
  - At a Free for all point: upright, the point's position 0.3 m up (a pick: to be judged by look).
  - The spawners are config, not world: every game reads the same config, so a world's bytes, the
    world check and patch 87 are as before (`Limits` has no points).
- **60 s** (`return_after_s` 60): each battery in play keeps the last tick it was carried or placed.
  Carried (battery+8, the user, set): now. Lying for 60 s: `remove` (vtable +A0h, 0x300690) and
  `insert` at a new point. That covers "fallen out of the level" (the battery itself goes back to
  its last safe transform below y = -128, 0x3011E1..0x301226) and out of reach.
- **The end** is derived, never stored: a place at the target, or the time rule's deadline (its +12Ch
  start + +138h match time). From then nothing is counted, added or moved. The winners: the places
  with the most held time, more than none; equal share. The server ends the match on a trusted world
  that shows it, as `rules::ffa_finished` does with kills, or at the time limit; the first terminal
  trusted world owns the results.
- **Drops** are the game's (PROVEN): Drop is `process_quick_slots` 0x2D8E73 -> `drop_carried_item`
  0x2FC810; a dead carrier's state leaves the carry (`carry::is_ready_to_be_deactivated` 0x338E90:
  its user not alive); a leaver is taken out with `base_player::remove(1)`, which
  calls his held object's slot 7 with 1 (0x2DA7ED..0x2DA7FD: the battery's `deactivate(drop)`
  0x300F40). LIKELY each lays it at his feet as in modes 2 and 3 (the leave's place not read).

### What a side of 4 to 23 or a map without containers meets in the battery's code

- **Statistics**: off as above. `on_player_killed` 0x2F4EB0 has no battery test (its events are kill
  kinds; it resets the manager only with a rule, 0x2F4E8A).
- **Spotting**: `set_spotted` ORs `(team != 0) + 1` into +1A4h: every free-for-all side is bit 2.
  The world icons over a lying battery are drawn only for the type-1 rule's batteries (0x23AA46,
  0x23AAB1..0x23AAD0): none here, so a spotted battery shows nothing in the world. The minimap's
  native battery objects are for modes 2 and 3 only (`update_minimap_objects` 0x2385D8..0x2385E0):
  none in mode 19.
- **Messages** (PROVEN 2026-12-02, after the first match; the line before it here was wrong): a take
  and a drop push a world event of type 1 (0x300B4A, 0x301004), its byte +0 the kind: 0 put into a
  container (0x30107E), 1 taken out of one (0x300BA2), 2 taken from the ground (0x300BD6), 3 dropped
  on the ground (0x3010AC); nothing makes a 4. update_ui's `on_world_event` 0x23B5F0 gives kinds 0, 1,
  2 and 4 to `on_victory_item_put_take` 0x237720 (the table 0x23B720; kind 3 shows nothing) as (take,
  container) (0, 1), (1, 1), (1, 0), (0, 0). That tells a player of another team than the event's
  player `st_on_enemy_theft_item` at a take out of a container (0x2377E1); the event player's team a
  feed line (`root.add_log_message`: action 3 a take, 5 a put-in; the battery's icon); and the taker
  himself, at **any** take, `st_bring_item_to_base` (0x237860..0x237875, 3 s). In a free-for-all
  without containers only kinds 2 and 3 happen: the taker sees the feed line of his own take and that
  message, nobody else anything. Patch 270 leaves the message out (`game_world_ui.bring_to_base`,
  "The implementation").
- **Kill feed, kills, the strike**: team equality only (ffa.md "Why two sides are the limit").
- **Minimap players**: `update_minimap_players` lists an enemy only while spotted (0x239505) and sets
  `is_carrying_item` from `inventory+178h` (0x239521).
- **Quests**: srp's (the statistics have no battery events).

### Always on the map

- **Lying batteries**: the patch tells the hud movie their positions (`pos_x` = x, `pos_y` = -z, as
  the native objects, 0x238B43..0x238BB9), and the movie draws them as its battery objects on the
  corner minimap and the Tab map, as it does `update_objects`' "artifact" entries. No native minimap
  code changes (the mode-2 branch would also send the bases).
- **A carried one**: its carrier's dot, listed for everyone. The site `minimap.enemy_spotted`
  (0x239505, patch 171's `on_enemy` order 2) gains a handler: a place whose player carries a battery,
  in this mode, is shown (`shown@0x23951B`). The dot's `is_carrying_item` is the native one; patch
  171 already tells `root.srp_show_carriers(false)` outside a hunt, so the mark is the battery's.
- **No marker over the carrier**: nothing added; his head icon is the game's (an enemy's only while
  spotted by the spot key, as in Free for all).

### The hud and the messages (the calls; the movie is content)

- `root.catch_battery_update(own, top, target, count, whole, x0, y0, left0, x1, y1, left1, x2, y2,
  left2)` (14 numbers, always; Invoke type 5 as Artifact Hunt's `artefact_hunt_update`). Told at
  `player_icons.update_start` when what it shows changed (each left as whole seconds, rounded up, as
  Artifact Hunt's #5) and every 60 frames, and again after `hud.initialize_match`; the movie counts
  the lefts down between by its own clock.

  | # | value | domain |
  |---|---|---|
  | 0 | the viewed place's held seconds (the hud state's first byte, the network client's player) | 0..#2; 0 a viewer with no place |
  | 1 | the most held seconds of any place | #0..#2 |
  | 2 | the target, s (`seconds_to_win`) | 1..3600 |
  | 3 | the lying batteries (in play, in the world, lying as the tick counts them: no user and no take in progress, `battery_now`), by number | 0..3 |
  | 4 | a return's whole length, ms (`return_after_s` x 1000) while the rule steps (in play, nobody at the target); else 0 | 0..3600000 |
  | 5 + 3i, 6 + 3i | lying battery i's x, -z | past #3: 0 |
  | 7 + 3i | ms until it returns at another point (`Rule::return_left` at the world's time, the last step's); 0 while #4 is 0 | 0..#4; past #3: 0 |

  Read only: the rule's state as the tick left it; nothing of the match, the rule's bytes or the
  world changes.
  - **A take in progress** (its 0.5 s) is no lying battery: the tick holds it (its clock is each
    step's), so until 2026-12-02 the hud, which then asked only for no user, showed it for those
    frames with a whole 1:00 (the owner's match: "when you pick up the battery for a few frames you
    see 1:00"). Its circle and its minimap mark go at the take's start.
  - **A drop** (the Drop key, a death, a leave): the rule's tick (the world's list 1) counts the
    battery held at the drop's step, before the players' list drops it, so its clock is that step's
    and the first frame that lists it shows 1:00 (a step's 50 ms at most gone, rounded up); a leave
    between steps the same, from the step before. (By the step order of "The match, step by
    step"; not seen in a game.)
- `root.catch_battery_held(s0 .. s19)` (uints): each place's held seconds, for the Tab list's ranking
  and its rows.
- Free for all's `set_ffa_progress` is told only in a match with a kill target (below); FfaProgress
  already hides the team bars.
- Welcome at `game_world_ui.welcome` (0x23B36A), by the one start line of srp's modes
  (`mode_welcome.rs`, `Welcome::CatchTheArtifact`): `st_start_match_welcome_message_19`, its number
  the target as m:ss. End at
  `player_icons.update_start`, once, as patch 142's `step`: `st_finish_match_mode_19_winner_message`
  to a viewed winner, `..._loser_message` to the others.
- Mode 19 goes every "else" way of the exe's mode compares (ffa.md "The mode number 8").

### Free for all's part (patch 142)

Its state is a free-for-all's only with SRPX tag 3, the kill target (`kills_to_win_in`), and its
selection runs only in that state (`on_select`): a team of 4 + place with the native selection
would index past the point groups (0x3171DC). So the mode needs patch 142 for any match of own
sides: a new SRPX entry `{10, 1, 1}` (this mode; free on main at writing) puts it in a free-for-all
state without a goal. The spawns, the spawn history (`respawn.save`/`load`), the voice for all
(patch 66, `free_for_all::running`) follow the state; the kill freeze (`kd_stats.event`), the
progress and Free for all's messages only the goal. srp-validate's options check: tag 10 is a mode
entry of own sides, as 3 is.

### Wire

The rules blob: the time rule (13 bytes), the respawn rule with the 40-byte spawn history (as Free
for all's), **the rule**, the kd stats, the blackboard. The statistics: no battery records. The
rule's bytes, little-endian, one definition in the crate for the game's serialize and srp-validate:

| size | field | domain |
|---|---|---|
| u8 | `m_batteries`: in play | 0 before the start, then 1 to the items (the map's `victory_items_count`) |
| u32 x `m_batteries` | `m_touched[i]`: the last step battery i was carried or placed | a time, at most the world's |
| u32 x 20 | `m_held[place]`: held ms | at most `seconds_to_win` x 1000 |
| u16 | `items_mask`: bit i, battery i lies (in play, no user, in the world) | no bit at or past `m_batteries` |
| | each masked battery's `victory_item_core::serialize` (0x301470) | srp-validate's `read_battery`, its container FFh |
| u16 | `m_size`: the rule's bytes before it (the records' length is the game's) | the rule starts there |

- Read back: our deserialize reads the same, then each masked battery's deserialize (vtable +5Ch,
  as 0x313E46..0x313E55: inserted if it was not), then takes out of the world any battery at or past
  `m_batteries` that is in it (+2C8h, `remove`): a rollback to before an addition. A battery in play
  and not masked is carried; the player's state restores that (its inventory names the battery's
  registry id, 0x2FE3A6..0x2FE3F3; the battery's deserialize takes a carried one out of the world,
  0x3016EF..0x301700), whichever section loads first.
- srp-validate: `ModeRule::CatchTheBattery`, mode 19, named by the rule's type 7 in patch 87's
  `world_context` (as 5 and 6); the batteries' registry ids 120.. (its `Registry`, with the map's
  count for mode 19); and the one cross-check the format allows: a battery in play is either masked
  or exactly one player's carried battery, one not in play neither.
- Late joiners, resyncs and replays need nothing more: everything the tick reads is the world's.

### Trade-offs

- **Batteries added in mid-match** cost nothing over a count fixed at the start: before the start
  none is in play either, so the reconcile at a load and the one insertion path are needed anyway;
  the addition is the tick's `while in play < wanted`.
- **The battery search spawners in the config** against reading them from the map's Protective
  device project at run time: the mode loads Free for all's project, which has none; a second
  project query is a second cook. The config's copy is made from the game files by the script.
  Free for all's points stay for a map without them.
- **A marker over a lying battery in the world, for everyone**: one hook more (the icons' rule search
  0x23AA46 takes type 7 too) and bit 2 set in each lying battery's mask (the native icon is drawn for
  a battery the viewer's side spotted). The map alone costs nothing.
- **2:00 in one hold** against a total: a second array (the current run, reset at a drop) and, at the
  time limit, the longest run as the winner's measure; about as cheap.
- **The native gather rule (88) as the batteries' owner** against our own: see above; dearer and it
  needs projects of the mode's own.

### The implementation (patch 270)

- **482 serves mode 20 too** (Arms Race, patch 279, `arms-race.md`, "The rule in the world"): its
  create, set_core, serialize and deserialize hand a match whose options carry the ladder entry 11
  (decided once at the options' read, `arms_race::Rule482`) to `arms_race.rs`; a mode-19 match is
  played as before (`check_catch_battery_026g.py` unchanged, 42/42 on the build with patch 279).

Built on 2026-12-01: the arena links and an exe builds with it (`link_026g.py`, `patch_026g.py`);
`cargo check` of the client crate, the rule's crate and srp-validate. No check of any kind was run
(no Unicorn, no `cargo test`), and nothing in a game.

- **Built:** the crate `catch-battery-rule` (params, the step, the point's draw, the wire with
  `Rule::read_back`); srp-validate's options entry `{10, 1, 1}` and `ModeRule::CatchTheBattery`;
  patch 142 for a match of own sides without a kill target (`Goal::Holding`: spawns, history, voice);
  patch 270 (`client-patches/rust/patches/src/catch_battery.rs`, `vostok/catch_battery.rs`): the
  cook, the rule's slots, the tick, the score events, the statistics' guard, the carrier's dot,
  `catch_battery_update` / `catch_battery_held`, the start and end messages; mode 19 in patch 87's
  world check; the `next` row of `simulation_changes.tsv` (the pending one, extended).
- **Otherwise than above:**
  - the cook's results are the game's own (0x2F2880), not ours: our create (slot 9, as 0x206310)
    and size (10) are called by them, and two lohooks act for our cook alone (its address in the
    function's frame, `[ebp-40h]`): `gather_cook.spawners` at 0x2F2900 leaves for 0x2F29EB (no
    project spawners read), our rule's slot 20 (`select_spawners`) does nothing, the batteries are
    taken and pushed by the native loop (0x2F2A0A..0x2F2AC3), and `gather_cook.containers` at
    0x2F2AD9 (past two moves of absolute addresses at 0x2F2AC9 and the allocation name's call, which
    a span may not hold) finishes the query as 0x2F2F50 does (a reference on the rule,
    `set_unmanaged_resource` 0xF0080 with the image's allocator 0x21E76C8 and our size,
    `finish_query_impl` 0xF0D00 with 3, 1, 0) and leaves for 0x2F2D93 (the project's reference let
    go, `lea esp,[ebp-0A0h]`, the epilogue). So the cook writes no results handler of its own and
    reads no project key;
  - the rule's slots 11, 13, 15, 16 and 20 are ours, 18 the native (false); slot 13 does nothing;
  - the rule's bytes end with `m_size` (u16), as Artifact Hunt's end with theirs: the records'
    length is the game's, so the writer's count is read before and after them
    (`[[writer+14h]+0Ch]`, w<u8> 0x1F3E7B);
  - srp-validate reads the rule with `Context::catch_the_battery`, the map's goal and batteries, as
    the game's own reader (slot 16) does: the server gives the mode config's
    (`MapMode::catch_battery`), the game its rule's (`catch_battery::limits`, patch 87); a held time
    past the goal is refused there, not left to `Holding::plausible`; a place's held time is also
    bounded by how long play has lasted (the timelimit's start to the world's time). (2026-12-02,
    after the clean-room review: until then the goal was the server's alone, so a world with a held
    time between the goal and the time played passed both checks and crashed every game that loaded
    it.)
  - a battery being taken (its usable users, +3Ch) is held for the 60 s return, as above;
  - a battery is put at a battery search spawner as that mode's own (2026-12-02, above); at a Free
    for all point upright, 0.3 m over it, the point's facing not used;
  - the tick's dt is the ms since the step before (PROVEN: atomic_tick's argument, 0x2D22D6..
    0x2D22E2, given on to every delegate, 0x2D1E54..0x2D1E5C);
  - the hud's update is always fourteen numbers (the count says how many batteries follow; ten
    until 2026-12-02, when each battery's return and the return's whole length came in), the held
    times twenty uints, a place's whole seconds;
  - the minimap's handler is order 4 at `minimap.enemy_spotted`, after Freeze Tag's 3; the hud's
    order 7 at `player_icons.update_start`, 5 at `hud.initialize_match` (the welcome is `mode_welcome`'s); Artifact
    Hunt's registration took order 0 at `game.query_base_resources`, ours 1.
  - no "Bring the battery to your base!" (2026-12-02, the owner's first match: "ther should not be
    bring the battery to your base message"): a lohook at 0x237866 (`game_world_ui.bring_to_base`,
    the first push of that message's `show_parametrized_message`, inside `on_victory_item_put_take`)
    leaves past the call (0x23787A, the stack as at the site) while our rule plays the match
    (`playing`, as the minimap's handler); the feed line after it stays. Every other mode goes on
    to the call. No message in its place (the owner's call).
- **What the native battery code tells players in mode 19** (read 2026-12-02; besides the message
  above, nothing changed):
  - a take from the ground: the taker's own feed line (action 3, "took the battery", the battery's
    icon); the others nothing (`on_victory_item_put_take`'s team test). Left: true in this mode.
  - a container's take or put-in (kinds 1, 0): never (a battery's container, +1A8h, is set by a
    container alone), so neither `st_on_enemy_theft_item`, the put-in feed line, nor the event
    manager's delivery scores (events 6, 17, 18, 20 by it, 24, 26; it never starts).
  - a drop (the Drop key, a death, a leave: kind 3): nothing shown (0x23B720's entry 3).
  - `st_on_spawn_victory_item` ("The battery is charged! Deliver it to your base."): only
    `match_time_vi_spawn_rule`'s (mode 3), its slot 21 0x2677F0, called by its tick at 0x31498F after
    an insert; our rule is the gather rule's 21 slots and puts batteries with the battery's insert:
    never.
  - bases, a base lit while carrying, the battery spawns on the minimap: `update_minimap_objects`
    modes 2 and 3 only (0x2385D8..0x2385E0); world icons over batteries: the type-1 rule's only.
  - sounds: no announcer or voice line for batteries in the exe (no such sound name),
    `set_parameterized_message` plays none; the battery's own sounds as in every mode. Left.
  - score: a carrier's killer counts event 10, "carrier kill" (`generate_killed_event`
    0x2DA1BD..0x2DA1DA: the victim's carried item, its slot +94h 0x246380 returns itself;
    `on_player_killed` 0x2F4EB0), which the server weighs 5 in the battery modes; mode 19 weighs
    it 0 (`CATCH_BATTERY_WEIGHTS`, since 2026-12-02; until then a carrier's kill scored 15), so a
    carrier's kill is "Score and pay"'s 10.
  - the statistics' take, drop and spot events: not counted (the guard above).
- **The Unicorn check** (`check_catch_battery_026g.py`, the `catch-battery-native` row, 2026-12-02):
  each slot of ours reached through its native call site (slots 9 and 20 from the gather cook's
  results 0x2F2880, 10 from its finish 0x2F308B, 11, 13, 15 and 16 from the core's and the snapshot's
  rules loops), the registration, the two results sites, the tick (placing at the config's spawners,
  holding, the score events, the 60 s returns), the hud's update, a rollback's read-back, and the
  statistics', minimap's, take message's and welcome sites; the batteries are made-up objects whose
  four methods the check answers. The game's own gather cook at the two sites, the statistics with a
  battery rule and the sites after the match's scene is left run as in the original.
- **What only the first local match shows:** the cook's query finished from the results (the
  loading screen ends, the rule exists, three batteries in its items); a battery appearing at the
  countdown's end at a Free for all point and settling on the floor; the take, carry, strike, Drop
  and the drops at a death and a leave with no statistics event; the held time and the score on the
  Tab list; the returns after 60 s; the batteries' count growing with players; the carrier's dot
  for everyone and the lying batteries on both maps; the start and end messages, and no "bring the
  battery to your base" at a take (built 2026-12-02, not yet played); a late joiner's and
  a resync's world (the trailer, the reconcile); patch 87 taking the worlds.

### Not proven

- A world loaded with fewer batteries in play than the loading game has, while one of its players
  carries one of the extra batteries: slot 16 takes out of the world only batteries that are in it;
  whether the player's own load clears that battery's user and his `inventory+178h` first is not
  read.
- What the take does when its battery is moved under it: no longer reached (a battery being taken
  is held for the return), but not traced.

- Class 482 free against the 32 cook registrations no scan decoded (the run-time guard covers it).
- The results handler's finish: under Unicorn our site gives `set_unmanaged_resource` 0xF0080 and
  `finish_query_impl` 0xF0D00 what the game's own finish (0x2F3082..0x2F30F3) gives them for the same
  rule and query (both intercepted, not run); that the containers' query's +20h, which the game's
  callback finishes, is the cook's query, the results' +20h our site finishes, is not proven.
- Who calls the rule's +108h interface (`resolve_links`); with TDM's it reads nothing.
- The tick's dt in ms; a leaver's battery at his feet; a battery inserted 0.3 m over a respawn point
  settling on the floor in every game alike (mode 3's mid-match inserts are live); its use box on a
  one-sided floor (client_patch.md 3.23's below-the-feet pickup applies).
- The hud movie's look of `is_carrying_item` in game type 19; the feed lines of one's own takes.
- Everything in a game.

## Names

"FFA: Catch the Battery" (the owner, 2026-12-02: "it should be ffa: catch the battery"): each
language's free-for-all prefix, the one its other versions have ("FFA: ", the Croatian "Svatko za
sebe: "), then the name. The same in the room card's `st_srp_mode_catch_the_battery`, the loading
screen's `st_mode_19_name` and the site's words (`servers/web-server/words`). The names after the
prefix, with each language's own word for the battery as its texts have it
(`st_bring_item_to_base`), are mine:

| language | name | the battery |
| --- | --- | --- |
| English | FFA: Catch the Battery | battery |
| Russian | FFA: Поймай батарею | батарея |
| Ukrainian | FFA: Злови батарею | батарея |
| Belarusian | FFA: Злаві батарэю | батарэя |
| German | FFA: Fang die Batterie | Batterie |
| Polish | FFA: Złap baterię | bateria |
| Czech | FFA: Chyť baterii | baterie |
| Croatian | Svatko za sebe: Uhvati bateriju | baterija |
| Serbian | FFA: Uhvati bateriju | baterija |
| Hungarian | FFA: Kapd el az akkumulátort | akkumulátor |
| Finnish | FFA: Nappaa akku | akku |
| Portuguese (Brazil) | FFA: Pegue a bateria | bateria |

The other texts, in all twelve: `st_mode_19_description` (the loading screen; "Every soldier fights
for himself." first, as Free for all's), the exe's welcome `st_start_match_welcome_message_19` ("FFA:
Catch the Artifact. Hold the artifact for %1$s to win", `%1$s` the target as m:ss; the name first, as
Free for all's "Free for all. First to %1$s kills wins"), and the game's end messages by mode,
`st_finish_match_mode_19_winner_message` ("Victory! You held a battery the longest") and
`_loser_message` ("Defeat. Someone held a battery longer than you").

## srp

Built (server, lobby, hud, site, content) against "The exe"; compiled and the movies built, nothing run
or played:

- **The mode:** `maps::RuleMode::CatchTheBattery` (19) and `GameMode::CatchTheBattery`, lobby number 19
  (`LobbyMode::Plain`, `st_srp_mode_catch_the_battery`). A config of it needs the rule's parameters
  (`catch_battery::params_of_mode` into the crate's `Params`, `MapMode::catch_battery`) and team-2
  respawn points; its rule classes are `catch_battery::RULE_CLASSES` (93, 91, 482, 94).
- **Each for himself, one question:** `maps::Sides` (`RuleMode::sides`, `GameMode::sides`: `Teams` or
  `Own`). Free for all and Catch the Battery answer `Own`; every place that asked "is this a free-for-all"
  for sides asks it: the match server's sides and squads (`registry::own_side`), radio
  (`RadioChannel::of`), the start's sides (`game/start.rs`), late joins' balance (`late_join.rs`), the
  bots' sides (`bots::view::Sides`), the lobby's seating and squads (`rooms.rs`), its `play::Side` (chat,
  late joins), plain Play's draw (never a mode of `Own`), the options' team check
  (`static_info::check_team`), the snapshot's standing (none), a recording's capture team
  (`sur_convert`), the site's live table (players in all), the results (below).
- **The options:** the SRPX entry `{10, 1, 1}` (`static_info::SRPX_CATCH_BATTERY`,
  `SrpBlock::CatchTheBattery`), written and read back.
- **The rule's state:** the crate `catch-battery-rule`'s `Rule`, the one definition.
  `catch_battery::read_back(middle)` reads it from the end of the rules section's bytes before the kd
  stats (`Rule::read_back`, its `m_size` trailer), with the widest limits a config can give (the world
  check holds a world to its map's), and gives Free for all's spawn history before it
  (`snapshot::Rules::free_for_all` in mode 19 too) and where the respawn points end;
  `snapshot::Rules::catch_the_battery` holds the rule.
- **The end:** a trusted snapshot whose rule `reached` the map's goal ends the match after the end
  delay (`game.rs`, `observe`); its first terminal world owns the results, as a free-for-all's. A rule is
  plausible when it has no more batteries in play than the map, and no place held longer than play
  lasted or than the goal (`catch_battery::plausible`).
- **Score and pay:** event 20 weighs 5 in mode 19 (`static_info::CATCH_BATTERY_WEIGHTS`,
  `CATCH_BATTERY_MARK`: a mark of 10 s held, 60 for a whole win), event 10 (the game's carrier kill)
  0 (a carrier's kill is a kill, 10); its pay is held to a whole win's marks a place, 12
  (`catch_battery::marks`, `reward_caps::Objectives::CatchBattery`, `catch_battery_cap`); the history
  counts no batteries for it.
- **Results:** each result row carries its held time (`PlayerResult::held`, the match server's and the
  lobby's, the crate's `HeldMs`). The winners are the longest held time, a step at least, ties sharing
  (`catch_battery::top_held`, `rewards::Winners::LongestHeld`); pay is Free for all's with
  them (`Winners::solo`). The ranking (`catch_battery::SoloRank`: held time, kills, score, fewer deaths,
  place) orders the results screen's columns (`rewards::solo_columns`, Free for all's the same with no
  held time) and the history's places; the screen's win is the player's own settlement
  (`solo_screen`). The history's `Winner::MostKills` is `Winner::Solo` (kept as `most_kills`).
  - The match server's "winner None" and "standing None" (its end log, the settle log) are the
    match's team winner and teams' standing, which a mode of each for himself has none of, as Free
    for all's: the winners are judged by the lobby from each row's held time (`Judged::of`,
    `Winners::LongestHeld`; `won` for the screen, pay and quests), not from that field.
  - The results screen's score column is the held time, m:ss (the owner, 2026-12-02, of the Tab
    list's: "no need for normal score, all sorting and all is done like this"): the `97` row's score
    is the whole seconds held, once the rows are ranked (`rewards::Shared::match_stats`); the lobby movie,
    in game mode 19, ranks the rows as one list by it, then the server's order (`PlayerList.held`,
    `heldStanding`), and writes it m:ss (`PlayerListRenderer`), with no teams' names or score, as
    Free for all's. Only the screen reads those rows: pay, quests, the history, the site's
    match lists and the best player's title take the real score from the result's lines. The history
    and the site show each player's real score for these matches, and keep no held time.
- **Where it is played** (since 2026-12-02, "FFA: Catch the Battery"; until then a mode of its own
  with cards of its own in every pool): an open room's free-for-all card draws it as it draws a
  twist, by `twist::SHARES` (`Pick::CatchTheBattery`), the lobby's FFA-only room's cards too.
  - What a card plays is `twist::Played`, as before: a card that draws it is
    `Played::catch_the_battery(map)`, the plain play of this mode's map of the card's level and
    weather (`twist::catch_the_battery_map`: `maps::find` in the game data, mode 19), `None` where
    there is none, so the card never draws it (`twist::choices`). No new state: the match is mode
    19's map played as it is, its rules, pay and results unchanged; a twist stays a free-for-all
    map's alone (`Played::twisted`).
  - No two free-for-all cards of a vote the same: what a card plays is a `twist::Version` (plain, a
    twist of any variation or band, Catch the Battery), each once a vote (`twist::deal`).
  - `srp_twists_only`: `true` (Military Warehouses, retired since 2026-12-26) allows it with the twists, a twist's name
    (Station's `"racket"`) does not (`OpenPlay::allows`). No name selects it alone.
  - The pool the movie is sent (`S1;M`) lists the Catch the Battery map of each of its free-for-alls
    as an entry only shown (`offered` 0: the lobby's `shown_entries`), so a card, a room's banner
    and the matches list name and draw it; no create window lists it.
  - No default pool holds its maps (`DEFAULT_MODES` leaves 19 out). `SRP_MATCH_MODES` may still
    name 19: its maps are then that pool's as a mode of their own (a private room's cards too), a
    local test's way to play it at will. A live server never names it.
  - Not in plain Play or clan matches, nor in a private room of players alone (its free-for-all is
    plain, as for the twists). With bots since 2026-12-22 (`ffa.md`, "With the server's bots").
  - The site: a version under Free for all on the wiki's modes page (`catch-the-battery`, its share
    and its rules) and on the boards (counted as Free for all, its version under it).
- **Maps:** `scripts/mode-maps/make.py --catch-battery` writes `catch-the-battery-maps-1.json`, the last
  row of `release/content.tsv`: the 49 Free for All configs copied under `game_modes/catch_battery/`,
  mode 19, ui.icon 11, `st_mode_19_*`, the rule's parameters `CTB_PARAMETERS` (`victory_items_count` 1,
  `seconds_to_win` 180, `players_per_battery` 6, `return_after_s` 60) in place of `kills_to_win`, rules
  `CTB_RULES` (93, 91, 482, 94), no `srp_twists_only` (Station and Military Warehouses play it too), on
  the map's Free for All project unchanged; maps_dict 600-648 (`ids.tsv`), in no default pool (above).
  Applied once over the players' files of revision 79: no unexpected difference.
  - **Where its batteries appear** (2026-12-02): 44 of the 49, each level and weather whose
    Protective device (mode 2; Blackout's copy left out) project has battery spawners, also get
    `mode.catch_battery.spawners[] {position, rotation}` (vectors), each spawner's `spawned_item` read
    from that project in the game files (`battery_spawners`; the same level's frame, checked), in its
    order: 22 to 51 a map. The five STALKER ports have no battery mode and none. The domain
    (`catch_battery_rule::Spawners::parse`, the exe's cook and the server's `spawners_of_mode`
    alike; a config outside it stops the game and is refused by the server's data): 1 to 64
    spawners, each coordinate within 100 km, each angle within a whole turn (the data's are within
    3.142). `content_edit.py`'s `add_value` takes `"vectors": true` for the list of tables.
- **The hud movie:** `root.catch_battery_update(own, top, target, count, whole, x0, y0, left0, ...)`,
  parsed once (`CatchBatteryState`, the time it came with it; a call outside its domains is
  refused): the top bar is the match timer alone (`FfaProgress`, as Free for all's; the update's own,
  top and target are parsed and not drawn); the lying batteries on the corner minimap and the Tab map
  as the battery modes' own objects ("artifact", `Minimap.setCatchBattery`).
  - Under the timer, in Artifact Hunt's row's place (`ArtefactHuntRow.TOP`, the row following the
    indicator as Research's and Artifact Hunt's: `HUD.topRow`, `followTopRow`), each lying battery
    (`CatchBatteryRow`), side by side at Research's units' spacing: Artifact Hunt's circle
    (`ArtefactHuntLook.drawPip`, shared with its row: grey, the ring in the artefact's light as far
    round as the return's time left of #4), in it the website's battery marker (`CatchBatteryIcon`,
    `make_battery_icon.py --hud-marker`: the kill feed's battery, no burst, black silhouette and white
    faces; the owner, 2026-12-02, of the minimaps' `ArtifactArrow` there: "should be the same one on
    the website", "and should be centered"), 22 x 18 centred on the circle by its drawn bounds (all
    within 12.2 of the centre, the circle's radius 14), the time left under it, m:ss (`ResearchUnits.timeText`, the caption's font). Counted down every frame
    from the last update (`CatchBatteryState.leftAt`). While #4 is 0 (before play, once decided)
    the circles stay, without ring or time.
  - A carried battery is not in the row: Artifact Hunt's carried artefact is its carrier's team's
    colour, and the viewer's own carry larger with "You carry the artifact"; without teams the
    colour means nothing, and the own carry would need a text of its own and the carry in the
    update. The minimaps show every carrier.
  - The respawn and pre-match countdowns go under the row as in Artifact Hunt's
    (`ResearchCountdownLayout`); with no battery lying, under the timer.
  `root.catch_battery_held(s0..s19)`: the Tab list one ranking as Free for all's, held time first
  (`PlayerList.held`, `byStanding`), each row's held time, m:ss, in the score
  column instead of the score (`PlayerListRenderer`). In game type 19 every carrier's dot (`is_carrying_item`) is the
  carrier's (`player_carry`), whatever his side; the chat has no team tab. The start line and the end
  messages are the exe's (the dictionary's keys above), not the movie's.
- **The lobby movie:** `GameMode.CATCH_THE_BATTERY`, the create window's last mode (listed only when
  the pool offers its maps, a test's), its card name and
  colour (lime), and its loading-screen icon, `SrvGameModeIcons` frame 12 (`GameModeIconCatchTheBattery`:
  the kill feed's battery drawing, the game's battery mesh in three-quarter view, in the battery's own
  texture with the other mode icons' navy outline, `scripts/kill-feed-icons/make_battery_icon.py
  --mode-icon`; the owner, 2026-12-02, of a first drawn battery with a bolt: "has nothing to do with
  game batteries"); the wiki's `modes/12.webp` from it.
- **The site:** its name, its version plaque under Free for all on the wiki's modes page
  (`catch-the-battery`), the boards (under Free for all), in its twelve languages.

Not done, or waits:

- The results screen's held time (in the score column, above) is unseen: built, not played.
- Nothing of the hud was seen: the held-time column's place and the bars' m:ss in their fields, the
  carriers' dot in game type 19 (`player_carry` is the battery modes' teammate carrier's), the
  returns' row under the timer (the battery symbol's size in its circle, the countdowns under it) are
  as the code puts them, for the owner's look.
- The exe's: the patch (`catch_battery`, its calls above), the options check of tag 10 and the
  world's `ModeRule::CatchBattery` in srp-validate (until then a world of mode 19 is refused), and the
  `next` row of `simulation_changes.tsv`.
