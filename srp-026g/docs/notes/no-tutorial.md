# No tutorial

The owner's of 2026-10-19. Code: `session::v026g::tutorial`; the client's side: `premium.md` §5.

- **Why:** the tutorial took a new player through Play into a match. With rooms nobody is
  sent into a match they did not choose.
- **What the client is told:** every `9D` says every step is done (`a` = 0x3F, `b` = 1): no
  lobby tutorial, no tutorial in the first match, no notes' rewards. `show` on at sign-in,
  off for the ranking's recounts.
- **Steps sent anyway** (`4B 01`, `4B 02`, `46 0A`): not answered, nothing paid.
- **A new account starts with** (its first 0.26g sign-in, `GameAccounts::sign_up`, once,
  before its client hears of it: no window, no notice; `tutorial::signup_grant`) nothing but
  what `scripts/content-edit/new-account.tsv` says (`gameplay/srp/new_account.options`, read
  by srp from its game data; its header says each key):
  - Level 30 with 131,749 XP, one point short of level 31. Earlier levels
    pay no rewards. Existing accounts keep their XP and skills.
  - Both starting loadouts share skill build 1, with all 30 points spent.
    - Movement gets 15 points. Endurance 3 (201), Breath 3 (204) and
      Athlete 4 (209) unlock Rapid 5 (208), which adds 5% movement speed.
    - Shooting gets 15 points. Quick Response 5 (101), Battle Stance 3 (102)
      and Deft Hands 2 (104) unlock Accuracy 2 (106) and Firm Grip 3 (107).
  - 100 000 silver (the owner's of 2026-12-05; 30 000 from 2026-11-08, gold gone: the 15 000 silver and 150 gold of 2026-10-24,
    the gold at 100 silver; before, 10 000 and 500);
  - no premium (gone since 2026-11-09, `premium.md`; until then a month of it);
  - exactly 1000 rounds of every ammo: each stack of the dictionary under
    `gameplay/items/weapons/ammo/`, the ported weapons' too (39 on the data of rev58). An
    account made before an ammo was added does not get it (a one-off top-up of the older
    accounts was written for rev58 and never run; the owner dropped it, 2026-11-22);
  - the Scavengers at reputation level 5, their highest (3000 points), as earned: all they
    sell is buyable; they are its quest faction (never neutral);
  - owned: the TT-33, the Mosin and the PPSh-41 (the game's free weapons), the AKMSU and
    AK-74N (the owner's of 2026-11-04; its AKM is the one preset 3's kit 2 wears, since
    2026-12-14), the Glock 17 (2283; the owner's of 2026-11-08, "it can
    be kept in inventory"), 50 stash maps (the owner's of 2026-11-08; 10 from 2026-11-04), 50
    medkits, 50 antitoxins and 20 bandages (the owner's of 2026-11-02), 10 Tornado energy
    drinks (`speed_booster` 340; the owner's of 2026-11-08). The kits' pockets take theirs
    from these stacks: the inventory shows 20 bandages, each kit's pocket some of them;
  - three of its five kit presets (`presets.md`), one for each level room (15, 10, 6), each the item of its English name, new, full
    condition, one item worn by every kit and preset that wears it (they share the
    inventory), put on by the lobby's rule (`rules::fill_kit`):
    - **preset 1**, the kits, active, level 15 (the owner's of 2026-12-05: "first equipment
      for new players is lvl15 and second lvl10", "lvl 15 one is ak12, saiga and mp7"; until
      then preset 2, the owner's of 2026-11-08: "keeper of the sun + keeper set to all
      starting players + AK-12 in their second loadout", "e2k1 is ak-12, e2k2 is saiga", a
      backpack with an artefact slot, light): each kit the "Keeper" helmet (202), "Keeper"
      mask (200), the Keeper vest (196) and trousers (197) in the Keeper of the Sun's look
      (its camouflages 3420 and 3421, worn; until 2026-12-07 the Keeper Of The Sun Vest 977
      and Pants 978, retired that day, premium_armour.md "Looks"), Keeper's gloves (201) and
      boots (198), all level 14, the "Wanderer" container (199, level 14, 4 kg: an artefact
      slot, a pocket and a pocket's unit), and three pockets of two: 2 medkits, a Tornado
      energy drink (a booster fills a pocket alone; "instead of bandages") and 2 antitoxins;
      kit 1 the AK-12 (363, not the premium copy) with 150 of 6.5x39 (369), kit 2 the
      Saiga-12 (2227) with 100 of 12x70 buckshot (2205), kit 3 the H&K MP7 (2220, not the
      MP7A1) with 250 of 4.6x30 (2202); no plain Keeper vest and pants ("can be removed from
      inventory");
    - **preset 2**, kept with the account, put on when the player chooses it, level 10 (until
      2026-12-05 preset 1, the owner's of 2026-10-24, at levels 7, 5 and 4; the owner's of
      2026-12-14: "a better backpack, hat and respirator (not Pathfinder ones)", "ak74-m, ump45
      and sks"): the Helmet "Vityaz-S" (ren_helmet_2, level 9, armour 45: the most of a helmet
      at 10 or under; was the Novice's knit cap), the Assault mask (ren_mask_2, level 9, armour
      50: the most of a mask at 10 or under, the helmet's Shturm art; was the Amber
      respirator and its 1183), the Pathfinder bulletproof vest (scav_torso_7, level 9), the
      Bundeswehr 35 L backpack (`srp_mountain_rucksack`, level 10, 0.5 kg, one pocket
      and one unit of depth), the Pathfinder pants, gloves and boots
      (scav_legs_7, scav_gloves_7, eq046_scavenger_boots_7, level 9); one weapon, in weapon
      slot 1: kit 1 the AK-74M (3) with 5.45x39 7N10 (217, level 10), kit 2 the H&K UMP45
      (324, level 8) with .45 ACP (323, level 8), kit 3 the SKS (109, level 6) with 7.62x39
      7N23 (218, level 9, its armour-piercing round); three pockets of two (the backpack's
      pocket and unit, the pants' pocket): a medkit's, bandages', antitoxins';
    - **preset 3**, kept with the account, level 6 (the owner's of 2026-12-14: "lvl6 (akm +
      sks)", the SKS with "the hunter's jacket" set, the AKM with "the military army vest" set
      "from 0.21 build"), two kits of their own gear: kit 1 the Hunter set, the Fringe
      Settlers' level 6, whole (Hunter's hood, Malachite respirator, Hunter's jacket, Dar 2M
      container, Hunter's pants and boots, `edge_hunter_*_1` and `edge_resp_1`, as 0.21d had
      it), with the SKS (109) and 7.62x39 (81, level 6); kit 2 the army outfit as 0.21d had it,
      its only Renaissance pieces (`ren_helmet_1`, `ren_torso_1`, `ren_legs_1`,
      `ren_boots_1`: the Paratrooper's helmet, the Military armored vest and the Army set's
      pants and boots; 0.26g's Army set is the last three), with the Army balaclava
      (army_026_mask, level 6) and the Paratrooper backpack (ren_back_8, level 6) where the
      outfit has none, and the AKM (80) with 7.62x39; both kits the Spiked gloves (bm_gloves_2,
      level 5, armour 54 with +8% stamina recovery) and one medkit and one antitoxin.
      With the [equipment buffs](equipment-buffs.md), Hunter has two pockets of two
      (the whole set adds one unit of depth). Army has four pockets of one
      (pants add one pocket and the Paratrooper backpack adds two). Kit 3 is empty;
    - rounds: an ammo slot full, as the ammo window fills it, from the kit's bags (the
      player's 3, +1 from each Keeper of the Sun piece's default 1050, +1 from the Pathfinder
      vest's, +1 from the Military armored vest's and the Army pants'), a clip a bag;
    - pockets: a player's one pocket of one unit and what the gear's built-in modifications
      add (armor.tsv); `pocket_units` is a pocket's size, an item gets what such a pocket
      holds of it;
    - carried (`bot_skills::item_weight` and the pieces' carry, the skills not counted):
      preset 1's kits 27.3, 30.5 and 26.5 kg of 33, preset 2's 21.7, 22.4 and 22.9 of 30,
      preset 3's 22.3 and 24.7 of 30: none over, so none is relieved;
  - modifications of their own (the reroll's storage), after those an item comes with
    (items.tsv `start`), at most 3 an item (`MAX_RANK`):
    - the owner's of 2026-11-08 ("-15% weight and +8 armor"): the Keeper helmet and boots
      armour +5 (1004, the strongest; +8 until 2026-12-04) and weight -15 % (1064, the
      strongest weight row); the mask, which rolls no armour: weight -15 % alone; the
      container weight -15 % and carried weight +3 kg (1124); the Keeper vest and trousers
      experience +20 % (1240), reputation +50 % (1280) and armour +5 (1004), what the Keeper
      of the Sun pieces held (the first two the ones they came with); the AK-12 and the Saiga-12 weight -15 % (2064), recoil -10 % (2084)
      and aim time -8 % (2074);
    - the owner's of 2026-12-05, each the strongest row of its type ("all maxed out"): the
      gloves aim time -8 % (1084), reload speed +15 % (1144) and recoil -10 % (1154) ("their
      gloves start with aiming speed + reload speed + weapon recoil"): the Keeper's gloves
      all three, in place of their armour +5 and weight -15 % (three at most); the
      Pathfinder gloves reload and recoil, not aim time, which they have built in (-7 %) and
      so do not roll; the boots movement while aiming +6 % (1374) ("their boots should also
      get movement when aiming"), both pairs; the owner's of 2026-12-14 ("gloves and boots
      get the same bonuses as lvl10 loadout"): preset 3's Spiked gloves reload and recoil
      (1144, 1154), its Hunter's and Army boots movement while aiming (1374); the MP7 weight -15 % (2064), recoil -10 %
      (2084) and aim time -8 % (2074) ("MP7 with weight, recoil + aiming speed");
  - autobuy on (`premium.md` §3).
- **The kits' levels** (`match_making_level`, the highest item's; an ammo's counts too):
  preset 1's 15 (the AK-12), 14 and 14 (the Keeper set, the Saiga and the MP7 are 12);
  preset 2's 10, 10 and 10 (the backpack); preset 3's 6 and 6. A new account's equipment level (`matchmaking::gear_level`, the
  active preset's highest kit) is 15 from its first sign-in (it was 7): Player vs Bots
  gives it the bots of level 13 to 15, and a match it plays in is of equipment level 15
  (the highest of its players', `rooms.rs`).
- **srp refuses to start**, and `srp-check-game-data` refuses the release's data
  (`game_data::init`, `survarium::v026g::new_account`, naming each), on data without the
  table or a key of it (preset 1 and every preset's `pocket_units`), with a
  key it does not know, a preset after one missing, a faction whose quests the lobby does
  not show (only 1 to 4), an item, modification or faction level the data lacks, an item
  that does not fit its slot, a pocket the gear does not open (its items' modifications,
  the grant's too) or that takes fewer units, a pocket item owned with fewer units than a
  pocket's, a modification of a type its item does not take, on a stack or on an item it
  is not given (worn or owned), or more than 3 on an item with those it comes with. The
  test data lacks the knit cap, the backpack, the Keeper of the Sun, the Saiga-12, its
  buckshot and the Glock 17, and predates the container's pocket. (The ignored test of the whole
  grant on released data, session's `tests/starter_kit.rs`, went on 2026-11-21 with the tests
  that repeat data.)
- **Historical grants.** On 2026-11-06 the starting level was 15.
  A one-time migration raised older accounts to 37,999 experience with srp
  stopped (`UPDATE g26_accounts SET exp_total = 37999 WHERE exp_total < 37999`): the levels
  passed pay nothing, their points are theirs to spend. They get no tutorial; steps they had
  not done are not paid. Preset 2's items and the Glock 17 (the owner's of 2026-11-08,
  "everyone"): given once by the release that ships them, the same way, into storage with
  the same modifications of their own, 10 Tornado energy drinks to an account without one
  and stash maps up to 50 (`private/release/keeper-ak12-once.sql`, its SQL in the PR); an
  account's preset 2, when empty and not active, becomes the new account's, its stacks the
  account's own (a stack it lacks leaves its slot out); its kits and other presets stay as
  the player made them.
- **No switch:** `SRP_TUTORIAL` is gone.
- **Release:** the server, and the content patch that carries `new_account.options` (srp
  refuses data without it), the container's pocket and the premium bonuses (+20 % experience,
  +50 % reputation, `premium_armour.md`; both in `simulation_changes.tsv`'s row 54); no
  exe change.
- **Code left of it** (2026-11-08): the server keeps no tutorial state (the accounts' tutorial
  columns stay, written done) and still sends `ALL_DONE` in `9D`; the lobby movie's tutorial
  classes are gone, those bound to library symbols bare (`TutorialSlide`, `TutorSlide1`,
  `SrvTutorialNotes*`, `MessageTutorialComplete`), and the exe's tutorial entry points stubs.
