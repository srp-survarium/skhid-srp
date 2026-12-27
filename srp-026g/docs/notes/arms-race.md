# FFA: Arms Race (mode 20)

The owner, 2026-12-03 (his words, all of them): "let's also implement new гонка вооружений mod for
FFA. The players get to play 15 weapons from stronger to weaker (randomized though the same per
match), with each they have to make 2 kills and final one is 1 kill with battery in hands, this is
battery that cannot be removed and which doesn't drop when you die".

Every bullet below is marked **(owner)** when it is his word above, else **(pick)**: mine, open to
his. On 2026-12-04 two local clients entered mode 20 on map 650 in match `0x69b1465b`.
Play began at 20,450 ms and ended when both clients left at 41,306 ms. Both recorded zero resyncs.
The rebuilt client passed all 40 native Arms Race cases. The drift harness recognized the eight
saved snapshots as mode 20 and the host and client agreed on all 144 checks. The recorded match
predates the single-kit and full-pocket changes. The rule tests cover the winning battery strike.

## December 4 playtest

Two separate client faults appeared on promotion. The kill hook took the bullet from a stack
argument after the game reused its low byte for the headshot flag. The game keeps the original
bullet in EBP through event dispatch. The hook now reads that register.

In the next recorded match both clients counted the kill at 39600 ms, installed the SVU-A
at 40700 ms, then crashed in the renderer at 0x1F18C8. The game had loaded the gun's resources
but assigned animation IDs only for the starter kits. Both the gun's show clip and its
hands-only show clip resolved to 0xFFFF. Each cooked ladder gun now registers its clips in
rung order, preserving earlier IDs with the same numbering used for late joins. A switch,
respawn or snapshot that needs an advanced rung waits for those IDs before using the gun.

## The owner's answers (2026-12-03)

- **The kit:** "Everyone gets the same kit, also random one, no traps or grenades".
- **The ladder:** "gun race should treat all classes as the same except for pistols, which are
  counted two levels weaker".
- **No demotion:** "no losing a step" (the "struck by the battery costs a step" variant is not
  wanted).
- **The time limit's winners** (15:00, the furthest along the ladder win, ties share) and **late
  joiners at the first gun**: "yes".
- **Tab and results:** "enough to just show number of kills".
- **Its own mode:** "let's then have it as its own mode sure" (after "I want it to be the same FFA"
  and "also art catch is FFA but doesn't have this limit": mode 20 as built, beside Catch the
  Artifact's 19; "Considered and not taken" below).
- **The guns' dress:** "all weapons should roll different modifiers, camo, scopes/attachments"
  The owner removed weapon camouflage after the December 4 playtest.
- **Full pockets** (playing the local test, 2026-12-04): "pockets should be filled in to available
  max in arms race".
- **One kit:** "also there should be single profile, don't see the reason to have 3".
- **Levels by the room** (after the dress): "equipment should be the same lvl11-15 set, for lvl10
  lobbies equipment is lvl5-10 and weapons start from lvl10" ("Rules", "The room's levels").
- **The cards' shares:** plain FFA 15, Arms Race 20, Catch the Artifact 20, Racket 15, Roulette 15,
  Pistols 5 ("we can make pistols 5%"), Saloon 5 and 5. Instagib is not counted for now; when it
  lands it takes its share from plain FFA's. Since 2026-12-26 Arms Race 35 ("it should be 35%") and
  Catch the Artifact 35 ("catch the arti also 35%"), the others half of what they had (`ffa.md`,
  "Twists").

## The owner's answers (2026-12-05)

- **The kit's armour:** "let's make it so that in gun race everyone gets the same set of lvl3-5"
  (asked what the set is: the kit's armour, levels 3 to 5, instead of 11 to 15 and 5 to 10).
- **The guns' ammunition:** "that weapon had different ammo types".
- **The scopes:** "4x scopes should be 3 times as rare", and for Roulette too: "also for roulette
  should be the same rules to reduce x4 scopes".
- **The ladder** (asked how "strongest" is measured, after "also right now socom is very often
  first weapon, why?"): "I would make it so for first 10 kills everyone gets random one from
  lvl11-15 band, for next 10 kills from lvl5-10, for next 10 kills from lvl0-10", then "last band
  I meant 0-5". He counts in kills: at two kills a gun, guns 1 to 5, 6 to 10 and 11 to 15.
- **Medkits:** "make sure players always have medkits too, for some reason we were playing arms
  race and I had 1 yellow medkit and was in sweater, while another player didn't have a medkit at
  all"; "well, you always have two item slots in sweater, so I am surprised you can even start
  without something"; "no, player started literally without anything, even though even with
  sweater everyone has 2 slots".
- **An overloaded kit:** "yes, sometimes it happens that you are overloaded, if this happens
  instead of dropping items, we can set -15% weight on all items and +3 weight on what supports
  them, until we fit, everything else is filled as always by random" (Roulette's too: "also for
  some reason in roulette players some times end up in sweaters").

## The owner's answers (2026-12-26)

- **The backpack:** "should allow for lvl2-3 backpacks too". These levels are the players' three
  equipment levels (`equipment_level.rs`: level 1 is grades 0 to 6, level 2 grades 7 to 10, level 3
  grades 11 to 15); the numbers 3 to 5, 5 to 10 and 11 to 15 in this note are grades. The kit of
  grades 3 to 5 is all level 1 ("it should be just lvl1 equip, right?").
- **Level 1 rooms:** "arms race should be dealt on lvl1 too".
- **The ladder by the room's level:** "in lvl1 rooms it should be just lvl1 weapons, in lvl2 rooms
  lvl2 weapons (first half) then half is lvl1".

## What the December 5 evening showed (live, revision 84)

Read from the five Arms Race matches of live's match log (`Match ... made: map ... mode 20`,
2026-12-04 22:29 to 2026-12-05 01:18 UTC) and the profiles their recordings sent (the 0xE4 static
info, decoded with the server's own parser):

| match | ladder's first two | the kit's armour | pockets (players without / with a pocket skill) |
| --- | --- | --- | --- |
| `0x648efcd0` (22:29, crashed) | SCAR-H, SOCOM 16 | all 7 slots | painkiller, Blackmarket medkit, aiming, weight / + Military medkit |
| `0x31441169` (00:12) | G3SG1, PKP | all 7 | weight booster, Military medkit, Blackmarket medkit, artefact booster / + respawn booster |
| `0x13e4de7e` (00:45) | SOCOM 16, PKP | all 7 | bandages, Science medkit, regeneration booster / + aiming booster |
| `0x0cab3267` (01:01) | PKP, SOCOM 16 | **helmet, gloves, boots only** | **aiming booster / + Science medkit (x1)** |
| `0x0f231c9b` (01:18) | SOCOM 16, PKP | all 7 | artefact booster, Blackmarket medkit, speed booster / + antitoxin |

- **The sweater** is `0x0cab3267`: its kit had no torso, mask, back or legs. The draw held a kit
  to 30 kg by drawing it again 16 times and then leaving its heaviest pieces out until it fit
  (`roulette::BandPool::dressed`, Roulette's own); the heaviest is the torso (11 to 15: 7 to 20
  kg). With no vest the kit opened the default player's one pocket (`pocket_slots_count` 1) and
  its 30 kg left room for one item. The owner was place 0 with a pocket skill: two pockets, the
  aiming booster and the Science medkit (the yellow one), one unit each. The players without a
  pocket skill had one pocket: the aiming booster. The second of the "two item slots" a bare
  kit shows is its artefact slot, which the kit never fills. So nobody was sent an empty kit; the
  player "without anything" was sent one aiming booster (a booster, no healing). Not read: his
  game's own log. The six pocket items were drawn from 14 kinds with no medkit guaranteed
  (painkiller, bandages, antitoxin, RDG-M smoke, weight, speed, regeneration, respawn, aiming and
  artefact boosters, and four medkits), and a pocket a player's skills open comes after the
  kit's own: who has fewer pockets sees the first items only, the same items in the same pockets
  as far as his go.
- **SOCOM first:** the draw was fair. The ten level-15 guns (AK-12, ASh-12, G3SG1, PKP, SCAR-H,
  SOCOM 16, SVD, SVU-A, VSSK and the VSSK's camouflaged copy, which the pool takes as a gun of
  its own: the dictionary marks it no copy) filled the first two of the fifteen bands, so the
  first gun was one of ten (10 % each) and the second the same. 10,000 draws by the match
  server's own seed function (`registry::random`, a SipHash of the clock with fresh keys) and its
  generator: every one of the ten 9.5 % to 10.4 % at rung 1, every unordered pair of the first
  two 1.9 % to 2.6 % (2.2 % expected). Live dealt SOCOM first in two of the five (the owner
  played four, these two among them) and second in two more, PKP in the first two in four: a few
  matches of a band of ten. The new ladder (below) draws the first five from 32 guns.

## Picks that need the owner's yes

1. A gun changes at once on the second kill, with the game's own switch (holster, draw).
2. Only the rung's own weapon advances; other kills score as in Free for all and do not advance. A
   stock strike of the rung's gun counts as that gun.
3. The ladder's draw (his rule of 2026-12-05, "The ladder" below): one ladder a match, the same
   for every player (his "everyone gets random one" read as a random gun a rung, everyone's; a
   gun a player of his own is another mode); no gun twice in a ladder; the order within a part
   random; a pistol counted two levels weaker decides its part; the last part "0-5" taken as 5
   and under, so the pistols counted under 0 (TT-33) are in it; a level-5 gun may come in the
   second part or the third, never both. The capped rooms' (the owner's rule of 2026-12-26, "The
   room's levels" below): a level 2 room's halves are 8 guns of level 2 and 7 of level 1 (15 does not
   halve; the other split is 7 and 8); a level 1 room's three parts are of grades 4 to 6, 2 and 3,
   and 1 and under; the pistols' two levels decide the part there too, so a level 2 room's second
   half may have the level 2 pistols of grade 7 (APS, CZ 75, MP-443, counted 5).
4. The kit: its armour of levels 3 to 5 in every room, a capped one too (his rule; the rooms
   mine); its backpack of level 1, 2 or 3 (the owner's rule of 2026-12-26), never over the room's
   level, each backpack as likely as another, the level 1 ones those of before (the picks); bare
   pieces but the relief modifications an overloaded kit needs (his rule, "The kit" below); a medkit in the first
   pocket, then distinct non-damaging pocket items; the
   pockets the player's skills open counted (his "filled in to available max"); one kit, the
   player's first with its skills (his rule; which kit's skills mine).
5. The battery at a respawn: the kit's gun drawn and holstered for it at once (about a second),
   the game's own switch; never a forced swap.
6. The guns' dress (his rule, "Rules" below): three modifications by the drops' weights; a module in every slot something fits (a scope always where the
   gun takes one, so iron sights only where it takes none; a second sight on a drawn side); a
   sniper rifle keeps its own scope; no decals; the kit's armour stays bare.
7. The ammunition (his rule): one type a gun for the whole match, every player's, drawn evenly
   among those the shop sells for it; none left out (no type is a joke on its gun: the shotguns'
   buckshot and slug, the old 7.62x54R of the Mosin, the 9x19 Para of the Glock are each the
   gun's own).
8. The scopes (his rule): "4x" is 4x and more, so the Leupold 3-7 (6x) is as rare as a 4x; the
   3.5x PU and the 3x aperture are ordinary; the scope slot alone (no 4x goes in a second
   sight's); the weights beside the rule (`scopes::STRONG`, `WEIGHT`, `STRONG_WEIGHT`), the
   magnification the game data's.

## Rules

- **Who:** everyone for himself, as Free for all (`ffa.md`): his own side, its spawns, respawn wait
  and 0.5 s protection, voice for all, no team chat. **(owner: "for FFA")**
- **The room's levels**: the kit's armour is of levels 3 to 5 in every room **(owner, 2026-12-05:
  "everyone gets the same set of lvl3-5"; the capped rooms alike mine)** (`arms_race::ARMOUR`;
  until then 11 to 15, and 5 to 10 under a cap of 10, his of 2026-12-03), the backpack alone of
  more ("The kit" below). The room's cap gives the ladder its tier
  (`arms_race::Tier::of_room`), the highest whose guns all fit under the cap
  **(pick)**. The caps in use are the three equipment levels' own, 6, 10 and 15: the public rooms'
  (`PublicBracket`; FFA-only 15) and Player vs Bots' (its player's level, `pvb::room_level`); a
  private room has none.
  - Any level, or 15 (level 3): the ladder's three parts below.
  - 10 (level 2; 11 to 14 alike): 8 guns of strengths 7 to 10, then 7 of 6 and under **(owner,
    2026-12-26: "in lvl2 rooms lvl2 weapons (first half) then half is lvl1"; 8 and 7 a pick)**.
    From 2026-12-05 to then: ten guns of 5 to 10, then five of 5 and under.
  - 6 (level 1; 7 to 9 alike): guns of grade 6 and under alone **(owner, 2026-12-26: "in lvl1 rooms
    it should be just lvl1 weapons")**, five of strengths 4 to 6, five of 2 and 3, five of 1 and
    under **(the bounds a pick)**. Until then no Arms Race there.
  - Under 6: no Arms Race. No room has such a cap: only the create request of lobby movies before
    the one that names its maps (`Made::Before`) could ask for it.
- **The ladder:** 15 guns, the same for every player of the match **(owner)**, strongest first,
  weakest last **(owner)**, drawn at random for each match **(owner: "randomized")**.
  - The rule **(owner: "treat all classes as the same except for pistols, which are counted two
    levels weaker")**: one pool of every gun of every class, each ranked by its
    `match_making_level`, a pistol by its level less 2 (`arms_race::PISTOL_HANDICAP`).
  - The draw **(owner, 2026-12-05: "for first 10 kills everyone gets random one from lvl11-15
    band, for next 10 kills from lvl5-10, for next 10 kills from lvl0-5")**: three parts of five
    guns, his ten kills each at two kills a gun (`arms_race::Tier::parts`, `GUNS_A_PART`): guns 1
    to 5 of strengths 11 to 15, guns 6 to 10 of 5 to 10, guns 11 to 15 of 5 and under. Each part's
    five drawn from its guns without replacement, each as likely, in the order drawn **(picks,
    "Picks" 3: random order within a part, no gun twice, a level-5 gun in either the second or
    the third part)**. Revision 84's data: 32 guns of 11 to 15 (each 1 in 32 at each of the first
    five rungs: the SOCOM's 3.1 %), 24 of 5 to 10, 29 of 5 and under. The third
    part's: AK-74U, Remington 700, MP5A1, Glock 17 (7, counted 5), Remington
    870, Vityaz, Fort-17, MP-153, APS, SOC Vepr, CZ 75, MP-443, Beretta 93R, Mauser M712, TOZ-122,
    Uzi, Kiparis, IZh-27, Kedr, Kashtan, Neostead, PPSh (drum), TOZ-34, TOZ-66, Colt M1911, PM,
    PPSh, Mosin, TT-33 (0, counted -2). srp refuses data where a part could run short
    (`arms_race::check`).
  - The capped rooms' pools (2026-12-26, a build over revision 115): a level 2 room's first half 22
    guns, its second 30; a level 1 room's 27 guns: 13 of 4 to 6 (AKM, AKMSU, SKS, Ashot Duplet;
    AKS-74U, MP5, Remington 700; Remington 870, Vityaz, MP-153, SOK-94, Bastard, Fort-17), 7 of 2
    and 3 (TOZ-122; Uzi, Kiparis, Kedr, Kashtan, MP-27M, NeoStead), 7 of 1 and under (TOZ-34,
    TOZ-66, Colt M1911; PM, PPSh, Mosin; TT-33). Bounds of 5 and 6, 2 to 4, and 1 and under also
    part them (7, 13, 7), but the tests' older data has only 4 guns of 5 and 6.
  - The full ladder's parts are not the equipment levels: its second, 5 to 10, has 7 level 1 guns
    (grades 5 and 6) beside level 2's 7 to 10; its third, 5 and under, leaves out level 1's grade 6
    (AKM, AKMSU, SKS, Ashot Duplet). Left as it was.
  - The rounds are not held to the room's level ("The ammunition" below leaves none out): 17 of a
    level 1 room's 27 guns may come with a round of level 2 (9x18 PBM, 9x19 7N21, 7.62x51 AP,
    7.62x39 7N23, 5.45 7N10, the Mosin's 7N1), and the MP5 and the Vityaz with level 3's 9x19 7N31;
    11 guns of a level 2 room's with level 3's 7N31, 5.45 7N22 or the FNC's own, as before.
  - Until 2026-12-05 the pool was sorted strongest first and cut into 15 bands, one gun from each
    (the SOCOM question above).
  - The guns **(pick)**: those Roulette deals from (`roulette::Pool`): whole items, no golden or
    premium copy of another, a gun the shop sells an ammunition for; a pistol is held in one
    hand (the Kashtan is a submachine gun); none that no shop sells and no match drops (since
    2026-12-22, `ffa-roulette.md` "The pool"). Unworn; each dressed (below).
  - **The ammunition** **(owner, 2026-12-05: "that weapon had different ammo types")**: each gun's
    one of the ammunitions the shop sells for it that fit its ammo slot (`roulette::sold_ammo`),
    each as likely, drawn with the ladder, the whole match's and every player's **(pick: one a
    gun, none left out)**. 43 of revision 84's 81 guns take two or three (5.45 7N10 or 7N22,
    7.62x51 or its AP, 9x19 Para, 7N21 or 7N31, 9x18 or PBM, 7.62x39 or 7N23, SP-5 or SP-6 or
    PAB-9, buckshot or slug, the VSSK's PT or VPS), the rest one. Until then a gun came with its
    highest. The exe takes any: the ladder's entry names each gun's ammunition and its item, the
    cook copies the profile's gun and that item (`gun_cook::start_ladder`), the refill reads the
    stack's own clip (`native::refill`), and the world check asks only that the ammunition be
    one the gun fires; the HUD shows what is loaded as for any gun.
  - **The guns' dress**: each of the 15 guns comes with what the match server draws for it
    from the match's seed with the ladder (`arms_race::Dress`), the same in every profile, game,
    late joiner and replay; copies the match makes, never charged, never kept:
    - **modifications** **(pick)**: three ("gold"), each of another type the gun takes, drawn by
      the game's drop weights (`Modifications::roll_for_rarity`, the drops' and upgrades' one
      pool); fewer only where the gun takes fewer types;
    - **modules** **(pick)**: in each slot the gun has (scope, muzzle device, grip, second sight),
      one of those that fit beside the ones drawn before it (the game's own fit check,
      `Modules::check`), each as likely but a scope of 4x or more, a third as likely as each other
      scope **(owner, 2026-12-05: "4x scopes should be 3 times as rare"; 6x too, "Picks" 8)**
      (`roulette::module_weight`, Roulette's rule too), a second sight on a side it may go on; a slot is empty
      only where nothing fits, so iron sights only on a gun that takes no scope. A sniper rifle
      keeps the scope its config names (as Roulette's); an optic is never both its scope and its
      second sight (the kit names a module once);
    - Each gun keeps its original finish.
  - The draw **(pick)**: by the match server at the match's creation, from the match's seed, with
    the kit, written into the options (below): every game, a late joiner and a replay read the
    same ladder; nothing is drawn in the game.
- **The kit** **(owner: "Everyone gets the same kit, also random one, no traps or grenades")**: one
  kit, every player's, late joiners' too, drawn with the ladder; nothing of the player's own but
  his skills (`arms_race::Race`, `arms_race::arm`).
  - Its armour **(owner, 2026-12-05: "everyone gets the same set of lvl3-5")**: of levels 3 to 5
    (`arms_race::ARMOUR`); every slot has pieces there (revision 84: helmets 5, masks 5, torsos
    13, backs 4, trousers 12, gloves 7, boots 8); slot by slot as Roulette draws a kit's (helmet,
    mask, torso, back, trousers, gloves, boots; a piece covering another slot leaves it empty).
    Each piece whole, with its built-in bonuses, no rolled modification.
  - Its backpack **(owner, 2026-12-26: "should allow for lvl2-3 backpacks too")**
    (`arms_race::Tier::backpacks`): one of the level 1 backpacks the kit had before (grades 3 to 5)
    or of any of level 2 (grades 7 to 10) and level 3 (grades 11 to 15). Everyone in the match
    wears the same one.
    - **(pick)** Never over the room's level, as the ladder's guns: a room capped at level 1 draws
      level 1 backpacks, at level 2 levels 1 and 2, an uncapped or level 3 room all three.
    - **(pick)** Each backpack as likely: revision 115 has 4 of level 1, 7 of level 2 and 10 of
      level 3, so 19 %, 33 % and 48 %; in a room capped at level 2, 36 % and 64 %.
    - **(pick)** Level 1's other backpacks (grades 1 and 6) stay out, as they were.
    - What the larger ones bring, beside the level 1 ones' at most one pocket, one unit a pocket and
      one ammo bag: up to two pockets (Antiradar Veil, Assault fighter's backpack), two units a
      pocket (Big backpack, Soldier's backpack, Assault fighter's backpack) and two ammo bags
      (Backpack for ammo, Soldier's backpack); respawn time -25 % (Field radio) and -20 %
      (Antiradar Veil); regeneration +25 % and its delay -0.5 s (Life support system M-1); the
      weight limit +3 kg (Big backpack); an artifact container, which the kit leaves empty.
    - No new kind of item: the pockets are dealt from the same non-damaging items ("Its pockets"
      below), no slot takes a second gun.
  - Its weight: a kit a player of no skills could not carry (30 kg, `max_carried_weight`, and what
    its pieces add to it) keeps every piece and is relieved **(owner: "instead of
    dropping items, we can set -15% weight on
    all items and +3 weight on what supports them, until we fit")**: Roulette's rule
    (`roulette::BandPool::dressed`, `relieved`, `ffa-roulette.md` "Weight"): drawn again as ever
    (16 times), then the pieces, the heaviest first, given the -15 % weight modification where
    they take it, then the +3 kg carry one, one at a time until it fits; those are then its
    pieces' only modifications. While the backpack too was of levels 3 to 5 a draw was over 30 kg in
    20 of 3,000 races (a 10 kg torso, a 6 kg back and a heavy first gun; 4 of 3,000 at the level-10
    tier), so a redraw almost always fits and relief is all but never seen. Two level 3 backpacks
    weigh 8 kg (Assault fighter's, Soldier's): the redraw leaves each in 4 % of the matches of an
    uncapped room, the others in 5 %, and no kit of 4,000 needed relief (revision 111's data). The
    check counts the first gun; the later guns are not weighed.
  - Its pockets **(owner: "pockets should be filled in to available max in arms race")**: every
    pocket the kit's armour and skills open, each as full as it holds (the skills' pocket bonuses
    counted, `KitLayout::kept`; the kit opens 1 to 5 without skills: 1 in 11 % of
    4,000 races in an uncapped room, 2 in 36 %, 3 in 39 %, 4 in 13 %, 5 in 1 %). The first a medkit, one of the four (Medkit, Military, Science,
    Blackmarket) each as likely **(owner, 2026-12-05: "make sure players always have medkits
    too")**, then distinct pocket items without replacement from the match seed (another medkit
    among them). All equipable medical supplies, boosters and grenades with zero splash damage
    qualify. Every player's pockets hold the same items in the same order: one with fewer pockets
    (no pocket skill) has the first ones, so the medkit always **(pick: the skills' pockets
    still counted, his "available max"; the other reading, the kit's own pockets for everyone,
    would give a skilled player fewer than his skills open)**.
    The match kit clears Toxic Smoke so ordinary smoke stays non-damaging for every player.
    Each item's store holds `STORE_LIVES` refills.
  - Its gun: the ladder's first, in slot 7; slot 10 empty. Its ammunition: as many clips as the
    kit's ammo bags take, from a store that lasts more lives than a match has
    (`twist::STORE_LIVES`); the ammo crate refills it as any gun.
  - **One kit** **(owner: "there should be single profile, don't see the reason to have 3")**: a
    profile's first kit is this kit, with that kit's own skills **(pick: the first kit's; the
    match does not know which one the player last chose in the lobby)**; its second and third are
    not loaded and empty (`KIT_NOT_LOADED`), as Pistols' third already is: the game makes no player
    object for them (0x2CC684..0x2CC7C7), the hud's kit choice of one changes nothing on any game
    (0x3217CC), a late joiner is bound to the lowest loaded kit (0x32182D), and the world check
    takes the usable kits from the profile (`usable_kits`). Nothing of the exe changes: the ladder,
    the battery, the switch and the respawn's install work on the place's current kit, which is
    always the first now, and `ProfileCopy::ladder` copies the whole profile as before. Each place
    has one player object instead of three: two kits' worth of objects fewer a place (their
    inventories with their guns, armour and body model instances), 32 on a map of 16 places; not
    measured.
  - Nothing is charged or lost: no ammunition, no medkit, no wear, and the kit's items pay no
    items' bonus (as Roulette's and Pistols').
- **Two kills a gun** **(owner)**: a kill counts for the ladder when it is made with the rung's
  own gun, a shot or its stock **(pick)**, of another player, in play. Anything else (an anomaly,
  a fall, a bullet of the gun before still in flight) is a kill as in Free for all (score, pay)
  and does not move him **(pick)**.
- **The change of gun, at once** **(pick)**: the second kill's tick puts the next gun in his
  hands with the game's own switch (the old one holstered, the new one drawn), in every game at
  the same tick. A rung's gun is the one he respawns with.
- **The last rung, the battery** **(owner)**: the fifteenth gun's second kill puts the battery
  (the battery modes' own, native) in his hands at once: the gun in hands holstered, then the
  battery's 0.5 s take, the game's own switch **(pick)**.
  - It cannot be put away: weapon keys, the quick slots and the Drop key do nothing while it is
    held **(owner: "cannot be removed")**.
  - It does not drop at his death **(owner)**: it goes with him, and at his respawn his kit's gun
    is holstered at once for it **(pick: about a second; a respawn straight into the hands would
    be a forced swap)**; a leaver's battery leaves with him.
  - It cannot be shot with (a carrier never shoots, as in every battery mode); it strikes
    (`battery-hit.md`, patch 143).
  - **One kill by its strike wins** **(owner)** and ends the match, after the usual end delay
    **(pick)**. A kill by anything else on this rung does not count **(pick)**.
  - Nobody else can take it **(pick: it is never on the ground)**. Others see the battery in his
    hands and his 30 kills on Tab; no marker through walls **(pick: the owner's rule for carriers,
    Artifact Hunt 2026-11-26)**.
- **No demotion** **(owner: "no losing a step")**: being killed, by anything, changes nothing.
- **Suicides, falls and deaths** change nothing **(pick)**.
- **Late joiners** start at the first gun **(owner: "yes")**; a player who leaves and returns is a
  new place (places are never reused), so he starts there too.
- **Time** **(owner: "yes")**: Free for all's 15:00 and its respawn wait. When it runs out the
  player furthest along the ladder wins (the most ladder kills, at least one); ties share the win.
- **Ranking** (Tab, results): the kills that counted for the ladder, then Free for all's order
  (kills, score, fewer deaths, place) **(pick)**.
- **Score and pay:** Free for all's (a kill 10, an assist 5), no score of its own; Free for all's
  pay, with the winners above **(pick)**.
- **Bots:** the server's bots play it since 2026-12-22 (`ffa.md`, "With the server's bots").
- **Dropped guns:** no pickup in this mode (a picked gun would be a second firearm) **(pick)**.

## Where it is played

- **An FFA card's version** **(owner: "for FFA")**, "FFA: Arms Race": dealt as Catch the
  Artifact is (`twist::Pick`, `twist::SHARES`): an open room's free-for-all card draws it by its
  share, in a room of any level (until 2026-12-26 not of level 1), and then plays this mode's map of the
  card's level and weather. Shares **(owner, 2026-12-26)**: Arms Race 35, Catch the Artifact 35; the others share the
  30 left: plain 7.5, Racket 7.5, Roulette 7.5, Pistols 2.5, Saloon (Winchester) 2.5, Saloon 2.5.
  - Never twice in one vote (`twist::Version`). Station (Racket only) does not draw it, as Catch
    the Artifact.
  - No private room of players alone plays it (their free-for-all is plain), no plain Play, no clan match.
    With bots it is drawn in every room, and picked in Player vs Bots.
  - `SRP_MATCH_MODES` may name 20 for a local test: its maps become a pool's, as mode 19's.
- **Mode** **(owner: "let's then have it as its own mode sure")**: mode 20, rule class 482 (shared
  with mode 19, below), lobby number 20, its own configs `game_modes/arms_race/<map>_20.options`,
  made by `scripts/mode-maps/make.py --arms-race` from the 49 Free for all configs, on their
  projects unchanged, maps_dict 650-698. Why a mode: the rule's state must be in the world, and a
  world's rules are the ones its config lists (the rule's cook); Free for all's `kills_to_win` 30
  would end a match before anyone could finish a ladder (31 kills at least); the loading screen,
  the welcome and the end messages are the mode's own.
- **Considered and not taken: Arms Race inside Free for all's own configs.** Free for all's 49
  configs would list rule 482 and 20 batteries, and the rule would lie dormant in a plain match
  (its state none, 0 bytes: the rules section has no framing per rule, so a plain world stays as
  it is) and wake with the options' ladder. Not taken: every plain Free for all match would load
  20 batteries it never uses, and plain Free for all stays exactly as it is (the owner: its own
  mode).
- **Names** **(owner: "гонка вооружений"; the English "FFA: Arms Race" his too: "Arms Race is better", over
  0.69d's "Guns race"; the rest mine, open with him)**: "FFA: Arms Race", "FFA: Гонка
  вооружений", and in the other ten languages (the table in "Names").

## The player's screens

- **Top bar:** the match timer alone, as Free for all's **(pick)**.
- **Tab and results** **(owner: "enough to just show number of kills")**: one ranking (above); each
  row's score column shows the kills that counted for the ladder, 0 to 31 (two a gun, the battery's
  strike the 31st), so the number is the race itself **(pick: these kills, not all kills; all kills
  are still in the kills column)**. No other line under the timer.
- **Messages:** at the start "FFA: Arms Race. Two kills with each of 15 guns, then one with the
  battery"; at a step nothing (the gun in hands says it); at the end Free for all's victory or
  defeat line **(pick)**.
- **Icon** **(owner: "this is the same skull used by tdm, let's use f5 without config, at least it
  looks interesting")**: 0.69d's own loading-screen mode icon frame 5 (`SrvGameModeIcons`, character
  51 of `loading_screen.gfx` in 0.69d0's `resources.58.db`, the DefineSubImage of
  `loading_screen_i1.dds`, 73 x 65, its native size), which no 0.69d config uses: a soldier raising
  a weapon over a blue-grey disc. Fitted into the lobby's 61 x 56 (aspect kept, 61 x 54, centred;
  `scripts/kill-feed-icons/make_arms_race_icon.py`) as `GameModeIconArmsRace`: the rooms' card and
  the loading screen's frame 13 (`SrvGameModeIcons`, srp's, as Catch the Artifact's frame 12);
  the site's `wiki/icons/modes/13.webp` by the wiki build's own `mode_square` and `webp`.

## The design

### The options and the profiles (server)

- The lobby's card carries its room's tier (`twist::draw`, `Played::arms_race(map, tier)`). The
  match server draws the race from the match's seed (`registry::race_of`,
  `survarium::v026g::arms_race::Race::draw`: the ladder, then the kit's armour) and arms every
  profile, a late joiner's too (`arms_race::arm`): its items are the ladder's guns (gun `n` its
  item `n`, wearing its dress: the modifications as the item's own, the modules
  as its upgrade records, packed as an account's weapon's, `weapon_kit::pack`, at most three
  records) and then their ammunitions, each once (guns of one calibre share one stack), then the
  kit's armour and pocket items, each once; every kit of it the race's kit with its own skills
  (its pockets and ammo bags as its layout gives), slot 7 the first gun, slot 8 its ammunition,
  slot 10 empty. Nothing of the account's items: its stacks are not charged
  (`session::v026g::rewards`: no supplies used), its items pay no bonus.
- A profile holds at most 69 items and the game does not check it (`static_info.md`): the
  ladder takes 15 guns and at most 15 ammunitions, the kit at most 7 armour pieces and 6 pocket
  items: 43 at most.
- The options' srp block carries `{11, 91, [1, (gun dict id u16, ammo dict id u16, gun item u8,
  ammo item u8) x 15]}`: the ladder, which the exe and srp-validate parse once (a profile whose
  items at those indices are not those dict ids is refused by both).

### The rule in the world (exe, patch 279)

- **Class 482, shared with Catch the Artifact** (patch 270; my pick of 2026-12-03, accepted by the
  worker leading the PR): 482's cook and rule are generated copies of the client gather cook's and
  rule's vtables, wired through `sites_026g.tsv` (`ctb_cook.*`, `ctb_rule.*`), and the gather
  cook's two lohooks (`gather_cook.spawners`, `.containers`) recognise that one cook by its
  address; a class 483 would need a second static cook, second vtable copies and those lohooks
  told about it, for a rule of 21 bytes. So mode 20's configs list rules 93, 91, 482, 94 with
  `parameters.victory_items_count` 20 (one battery a place, registry ids 120 + place, cooked at the
  match's load) and no `catch_battery` table.
  - **The hand-off** is decided once, at the options' read: patch 142 reads srp's entry 11 into
    its goal (`Goal::Ladder(ladder)`), and `arms_race::rule_482` gives the closed
    `Rule482 { CatchTheArtifact, ArmsRace(Ladder) }` from it. Patch 270's create (slot 9),
    set_core (11), serialize (15) and deserialize (16) hand a mode-20 match to `arms_race.rs` and
    play mode 19's as before; size (10) is the same object's; select_spawners (20) and
    match_ready (13) do nothing for either; the tick delegate is 482's, which finds no Catch
    the Artifact state in a mode-20 match and does nothing. Mode 20's create reads
    `victory_items_count` alone (it must be 20) and stops the game on anything else.
  - **The world check** (patch 87) tells the two apart by the options alone: a rule of type 7 is
    mode 20's when patch 142 read the ladder (`world_context::from_client`'s `arms_race`), with
    up to 20 batteries, else mode 19's (at most 16, as before).
  - No battery is put in the world except into a battery rung's hands.
- **The state:** `arms_race_rule::Rule` (the crate `crates/arms-race-rule`, one transition
  function `Rule::step` from (state, event) to (state, action), total over its one event): each
  place's rung and the outcome, 21 bytes and `m_size` in the rules blob between the respawn rule
  (and Free for all's spawn history) and the kd stats.
- **The kill:** at `player.killed_event` (0x2DA3DF, the site Ragdoll's and Scavenger's hooks use:
  simulation, once a death, in every game; a rollback re-runs it, a world load sends none). The
  hook turns the death into an `Event::Kill`: the killer (the frame's +48h), the victim (ESI's
  place), the weapon: the bullet (the fifth argument, kept in EBP at the hook) of a gun whose dict id is ladder gun `n`,
  shot or stock, is `Weapon::Ladder(n)`; the melee bullet of a killer holding his battery
  (`battery::struck_by_battery`) is `BatteryStrike`; anything else `Other`. On the battery rung a
  player never holds anything but the battery, so the strike's test is exact there.
- **Arm:** `Action::Arm` puts the rung's gun or the battery in the killer's hands at once (below).
  `Action::Won` ends play: the kd rule takes no kill after it (patch 142's freeze, by our
  outcome), the server ends the match on the trusted world that shows it.
- **Spawns:** patch 142's, as a match of own sides without a kill target (`Goal::Ladder`).

### A gun in the hands (patch 85's machinery; built 2026-12-03, not played)

The ladder's first gun is every kit's own slot-7 gun. A later gun is a **pick** in slot 7, as a
dropped gun picked up is (patch 85, `weapon_pickup.md`): the own gun and its stack hidden in the
copy's cooked inventory, the copy in its place under the slot's reserved registry id. Everything a
game needs to put the same gun in the same hands is in the world: the rule's rung (the rules
section) and the place's pickup record (the player state's head, read before the native readers).

- **Why a pick, and not guns already in the inventory:** an inventory makes objects only of its
  kit's slots, and a place has 3 kits of 2 weapon slots: 6 guns, not 15 (the profile's items list
  the ladder, but no slot holds them). And a world's reader needs the gun of slot 7 to be the
  same object class as the writer's before it reads the state (weapon_core's codec is the
  reader's own gun's: rev47's crash), while the rung is read after the players (the rules
  section): so the gun must be named in the player state itself. The pickup record is that name.
- **The world format:** the record's recipe byte gains a value: kit bits 3 (no kit's) is a ladder
  gun, its index + 1 in the place bits (2..15: the guns 1..14), slot 7's bit
  (`weapon_pickup::Recipe::Ladder`). Same 29 bytes, same version 8: every older world reads as
  before, and a ladder recipe out of range (gun 0, 15, slot 10's bit) is refused. srp-validate's
  pick takes a ladder gun's shape from the match's ladder (`Inventory::ladder`, the server's
  `arms_race::ladder_items`); the match server's bots take a ladder pick for the rung's gun in
  its holder's own kit (`bots/guns.rs`, `on_rung`), their own (`Bots::hold_rung`) and every
  other place's.
- **The cook** (`gun_cook::start_ladder`): a copy of the holder's own profile whose current kit
  holds only the ladder gun's item in slot 7 and its ammunition's in slot 8 (every profile holds
  the ladder's items alike, gun `n` item `n`): the copies of one gun are interchangeable, so a gun
  let go is the next place's.
- **The switch** (`weapon_pickup::ladder_arm`, from the rule's tick at `freeze.player_tick`): each
  tick a living player in the world whose slot 7 is not his rung's gun (as his record says: its
  pick, its pending pickup), with his hands settled on slot 7's gun, has the switch started as a
  pickup's command starts it (no drop is taken): a made copy registered under his pending id and
  made his pending object, the record's pending pickup set (a ladder recipe), the switch looked at
  this tick (+33Eh). From there it is patch 85's: the game's own switch holsters the gun in hands
  (`on_tick_active` keeps the copy pending, `hold_fire` lets the trigger go, the 3 s nudge), and
  `on_switch` installs it (`install(Mode::Switch)` over the own gun, `Mode::Replace` over the gun
  before), then fills its stack to the kit's bags in its rounds (`native::refill`, the crate's
  rule: "as many clips as the kit's ammo bags take"). Nothing starts while a switch is under way or
  while the hands hold anything else (a medkit in use): the next ticks, the same in every game.
  The kill is the victim's tick; the switch starts at the killer's tick, this one or the next.
- **The respawn** (`ladder_spawn`, new site `arms_race.spawn_gun` 0x2DADC0: base_player::initialize
  after setup_from_profile, before it takes slot 7's gun in hand): the removal before the spawn
  let the last pick go (patch 85's `on_remove`: the own gun back, the copy idle, the record
  empty); on a ladder gun's rung the copy is installed in slot 7 while nothing is in hands
  (`Mode::Spawn`: no weapon call of ours; a fresh life's fields, unworn, `+5F4h` so its own
  initialize loads the magazine, its stack the kit's bags), and the game's own spawn takes it in
  hand as the kit's gun (inventory::action, set_user, initialize, activate) and seeds it (the
  spawn's weapon_random_hook). So he respawns holding his rung's gun, with no holster. On the
  first gun's rung and on the battery's the kit's own gun, as before.
- **A world's load** (rollback, late join, resync, replay key frame): patch 85's loaded-record path
  as for any pick (`reconcile`): a pick the record names is installed with no weapon call
  (`Mode::Load`) and a pending one registered for the reader, from a copy this game has, else
  cooked from the holder's profile. Before a sent world (0xE8) every ladder gun it names that this
  game has no made copy of is cooked and waited for (`before_world_load`, also the idle copies
  still cooking), at most 6 s for ladder guns (2 s for a drop's, as before): a late joiner's first
  world names nearly every place's gun.
- **Copies ahead** (`ladder_upkeep`, `arms_race.on_after_move`: once a frame, outside any tick):
  one copy of each of the 14 guns from the match's first frame (its meshes, textures and
  animations loaded before anyone reaches it), and an idle copy for each place one kill from a gun
  and for each place on a gun's rung without it; so a switch or a spawn takes a made copy and
  never cooks in a tick. A cook a switch or spawn still has to wait for is waited for in the tick
  (at most 2 s, refused while a player is being made); a place's start that waited in vain takes
  only a made copy after it (`LADDER_WAITED`: one stall at most; that game differs and the resync's
  world brings the pick). Copies are kept and reused to the match's end (the engine keeps raw
  pointers to a gun its bullets flew from); the ones never in hands are freed at
  `game_world.deactivate` (`release_ladder_spares`).
- **Pickups off:** in this mode a death leaves no drop (`weapon_pickup::died`), no prompt is
  offered and the server refuses a pickup command (`sane`).
- **The live desyncs and crashes this code had, and why the ladder does not bring them back:**
  - rev41 (`weapon_pickup.md`, "The live desyncs of rev41"): a record carried bytes each game
    filled from its own objects. The ladder adds no byte: its recipe is the gun's index, the
    pick's tick and the own gun's wear the world carried; the set-aside own kit is the kit's in
    every game (`set_aside`, `give_back_the_kit`), and a ladder gun's ammunition at the switch is
    the crate's rule from the synced kit and configs; at a spawn the same from the kit.
  - rev42 ("records surviving their owners"): records are by place and world; destruction forgets
    them (unchanged); a ladder copy is the match's (`MatchId`), freed with its holder or at the
    match's end, never another match's.
  - rev47 ("one record, two guns"): a copy holding another gun is never handed out (`stray`, here
    too: `ladder_copy` filters it), an install refuses a slot whose gun is a copy's (the own gun
    only is parked), and a rollback naming a pick takes back the copy that pick had (`last`),
    else any made copy of the same gun (all copies of a ladder gun are alike, and the switch and
    the spawn give it a fresh life's state).
  - 83Lb41 (the forced swap): never a forced swap. A rung's gun comes only through the game's own
    switch (the gun in hands holstered when it is ready) or before anything is in hands at a
    spawn; a load makes no weapon call (the rev75 fix kept).
  - rev57 (a joiner's pick not installed, the world misread): the ladder's guns are cooked before
    the 0xE8's load, with the longer wait above; a cook not made then is still the risk it was.
  - rev84, match `0x648efcd0` at 190700 ms (every game that rolled back read 0 at 0x3B19B2, the
    whole match lost; PROVEN in two full dumps, Wine and Windows): place 11, dead holding its copy
    since 176650 ms, respawned at 190800 ms with the same copy (its removal let it go 50 ms before),
    which then remembered only the new pick (`last`). A rollback to 190700 ms named the old pick: no
    copy had it, so the first idle copy of the gun was taken, place 5's, undone in the same load.
    The rollback's world restores the player's animation tree from this game's own history, which
    names the gun by its address: the copy in hands was none of its objects, so the hands' object
    transform that tick_animations writes each tick (0x2D902A -> set_object_transform 0x39F690)
    found no holder (find_object_holder 0x392530 returns the end) and its 64 bytes overwrote the
    tree's first animation state and node; get_object_transform (0x2D9089 -> 0x3B19B2) read the
    node's zeroed state pointer. Of 246 records reinstalled in that game, this was the only one
    with another copy than its pick had. A copy now keeps the picks it went to (`Served`: the
    latest two), and a rollback takes back the copy that had its pick. That alone left other
    ways to another copy (`weapon_pickup.md`, "The hands' animation tree"); since then the
    restored tree is bound to whichever copy is in the hands, as the game binds a world's.

### The battery in the hands (built 2026-12-03, not played)

The battery goes in through the game's own switch, as a weapon key's gun does; nothing of ours
moves an object in or out of the hands, and nothing of ours is kept between ticks. What the
hands are to hold is derived each tick from the world alone: the place's rung (the rule's state)
and its held and pending ids (`base_player` +128h, +12Ch, saved as registry ids). So every game,
a late joiner, a game resynced or rolled back and a replay reach the same hands at the same tick.

- **The battery:** the place's own, the gather cook's battery registered at 120 + place (the
  mode's config makes 20: `victory_items_count`; `set_game_world_core` 0x313F50 registers them
  after the places' weapons). It never lies in the world. Ours is told by its rule (+2ACh, the
  class-482 rule of the race) and its vtable (a battery's).
- **Given** (`arms_race::on_player_tick`, at `freeze.player_tick`: base_player::tick's entry, each
  tick of each player): a living player in the world on the battery rung whose battery is neither
  held nor pending gets it pending, and m_need_to_select_animations (+33Eh) set as set_input sets
  it for a changed input, so this tick's tick_animations runs tick_active_object and the gun in
  hands starts its hide now.
- **Taken:** tick_active_object (0x2D7650) asks the pending object whether it may be held twice:
  before the held object's update (0x2D766D) and once the held one may be put away (0x2D76BC).
  The battery's own ask (`can_be_activated` 0x300D40) says yes only through a use: no user (+8)
  and the player's use node (`usable_user` at +130h) on its usable (+14h) or its container
  (+1A8h); a no puts the held object back as pending (0x2D7673, 0x2D76C2). Two lohooks at those
  asks (`arms_race.may_take` 0x2D7668, `arms_race.may_switch` 0x2D76B7) say yes for a living
  battery-rung player's own battery and go on past them; any other object is asked as before. So
  the gun holsters as for a weapon key (a gun firing or drawing is not ready: the switch waits),
  and the game's own switch (0x2D76D0) puts it away (`deactivate(1)`, `forget_active_object`)
  and takes the battery (held = pending, `set_user`, `initialize`: its take state, the
  inventory's `m_carried_item` +178h, then `activate(1)`). No use is made: the use's node, its
  point and `update_use`'s distance test (0x300830, 2 m) never come into it.
- **Kept** (the same reconcile at `freeze.player_tick` and at `pickup.tick_active`,
  tick_active_object's entry, before the held battery's update looks at the pending object):
  while he holds it, anything else made pending (a weapon key, a quick slot, the Drop key or a
  fire press while carrying, `process_quick_slots` 0x2D8E73; a broken hand's fallback, 0x2D7744)
  is replaced by the battery before the carry sees it. The carry state never lets a living
  holder put it away by itself (`is_ready_to_be_deactivated` 0x301270: the carry's says yes only
  for a dead user, 0x338E90).
- **His death and his leaving:** the game's own let-go (`on_holder_death` 0x2FCA50: nothing
  pending; the dead holder's switch then deactivates it with a drop, 0x300F40; a leaver's
  `base_player::remove(1)` the same). The drop lays it at his feet (vtable +B4h, 0x246630 ->
  0x300E50) and our lohook right after (`arms_race.battery_dropped` 0x301098, its user still
  set) takes it out of the world at once with its own remove (vtable +A0h, 0x2466E0 -> 0x300690:
  its body and usable object out, its models out of the scene, the user's deferred drop hook
  cleared). A world's load that puts away a battery this game had in hands (0x2DB669 calls its
  deactivate with 1) is the same drop. At his respawn he holds his kit's gun, which the next
  tick's reconcile holsters for the battery (about the draw and the hide, then the 0.5 s take).
- **In the world:** the carrier's, as in the native battery modes: the inventory saves the
  carried battery's id and the battery's own state (0x2FE3A6..0x2FE3F3: its user's place, its
  machine), and a load restores it there (the held id resolved and `set_user` 0x2DB67B, then the
  inventory's 0x2FE5C2..0x2FE5DC). srp-validate's mode 20 already asks that a carried battery be
  the carrier's own (120 + place) and his place on the battery rung; a pending battery is a
  registered battery (`Registry::batteries`).
- **No carrier mark** (`player_icons.carrier_mark`, after Artifact Hunt's: the icon record's
  carry flag left 0) and no "bring the battery to your base" at one's own take
  (`game_world_ui.bring_to_base`, after Catch the Artifact's).
- **The strike:** patch 143's, unchanged.
- **Not used:** patch 85's install, any write of the held object, the use. The old plan here
  (replay the switch's calls at the kill's tick; reset the pending object at
  tick_active_object's entry) is the second half of what is built; its first half was a forced
  swap, which patch 85 learned not to make (83Lb41's crashes, `weapon_pickup.md`).

### Patch 279 as built (2026-12-03)

- **Built and checked:** the hand-off of class 482 (above); the rule's state in the world (slots 15
  and 16, `Rule::fields` and `Rule::read_head` with `m_size`); the kill at `player.killed_event`
  (order 3, after the ragdoll's and Scavenger's; the frame's bullet at +54h, PROVEN by the push at
  0x2D9EFF and the load at 0x2DA179) stepping the rule in play only; patch 142's `Goal::Ladder`
  (own sides, spawns and their history, voice; no kill target, the kd rule's kills frozen once a
  battery strike won); the hud call `root.arms_race_kills(k0..k19)` (Tab's
  score column), the welcome (`st_start_match_welcome_message_20`, through `mode_welcome`, the start line
  every srp mode shares: `Welcome::ArmsRace`) and the end
  messages (`st_finish_match_mode_20_winner_message` and `_loser_message`: the strike's winner, or
  at the time limit the leaders by progress); the world check's mode 20; the battery in the hands
  (above); no weapon drop at a death in mode 20 (`weapon_pickup::died`: no drop recorded, so no
  copy cooked, no prompt, every pickup refused in every game alike; the server refuses the
  command too).
- **A local test's start:** `SKHID_ARMS_RACE_RUNG=<1..16>` in every game of the test (run.py
  passes its own environment to its clients) starts every place on that rung (16 the battery),
  read at the rule's create; unset in players' games. A game without it differs at the first
  world and is resynced to the others'.
- **Checks:** `check_arms_race_026g.py` (Unicorn, 40/40: the first six as before; then on
  `check_catch_battery`'s harness a mode-20 config through the gather cook's results with twenty
  batteries registered from 120 and the rule's state read through slot 16: the tick's give and
  look, tick_active_object run whole through a gun not ready and then ready with the game's own
  switch calls in order, the original exe's own ask of a battery with no use putting the gun back,
  a weapon key undone at the tick and at tick_active_object's entry, a dead holder left alone, a
  dropped battery taken out (another rule's not), no carrier mark, no "bring to base"; then the
  rung's gun, 19 cases in the same world with real client weapons (the weapon vtable 0xA04174, the
  game's set_item, remove_item, set_owner, inventory::action and set_new_active_item run as they
  are; a cook's query completed through the game's boost invoker from dispatch_callbacks): a kill
  with the rung's gun at the kill hook, the killer's next tick cooking the ladder's gun from his
  own profile (its kit only that gun and its ammunition), registering it pending, the record's
  ladder recipe, tick_active_object holding it while the gun is not ready and then switching with
  the game's calls in order, the stack filled to the kit's bags, the record's pick, the next tick
  starting nothing; the respawn's removal and base_player::initialize's take run whole from the
  new site: the rung's gun in hand, the same copy, its magazine loaded by its own initialize from
  90 rounds; a spawn on the first gun's rung the kit's own; a world's record naming a ladder pick
  and a pending one installed and registered with no weapon call, then switched; the last gun's
  second kill putting the battery pending and starting no gun switch);
  `check_catch_battery_026g.py` 42/42 unchanged; `check_free_for_all_026g.py`,
  `check_artefact_hunt_026g.py` (55/55), `check_freeze_tag_026g.py` and
  `check_weapon_pickup_026g.py` passing (the shared sites given explicit orders); the patches
  crate's tests (755), weapon-pickup's (11), srp-validate's (151: a ladder pick walked with the
  match's ladder, refused without one), survarium's, match-server's (`tools/check`'s cargo rows);
  `world-check` over the corpus (47 738 worlds: the same 4 289 refused as before this change, by
  the same reasons, none a pickup record's) and `world-drift` (26 147 worlds and their mutated copies, the game's check and the host's agree);
  one exe build (`tools/test-build 83 <folder> exe`: the arena at 98.9 % of its limit,
  0x3176CC of 0x320000); mapdata's SRC_GRID unchanged (d1f2b53d75cc4de7dd9faa8058c32e01). The
  crate's Clippy reports 17 errors in files this PR does not touch (rt.rs, png.rs, quick_keys.rs
  and others), none in its own.
- **The owner's answers of 2026-12-03** (the kit, the ladder by level, the kills on Tab and the
  results, the shares): `arms_race`'s tests in survarium (the ladder never climbs and takes gun `k`
  from the pool's `k`-th fifteenth by strength, a pistol 2 under its level; two profiles of other
  kits armed for one race wear the same kit in all three kits, no grenade or trap, the medkit and
  bandages, under the item limit, sent as the static info sends; the same rolls the same race),
  `twist`'s (the shares), session's results (the score column the ladder kills: 31 the strike's
  winner), the patches crate's (Tab's kills, 31 for the winner), `ffa-ui` and
  `catch-artifact-hud` (Ruffle: the hud and lobby movies), `arms-race-native` 40/40. Example
  races of revision 82's data, one a tier (`example_races`, seeds 20261203 and 20261204; the
  owner's preview `private/renders/arms-race/example-races.png`). The full tier: PKP, AK-12,
  VSK-94, P90, MP7 (silenced), RPK, FNC, SV-98, KS-23M, AKM, Remington 700, MP-443 (6, counted
  4), Kedr, Uzi, TT-33 (0, counted -2), each with three modifications, a camouflage and the
  modules it takes; armour of levels 11-15. The level-10 tier: L85A2, Vepr (10), PP-2000,
  SR-2M, AK-74N, SKS, AKMSU, AKS-74U, SOK-94, APS, MP-443, Uzi, MP-27M, TOZ-66, TT-33; armour
  of levels 5-10.
- **The guns' dress** (2026-12-03): survarium's `every_ladder_gun_wears_its_dress` (test data)
  and the same rules over 30 races of revision 82's data, both tiers (`example_races`): every profile's
  ladder alike, three modifications of three types where the gun takes three, an empty camouflage slot and
  the fitted modules as the records the client unpacks (`weapon_kit::unpack`), a fit the game's check
  allows, no slot left empty that something fits, the profile sent as the static info sends it.
  The cook needs nothing new: a ladder copy is cooked from a deep copy of its holder's profile
  (`ProfileCopy::ladder`, the game's operator=), whose item carries the records and the
  modifications, as a picked-up gun's does (its scope at its locator, `weapon_pickup.md`); a world's load and a late joiner's first world cook from
  the profile the static info sent, so nothing comes from a game's own state. srp-validate needs
  nothing: the world holds a gun's states, chamber and magazine, which no record or modification
  changes (the magazine is not bounded by a capacity), and patch 206's sight record, which it
  decodes alone; the static info's three-record limit holds (one kit record: no decals).
- **check_weapon_pickup_026g.py's stage 2b** failed since 9de36a2c2 (2026-11-12): that commit
  made `GameWorldUi::places` read the places from the match wrapper's options (game world +4D4Ch,
  then +124h), as the game's own ui does (0x23B42C..0x23B435), and the harness never set +124h,
  so the prompt's place test (`weapon_pickup::allowed`) refused every drop and no hud call came.
  The harness now sets it and the whole check passes. The game was not affected: in a game the
  wrapper's +124h is the options (its constructor 0x2D55B0), so live pickups were not broken by it.
- **The rung's gun** (2026-12-03, "A gun in the hands" above): the switch at a kill, the gun at a
  respawn, a world's load, the copies ahead, the record's ladder recipe and its world check. The
  original check started with one kill already counted.
- **Local two-client match, 2026-12-04** (`0x7b583ae`): the server counted two kills for one player
  without a weapon change. Both clients crashed on the third kill at the same instruction in
  `arms_race::on_killed`. At the hook the engine keeps the bullet in EBP and has reused its
  argument slot for the headshot flag. The corrected native check plays the first three kills
  through the hook, switching after the second. The HUD movie check centres the timer at x=640
  on a 1280-pixel stage after resize.
- **Still to verify in a game:** the holster and draw at a kill (the gun's own
  animations, the hud's ammo and icon after a switch), the respawn straight into a ladder gun
  (`Mode::Spawn` before the spawn's take: Unicorn ran base_player::initialize's take whole, not the
  rest of a spawn), the magazine and the stack after the switch and the spawn, the crate's refill
  of a ladder gun, the copies ahead (`ladder_upkeep` runs in no Unicorn case) and their address
  space, a late joiner's first world naming a dozen ladder guns (the 6 s wait), a rollback across
  a switch, a replay. The battery: its take from a holstering gun, the hold, a
  death and the respawn's give, a late joiner and a resync while someone holds it, a replay; what
  the game's own battery events (the take and drop events of `initialize` and `deactivate`, core
  +12740h) show in the kill feed of a free-for-all (the viewer's own "bring the battery to your
  base" is quieted; another player's take may show the battery modes' lines); patch 270's slots
  9, 11 and 16 for mode 20 are now driven through their native callers, slots 13, 15 and the tick
  for mode 20 not.

### srp-validate

- The options' entry 11 (`messages::options`): the ladder (15 pairs, every gun a gun, every
  ammunition one it fires), and every profile's first 30 items the ladder's.
- The world: `ModeRule::ArmsRace` reads the rule (`Rule::read_back`): each rung 0 to 30, a
  winner on the battery, every place past the match's untouched. Batteries: mode 20 has 20 in
  its registry (`CARRIED_BATTERIES`), each carried only by its own place (id 120 + place), and
  only by a place on the battery rung; none lies in the world.
- A player state's pickup record may name a ladder gun (`weapon_pickup::Recipe::Ladder`, kit bits
  3): the walk puts that gun's shape in slot 7 (`Inventory::ladder`, the server's
  `arms_race::ladder_items` of the match's ladder: its states and chamber, a pick's ammo list); a
  match with no ladder refuses such a record (`PickupRecord`).

### Memory

- **Models:** every gun of the match is one of the ladder's 15: the meshes, textures and animations
  of 15 guns, loaded once (shared by name, `weapon_pickup.md`, "What a cooked gun holds"). A Free
  for all of 16 players holds up to 32 different guns (two a kit) in the same arenas: a ladder
  match holds fewer different models than such a match, never more.
- **Instances:** a cooked gun costs its own objects (weapon, states, pose, ammo, model instances),
  about 54 KiB each in the 32 MiB survarium arena (patch 85's 180 copies, 9.5 MiB). As built
  (`ladder_upkeep`): one copy of each of the 14 picked guns from the first frame (14 cooks during
  the countdown), then a gun gets another copy only while more places hold it, are one kill from
  it, or are on its rung without it than it has copies; a copy let go is the next place's, and
  none is freed before the match's end. So gun `k` ends the match with as many copies as the most
  places that were on it or one kill before it at once: a few for most guns (players spread out
  along the ladder), 16 at the very most. Statically: 14 warm-up + 16 in hands + 16 ahead is 46
  copies, 2.4 MiB, for a match whose players spread; the worst case (all 16 in lockstep through
  every gun) is 14 x 16 = 224, past patch 85's 192 tickets (then an ask is refused, logged, and
  that game's switch does not start: it differs and is resynced). The first local match logs the
  copies (a diagnostics build's `memory (...)` lines: the arenas, "copies kept N of 192").
- **The dress** (not measured): the modules' meshes and textures load once by name, as the guns'
  (a ladder holds at most 15 x 4 modules, fewer different ones: a 16-player Free for all can hold
  32 dressed guns); each copy adds its modules' model instances (a scope's at its locator, as a
  pickup's, `weapon_pickup.md`) to the ~54 KiB a copy costs: more per copy, not more copies, so
  patch 85's tickets are as above. Ladder guns keep their original finish, so they need no camouflage bake.
- **Meshes:** 15 guns' meshes go into the static geometry pool (88 MB, maps use 43 to 48 MiB) as a
  Free for all's players' own guns do.
- **Batteries:** 20 battery objects cooked at the load (the battery mesh once).
- To measure in the first local match: the arenas' use at the load and after a full ladder
  (`SKHID_MEMORY_PROFILE=on`, the cook's log lines), on the largest Free for all map with 16
  players.

## Local playtest steps

- **The kit, the ammunition, the scopes and the ladder of 2026-12-05** (server only: revision
  84's game and data, this branch's debug server, `SRP_MATCH_MODES=20`): every player wears
  armour of levels 3 to 5 in all seven slots (or one a piece covers; since 2026-12-26 the backpack
  of the players' levels 1 to 3), never a bare torso; his first pocket a medkit (a
  player with a pocket skill has more pockets, the same items first);
  guns 1 to 5 of levels 11 to 15, 6 to 10 of 5 to 10, 11 to 15 of 5 and under (pistols two
  lower), in no order within a part; a gun's ammunition one of its types (the HUD's ammunition
  icon and name); 4x scopes rarer than collimators. `SKHID_ARMS_RACE_RUNG=6` and `11` start on
  the second and third parts.

- **Build:** `tools/test-build 83 <folder> exe server --slow content` (the exe of this branch, the
  debug server, and the content: the edit list `arms-race-maps-1.json`'s 49 configs, the texts,
  the hud and lobby movies; ~20 min for the content). The setup's server config: mode 20 in its
  pool (`SRP_MATCH_MODES=20`, as for mode 19).
- **A start on any rung:** `SKHID_ARMS_RACE_RUNG=<n> python3 srp-026g/scripts/local-clients/run.py
  ...` (two clients, any Free for all map; the variable reaches every client run.py starts, and
  every game of the test must have the same): every place starts on rung `n` (1 the first gun,
  2..15 the ladder's guns 1..14, 16 the battery). Unset: the first gun.
- **The capped rooms' tiers:** a pool's mode-20 match (`SRP_MATCH_MODES=20`, a private room's) has no
  room card and draws the full tier; `SRP_ARMS_RACE_TIER=10` or `6` in the server's environment
  (read once at srp's start; 15 or unset the full tier, anything else stops the start) makes it
  draw a level 2 or a level 1 room's. An open room's card keeps its own tier.
- **1. The ladder from the start** (unset; two clients A and B, a third for the joins below):
  - both wear the same kit (armour, the medkit and bandages, no grenade or trap) whatever their own
    kits, the ladder's first gun in hand; Tab's score column 0 for both; A's first kill of B with it 1;
  - A's second kill: at once his gun holsters and the ladder's second gun is drawn (the holster's
    and the draw's time, as a weapon key's switch; a shot under way ends first, no new shot or
    reload meanwhile); Tab 2; its magazine full, its reserve the kit's ammo bags in
    its rounds, the crate fills it as any gun;
  - a kill with anything else (an anomaly, a fall) does not move him; a bullet of the gun before
    still in flight neither; a stock strike of the rung's gun does;
  - A killed: no gun lies by the body; at his respawn he holds the second gun at once (drawn as a
    spawn's gun, no holster), its magazine full;
  - B on the first gun throughout: the kit's gun, at every respawn too;
  - Tab: each row's ladder kills in the score column, ranked by them; nothing under the timer;
  - after the match: the results' score column the same numbers; nothing of A's or B's own
    ammunition or medkits used up.
- **2. A late gun** (`SKHID_ARMS_RACE_RUNG=12`, gun 11): everyone spawns holding the ladder's
  eleventh gun (no switch at the start); two kills move to the twelfth as above.
- **3. The last gun and the battery** (`SKHID_ARMS_RACE_RUNG=15`): the fifteenth gun's second
  kill holsters it and the battery is taken (the hide, then 0.5 s; no other gun drawn);
  Tab 30; then as below.
- **4. The battery** (`SKHID_ARMS_RACE_RUNG=16`):
  - Tab's score column 30 for everyone;
  - at the countdown's end the gun in hands holsters and the battery is taken (about the hide,
    then 0.5 s): the battery in both hands, no gun;
  - the weapon keys, the wheel, the quick-slot keys, the Drop key and the fire key do nothing to
    it; the melee key strikes with it (patch 143);
  - killed: no battery lies by the body; at the respawn the kit's gun is drawn, holstered at once,
    and the battery taken again;
  - one kill by a strike: the winner's message for him (Tab 31), the loser's for the other, the
    match ends after the usual delay;
  - no marker over a holder's head through walls; no "bring the battery to your base".
- **5. Joins and resyncs** (in 1 or 2, two players on different guns, one mid-switch if it can be
  timed): a third client joins and sees each player's gun in his hands (its first world names
  them: the join's load may hold a few seconds while the guns cook); no resync in the log
  (`srp_patches.log`: "NOT installed", "NOT started" or "NOT made before the world's load" are
  failures).
- **What to send back:** the three clients' `srp_patches.log` (the `pickup:` and `arms_race:`
  lines: each switch's start, install and refill, each spawn's install, the cooks and their ms),
  the server's log (resyncs), and what the hands showed.
- **After it:** the match's worlds checked (`tools/check world-check world-drift` over the local
  recordings) before merge.

## Release

- The exe (patch 279), the match server and lobby (card, shares, kits, results), srp-validate, the
  content (the 49 configs, the texts in twelve languages, the hud and lobby movies, the icon)
  together; a `next` row of `simulation_changes.tsv` (a new mode: no older match plays otherwise,
  but the exe's world format grows a rule and the pickup record a ladder recipe).
- **Other modes do not change:** every hook passes on a match whose options have no entry 11; the
  shares change (the owner's yes); nothing else of the twists, Free for all or mode 19. Patch 85
  in other modes: its record's bytes as before (a ladder recipe is never written there, and is
  refused in a match with no ladder), its live behaviour as before but two: a world's idle copies
  still cooking are waited for before its load too (a joiner's reader then never waits in the
  load), and the logs name a recipe through one helper (the same text for a kit gun).
- A local match must be played, its worlds recorded and checked by `world-check` and
  `world-drift`, before it is merged.

## Names

| language | name |
| --- | --- |
| English | FFA: Arms Race (the owner's: "Arms Race is better") |
| Russian | FFA: Гонка вооружений (the owner's) |
| Ukrainian | FFA: Гонка озброєнь |
| Belarusian | FFA: Гонка ўзбраенняў |
| German | FFA: Wettrüsten |
| Polish | FFA: Wyścig zbrojeń |
| Czech | FFA: Závody ve zbrojení |
| Croatian | Svatko za sebe: Utrka u naoružanju |
| Serbian | FFA: Trka u naoružanju |
| Hungarian | FFA: Fegyverkezési verseny |
| Finnish | FFA: Asevarustelu |
| Portuguese (Brazil) | FFA: Corrida armamentista |
