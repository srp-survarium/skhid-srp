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
  - level 15 (the owner's of 2026-11-06; before, the steps' 250 experience): one point
    short of level 16 (37 999), so its first match brings it to 16; the levels below it pay
    nothing; its 15 points spent:
    Quick Response 5 (101), Battle Stance 2 (102), Fast Bandaging 2 (302), Metabolism 3
    (311), Medical Training 2 (312), Brothers in Arms 1 (342) (the owner's of 2026-12-05:
    Potent Painkiller's 1 point and the one left free went to Medical Training);
  - 100 000 silver (the owner's of 2026-12-05; 30 000 from 2026-11-08, gold gone: the 15 000 silver and 150 gold of 2026-10-24,
    the gold at 100 silver; before, 10 000 and 500);
  - no premium (gone since 2026-11-09, `premium.md`; until then a month of it);
  - exactly 1000 rounds of every ammo: each stack of the dictionary under
    `gameplay/items/weapons/ammo/`, the ported weapons' too (39 on the data of rev58). An
    account made before an ammo was added does not get it (a one-off top-up of the older
    accounts was written for rev58 and never run; the owner dropped it, 2026-11-22);
  - the Scavengers at reputation level 5, their highest (3000 points), as earned: all they
    sell is buyable; they are its quest faction (never neutral);
  - owned: the TT-33, the Mosin and the PPSh-41 (the game's free weapons), the AKM, AKMSU and
    AK-74N (the owner's of 2026-11-04), the Glock 17 (2283; the owner's of 2026-11-08, "it can
    be kept in inventory"), 50 stash maps (the owner's of 2026-11-08; 10 from 2026-11-04), 50
    medkits, 50 antitoxins and 20 bandages (the owner's of 2026-11-02), 10 Tornado energy
    drinks (`speed_booster` 340; the owner's of 2026-11-08). The kits' pockets take theirs
    from these stacks: the inventory shows 20 bandages, each kit's pocket some of them;
  - three of its five kit presets (`presets.md`; the owner's of 2026-12-05: "first equipment
    for new players is lvl15 and second lvl10", "in 3rd profile they should get MP7"), each
    item new, full condition, one item worn by every kit and preset that wears it (they share
    the inventory), put on by the lobby's rule (`rules::fill_kit`). Each preset's armour is
    the Black Market's set of its level (the faction of the BM-10 vest the top players wear),
    its gloves the strongest of the level that roll aim time, reload speed and recoil
    (the set's own have recoil built in):
    - **preset 1**, the kits, active, level 15: the Heavy armored helmet (1009), Armored
      mask (1010), Heavy armored vest (1011), Backpack for ammo (1006), Heavy armored pants
      (1012), "Zubr UM-4" gloves (320) and Armored boots (1007), all level 15; four pockets of
      two: 2 medkits, 2 bandages, 2 antitoxins, a Tornado energy drink (a booster fills a
      pocket alone); kit 1 the AK-12 (363) with 6.5x39 (369), kit 2 the SVD (63) with
      7.62x54 7N1 (148), kit 3 the Saiga-12K (2227) with 12x70 buckshot (2205);
    - **preset 2**, level 10: the Watchman helmet (1100), Protective mask (1816, level 10),
      Watchman jacket (823), backpack (832) and pants (826), Explorer's gloves (122, level 8)
      and Watchman boots (1099), the rest level 9; three pockets of three (a medkit's,
      bandages', antitoxins'); kit 1 the AK-74M (3) with 5.45x39 7N10 (217; not the 7N22 of
      level 14), kit 2 the Winchester Model 1894 (90) with .30-30 (91), kit 3 the Benelli M4
      Super 90 (125, level 7) with 12x70 smallshot (22);
    - **preset 3**, level 15 (the MP7 is 12, the armour 15): kit 1 preset 1's armour and
      pockets with the H&K MP7 (2220, not the MP7A1) and 4.6x30 (2202); kits 2 and 3 nothing;
    - rounds: an ammo slot full, as the ammo window fills it, from the kit's bags, a clip a
      bag;
    - pockets: a player's one pocket of one unit and what the gear's built-in modifications
      add (armor.tsv); `pocket_units` is a pocket's size, an item gets what such a pocket
      holds of it;
    - carried (`bot_skills::item_weight` and the pieces' carry, the skills not counted):
      preset 1's kits 30.5, 30.7 and 34.8 kg of 36, preset 2's 23.4, 23.5 and 24.7 of 30,
      preset 3's 29.9 of 36;
  - modifications of their own (the reroll's storage), after those an item comes with
    (items.tsv `start`), at most 3 an item (`MAX_RANK`), each the strongest row of its type
    (the owner's of 2026-12-05, "all maxed out"): both gloves aim time -8 % (1084), reload
    speed +15 % (1144) and recoil -10 % (1154) ("their gloves start with aiming speed +
    reload speed + weapon recoil"); both boots movement while aiming +6 % (1374) ("their
    boots should also get movement when aiming"); the AK-12, the Saiga-12K and the MP7
    weight -15 % (2064), recoil -10 % (2084) and aim time -8 % (2074; "MP7 with weight,
    recoil + aiming speed"); and, as Roulette relieves an overloaded kit (the owner's of
    2026-12-05: "-15% weight on all items and +3 weight on what supports them, until we
    fit"), preset 1's armour but the gloves (which hold three) weight -15 % (1064), the vest
    and the backpack carried weight +3 kg (1124): without them preset 1's kits weighed 34.6,
    34.8 and 39.0 kg of 30;
  - autobuy on (`premium.md` §3).
- **The kits' levels** (`match_making_level`, the highest item's; an ammo's counts too):
  preset 1's 15, 15 and 15; preset 2's 10, 10 and 10; preset 3's 15. A new account's
  equipment level (`matchmaking::gear_level`, the active preset's) is 15 from its first
  sign-in: Player vs Bots gives it the bots of level 13 to 15 (it gave those of 9 to 10 at
  the old preset 1's 7), and a match it plays in is of equipment level 15 (the highest of
  its players', `rooms.rs`).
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
- **Accounts made before:** raised once to where a new one starts (37 999 experience, level
  15; the owner's of 2026-11-06) by the release that ships it, in the database with srp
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
